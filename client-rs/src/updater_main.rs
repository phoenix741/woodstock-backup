//! `ws_client_updater`: the Updater of a Windows Host. A scheduled task runs it,
//! and the installer calls its subcommands. It exits as soon as the installer
//! is started, so that the installer can replace it (see ADR 0001).

use clap::{Parser, Subcommand};
use eyre::Result;
use semver::Version;
use std::io::Write;
use woodstock_client_rs::update::version::msi_version;

#[derive(Parser)]
#[command(version, about, long_about = None)]
struct Cli {
    /// Configuration directory of the Agent (Windows data folder by default).
    #[clap(long)]
    config_dir: Option<String>,

    /// Action to perform; checks for an update if omitted.
    #[command(subcommand)]
    action: Option<Action>,
}

#[derive(Subcommand)]
enum Action {
    /// Print the MSI version of a Woodstock version (used by the CI).
    MsiVersion { version: Version },
    /// Register the scheduled task (used by the installer).
    #[cfg(windows)]
    RegisterTask,
    /// Remove the scheduled task (used by the installer).
    #[cfg(windows)]
    UnregisterTask,
    /// Import the configuration placed next to the installer.
    #[cfg(windows)]
    ImportConfig {
        /// Path of the installer being run.
        #[clap(long)]
        msi: std::path::PathBuf,
    },
}

#[tokio::main]
async fn main() -> Result<()> {
    color_eyre::install()?;
    let args = Cli::parse();

    match args.action {
        Some(Action::MsiVersion { version }) => {
            writeln!(std::io::stdout(), "{}", msi_version(&version)?)?;
            Ok(())
        }
        #[cfg(windows)]
        action => windows::perform(args.config_dir, action).await,
        #[cfg(not(windows))]
        None => Err(eyre::eyre!(
            "Updates are handled by the system packages on this platform (config: {:?})",
            args.config_dir
        )),
    }
}

#[cfg(windows)]
mod windows {
    use super::Action;
    use eyre::{eyre, Result};
    use std::path::PathBuf;
    use tracing::{error, info};
    use woodstock_client_rs::update::config_import::import_config;
    use woodstock_client_rs::update::windows as update;

    pub async fn perform(config_dir: Option<String>, action: Option<Action>) -> Result<()> {
        let config_dir = config_dir.map_or_else(update::data_dir, PathBuf::from);

        match action {
            Some(Action::MsiVersion { .. }) => Err(eyre!("Handled by the caller")),
            Some(Action::RegisterTask) => update::register_task(),
            Some(Action::UnregisterTask) => update::unregister_task(),
            Some(Action::ImportConfig { msi }) => {
                let source = msi
                    .parent()
                    .ok_or_else(|| eyre!("The installer path has no parent folder"))?;
                import_config(source, &config_dir)?;
                update::restrict_access(&config_dir)
            }
            None => check(config_dir).await,
        }
    }

    async fn check(config_dir: PathBuf) -> Result<()> {
        let appender = tracing_appender::rolling::daily(config_dir.join("logs"), "updater.log");
        let (writer, _guard) = tracing_appender::non_blocking(appender);
        tracing_subscriber::fmt()
            .with_ansi(false)
            .with_writer(writer)
            .init();
        // reqwest is built without a default TLS provider.
        // Deprecated by rustls in favour of aws-lc-rs, see main.rs.
        #[allow(deprecated)]
        let _ = rustls::crypto::ring::default_provider().install_default();

        let result = update::run(&config_dir).await;
        match &result {
            Ok(outcome) => info!("Update check done: {outcome:?}"),
            Err(err) => error!("Update failed: {err:?}"),
        }
        result.map(|_| ())
    }
}
