//! The Updater on a real Windows Host.

use super::commands::{msiexec_args, task_definition, TASK_NAME};
use super::release::Release;
use super::runner::{run_update, Outcome, UpdateHost};
use crate::activity::is_busy;
use crate::winserv;
use eyre::{bail, Result, WrapErr};
use semver::Version;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use windows_sys::Win32::System::Threading::DETACHED_PROCESS;

const RELEASES_URL: &str =
    "https://gogs.shadoware.org/api/v1/repos/ShadowareOrg/woodstock-backup/releases?limit=50";
const USER_AGENT: &str = "woodstock-client-rs";
const CONNECT_TIMEOUT: Duration = Duration::from_secs(30);
const REQUEST_TIMEOUT: Duration = Duration::from_secs(15 * 60);

struct WindowsHost {
    http: reqwest::Client,
    config_dir: PathBuf,
}

impl WindowsHost {
    async fn get(&self, url: &str) -> Result<reqwest::Response> {
        Ok(self.http.get(url).send().await?.error_for_status()?)
    }
}

impl UpdateHost for WindowsHost {
    async fn releases(&self) -> Result<Vec<Release>> {
        Ok(self.get(RELEASES_URL).await?.json().await?)
    }

    async fn download(&self, url: &str) -> Result<Vec<u8>> {
        Ok(self.get(url).await?.bytes().await?.to_vec())
    }

    fn agent_is_busy(&self) -> bool {
        is_busy(&self.config_dir)
    }

    fn ensure_agent_running(&self) -> Result<()> {
        winserv::start_if_stopped()
    }

    fn install(&self, msi: &Path, log: &Path) -> Result<()> {
        // Detached and not awaited: the installer replaces this program.
        Command::new("msiexec.exe")
            .args(msiexec_args(msi, log))
            .creation_flags(DETACHED_PROCESS)
            .spawn()
            .wrap_err("Failed to start msiexec")?;
        Ok(())
    }
}

/// `%ProgramData%\Woodstock`, the folder the MSI creates for the Agent.
#[must_use]
pub fn data_dir() -> PathBuf {
    std::env::var_os("ProgramData")
        .map_or_else(|| PathBuf::from(r"C:\ProgramData"), PathBuf::from)
        .join("Woodstock")
}

/// Runs the Updater once for the Agent configured in `config_dir`.
///
/// # Errors
/// Returns an error if a release cannot be fetched, verified or installed.
pub async fn run(config_dir: &Path) -> Result<Outcome> {
    let host = WindowsHost {
        http: reqwest::Client::builder()
            .user_agent(USER_AGENT)
            .connect_timeout(CONNECT_TIMEOUT)
            .timeout(REQUEST_TIMEOUT)
            .build()?,
        config_dir: config_dir.to_path_buf(),
    };
    let current = Version::parse(env!("CARGO_PKG_VERSION"))?;
    let now = SystemTime::now().duration_since(UNIX_EPOCH)?.as_secs();

    run_update(&host, &current, &config_dir.join("updates"), now).await
}

/// Registers, or replaces, the scheduled task running this program.
///
/// # Errors
/// Returns an error if the task cannot be registered.
pub fn register_task() -> Result<()> {
    let definition = task_definition(&std::env::current_exe()?);
    // `schtasks /xml` expects UTF-16 with a byte order mark.
    let content: Vec<u8> = std::iter::once(0xFEFF_u16)
        .chain(definition.encode_utf16())
        .flat_map(u16::to_le_bytes)
        .collect();

    let file = tempfile::NamedTempFile::new()?.into_temp_path();
    std::fs::write(&file, content)?;

    let status = Command::new("schtasks.exe")
        .args(["/create", "/f", "/tn", TASK_NAME, "/xml"])
        .arg(&file)
        .status()?;
    if !status.success() {
        bail!("schtasks failed to register the task: {status}");
    }
    Ok(())
}

/// Removes the scheduled task.
///
/// # Errors
/// Returns an error if the task cannot be removed.
pub fn unregister_task() -> Result<()> {
    let status = Command::new("schtasks.exe")
        .args(["/delete", "/f", "/tn", TASK_NAME])
        .status()?;
    if !status.success() {
        bail!("schtasks failed to remove the task: {status}");
    }
    Ok(())
}

/// Gives the files already in the data folder the access rights of the folder:
/// the folder of an earlier installation may hold keys any user can read.
///
/// # Errors
/// Returns an error if `icacls` cannot change the rights.
pub fn restrict_access(data_dir: &Path) -> Result<()> {
    if std::fs::read_dir(data_dir).map_or(true, |mut entries| entries.next().is_none()) {
        return Ok(());
    }
    let content = data_dir.join("*");
    // Administrators, by their well-known identifier: the name is localised.
    let runs: [&[&str]; 2] = [&["/setowner", "*S-1-5-32-544"], &["/reset"]];
    for options in runs {
        let status = Command::new("icacls.exe")
            .arg(&content)
            .args(options)
            .args(["/t", "/c", "/q"])
            .status()?;
        if !status.success() {
            bail!("icacls failed on {}: {status}", data_dir.display());
        }
    }
    Ok(())
}
