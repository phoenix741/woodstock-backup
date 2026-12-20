//! Self-update logic for the Woodstock client daemon.

use eyre::Result;
use self_update::{cargo_crate_version, ReleaseAsset};
use std::path::Path;
use std::time::Duration;
use tokio::task::spawn_blocking;
use tokio::time::{interval_at, Instant};
use tracing::{error, info};

/// The release archive built for exactly this target.
///
/// `self_update` would otherwise fall back to any archive matching `binaries`,
/// and could install the build of another platform on an incomplete release.
fn release_asset(assets: &[ReleaseAsset], target: &str) -> Option<ReleaseAsset> {
    assets
        .iter()
        .find(|asset| asset.name().contains("binaries") && asset.name().contains(target))
        .cloned()
}

/// Update the Woodstock client to the latest version.
///
/// # Errors
/// Returns an error if the update process fails.
pub fn update<P: AsRef<Path>>(_config_path: P, automatic: bool) -> Result<()> {
    info!("Checking for updates...");

    let result = self_update::backends::gitea::Update::configure()
        .host("https://gogs.shadoware.org")
        .repo_owner("ShadowareOrg")
        .repo_name("woodstock-backup")
        .asset_matcher(|assets| release_asset(assets, self_update::get_target()))
        .bin_name("ws_client_daemon")
        .show_download_progress(true)
        .current_version(cargo_crate_version!())
        .no_confirm(automatic)
        .build()?
        .update()?;

    match result {
        self_update::VersionStatus::UpToDate(_) => {
            info!("Already up-to-date");
        }
        self_update::VersionStatus::Updated(version) => {
            #[cfg(windows)]
            {
                use std::os::windows::process::CommandExt;
                use windows_sys::Win32::System::Threading::DETACHED_PROCESS;

                if let Some(config_path) = _config_path.as_ref().to_str() {
                    let config_path = config_path.to_string();
                    let version = version.clone();
                    let _ = std::thread::spawn(move || {
                        let exe = match std::env::current_exe() {
                            Ok(exe) => exe,
                            Err(e) => {
                                error!("Failed to get executable path, cannot restart service for update to {version}: {e}");
                                return;
                            }
                        };
                        let result = std::process::Command::new(exe)
                            .args(["--config-dir", &config_path, "restart-service"])
                            .creation_flags(DETACHED_PROCESS)
                            .spawn();
                        match result {
                            Err(err) => {
                                error!("Failed to spawn restart-service helper for update to {version}: {err}");
                            }
                            Ok(child) => {
                                info!(
                                    "Spawned restart-service helper (pid {}) for update to {version}",
                                    child.id()
                                );
                            }
                        }
                    });
                } else {
                    error!("Cannot restart service: config path contains non-UTF-8 characters");
                }
            }

            info!("Updated to {}", version);
        }
        status => info!("Update finished: {}", status.version()),
    }

    Ok(())
}

/// Schedule weekly updates for the Woodstock client.
///
/// # Errors
/// Returns an error if the update process fails.
pub async fn schedule_weekly_updates<P: AsRef<Path>>(config_path: P, update_delay: u64) {
    let duration = Duration::from_secs(update_delay);
    let mut interval = interval_at(Instant::now() + duration, duration);
    info!(
        "Weekly update scheduler started with interval of {} seconds",
        update_delay
    );

    loop {
        interval.tick().await;
        info!("Running scheduled update check...");
        // `update` uses a blocking HTTP client, which panics on an async thread.
        let path = config_path.as_ref().to_path_buf();
        match spawn_blocking(move || update(path, true)).await {
            Ok(Ok(())) => info!("Scheduled update completed successfully"),
            Ok(Err(err)) => error!("Scheduled update failed: {}", err),
            Err(err) => error!("Scheduled update task failed: {}", err),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_an_archive_of_the_running_target_is_installed() {
        let asset = |name: &str| ReleaseAsset::new(name, "https://example.invalid");
        let assets = [
            asset("woodstock-client_2.1.0_amd64.deb"),
            asset("binaries-windows-x86_64-pc-windows-msvc.zip"),
            asset("binaries-linux-x86_64-unknown-linux-gnu.zip"),
        ];
        let chosen = |target| release_asset(&assets, target).map(|a| a.name().to_string());

        assert_eq!(
            chosen("x86_64-unknown-linux-gnu").as_deref(),
            Some("binaries-linux-x86_64-unknown-linux-gnu.zip")
        );
        assert_eq!(chosen("x86_64-unknown-freebsd"), None);
    }
}
