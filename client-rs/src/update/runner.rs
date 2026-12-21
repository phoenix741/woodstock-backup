//! One run of the Updater: settle the previous attempt, pick a release, and
//! hand its installer to Windows Installer.
//!
//! The effects on the Host go through [`UpdateHost`], so that the decisions can
//! be tested without a network or an installer.

use super::release::{select_release, verify_sha256, Candidate, Release, MSI_ASSET_NAME};
use super::state::UpdateState;
use eyre::{Result, WrapErr};
use semver::Version;
use std::future::Future;
use std::path::{Path, PathBuf};
use tracing::{error, info, warn};

/// What the Updater needs from the Host and from the release server.
pub trait UpdateHost {
    /// Lists the published releases.
    fn releases(&self) -> impl Future<Output = Result<Vec<Release>>> + Send;
    /// Downloads a published file.
    fn download(&self, url: &str) -> impl Future<Output = Result<Vec<u8>>> + Send;
    /// Returns `true` while the Agent is running a backup or a restore.
    fn agent_is_busy(&self) -> bool;
    /// Starts the Agent service if it is stopped.
    fn ensure_agent_running(&self) -> Result<()>;
    /// Starts the installation and returns without waiting for it.
    fn install(&self, msi: &Path, log: &Path) -> Result<()>;
}

/// What a run of the Updater did.
#[derive(Debug, PartialEq)]
pub enum Outcome {
    /// The releases were checked recently and nothing is waiting.
    NotDue,
    /// No release to install.
    UpToDate,
    /// The Agent is working: try again at the next run.
    Deferred,
    /// The installer was started for this version.
    Installing(Version),
}

/// Runs the Updater once, keeping its state and downloads in `directory`.
///
/// # Errors
/// Returns an error if a release cannot be fetched, verified or installed, or
/// if the state cannot be saved.
pub async fn run_update<H: UpdateHost + Sync>(
    host: &H,
    current: &Version,
    directory: &Path,
    now: u64,
) -> Result<Outcome> {
    std::fs::create_dir_all(directory)?;
    let mut state = UpdateState::load(directory);

    if let Some(failed) = state.settle(current) {
        warn!(
            "Installation of {} failed (attempt {}), see {}",
            failed.version,
            failed.attempts,
            install_log(directory, &failed.version).display()
        );
        if let Err(err) = host.ensure_agent_running() {
            error!("Failed to start the agent after a failed update: {err}");
        }
        state.save(directory)?;
    }

    if !state.check_due(now) {
        return Ok(Outcome::NotDue);
    }

    let releases = host.releases().await?;
    let Some(candidate) = select_release(current, &releases, state.abandoned()) else {
        state.checked(now);
        state.save(directory)?;
        return Ok(Outcome::UpToDate);
    };

    if host.agent_is_busy() {
        return defer(state, directory);
    }

    let msi = fetch(host, &candidate, directory).await?;

    // The download takes a while: a backup may have started meanwhile.
    if host.agent_is_busy() {
        return defer(state, directory);
    }

    // Saved before the installer starts, as it replaces this program.
    state.attempting(candidate.version.clone(), now);
    state.save(directory)?;
    info!("Installing {}", candidate.version);
    host.install(&msi, &install_log(directory, &candidate.version))?;

    Ok(Outcome::Installing(candidate.version))
}

fn defer(mut state: UpdateState, directory: &Path) -> Result<Outcome> {
    info!("The agent is working, the update is postponed");
    state.postpone();
    state.save(directory)?;
    Ok(Outcome::Deferred)
}

fn install_log(directory: &Path, version: &Version) -> PathBuf {
    directory.join(format!("install-{version}.log"))
}

/// Downloads the installer and writes it only if its checksum matches.
async fn fetch<H: UpdateHost + Sync>(
    host: &H,
    candidate: &Candidate,
    directory: &Path,
) -> Result<PathBuf> {
    let checksums = host.download(&candidate.checksums_url).await?;
    let checksums = String::from_utf8(checksums).wrap_err("Checksum list is not text")?;
    let content = host.download(&candidate.msi_url).await?;
    verify_sha256(&checksums, MSI_ASSET_NAME, &content)?;

    let msi = directory.join(MSI_ASSET_NAME);
    std::fs::write(&msi, content)?;
    Ok(msi)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::update::release::tests::release;
    use crate::update::release::CHECKSUMS_ASSET_NAME;
    use std::sync::Mutex;

    /// SHA-256 of "abc" (FIPS 180-2 example).
    const ABC: &str = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";
    const HOUR: u64 = 3600;

    struct FakeHost {
        msi: &'static [u8],
        busy: bool,
        installed: Mutex<usize>,
        restarted: Mutex<usize>,
    }

    impl FakeHost {
        fn new() -> Self {
            Self {
                msi: b"abc",
                busy: false,
                installed: Mutex::new(0),
                restarted: Mutex::new(0),
            }
        }
    }

    impl UpdateHost for FakeHost {
        async fn releases(&self) -> Result<Vec<Release>> {
            Ok(vec![release("v2.1.1")])
        }

        async fn download(&self, url: &str) -> Result<Vec<u8>> {
            Ok(if url.ends_with(CHECKSUMS_ASSET_NAME) {
                format!("{ABC} *./{MSI_ASSET_NAME}\n").into_bytes()
            } else {
                self.msi.to_vec()
            })
        }

        fn agent_is_busy(&self) -> bool {
            self.busy
        }

        fn ensure_agent_running(&self) -> Result<()> {
            *self.restarted.lock().unwrap() += 1;
            Ok(())
        }

        fn install(&self, _msi: &Path, _log: &Path) -> Result<()> {
            *self.installed.lock().unwrap() += 1;
            Ok(())
        }
    }

    async fn run(host: &FakeHost, directory: &Path, hour: u64) -> Result<Outcome> {
        let current = Version::parse("2.1.0").unwrap();
        run_update(host, &current, directory, 1_000_000 + hour * HOUR).await
    }

    fn installing() -> Outcome {
        Outcome::Installing(Version::parse("2.1.1").unwrap())
    }

    #[tokio::test]
    async fn abandons_a_version_after_three_failed_installations() {
        let host = FakeHost::new();
        let directory = tempfile::tempdir().unwrap();

        for hour in 0..3 {
            assert_eq!(
                run(&host, directory.path(), hour).await.unwrap(),
                installing()
            );
        }
        assert_eq!(
            run(&host, directory.path(), 3).await.unwrap(),
            Outcome::UpToDate
        );
        assert_eq!(*host.installed.lock().unwrap(), 3);
        assert_eq!(*host.restarted.lock().unwrap(), 3);
    }

    #[tokio::test]
    async fn never_installs_an_altered_file() {
        let host = FakeHost {
            msi: b"tampered",
            ..FakeHost::new()
        };
        let directory = tempfile::tempdir().unwrap();

        assert!(run(&host, directory.path(), 0).await.is_err());
        assert_eq!(*host.installed.lock().unwrap(), 0);
        assert!(!directory.path().join(MSI_ASSET_NAME).exists());
    }

    #[tokio::test]
    async fn postpones_while_the_agent_is_working_and_retries_at_the_next_run() {
        let mut host = FakeHost {
            busy: true,
            ..FakeHost::new()
        };
        let directory = tempfile::tempdir().unwrap();

        assert_eq!(
            run(&host, directory.path(), 0).await.unwrap(),
            Outcome::Deferred
        );
        host.busy = false;
        assert_eq!(run(&host, directory.path(), 1).await.unwrap(), installing());
    }

    #[tokio::test]
    async fn checks_the_releases_once_a_day_when_nothing_is_waiting() {
        let host = FakeHost::new();
        let directory = tempfile::tempdir().unwrap();
        let current = Version::parse("2.1.1").unwrap();
        let at = |hour| run_update(&host, &current, directory.path(), hour * HOUR);

        assert_eq!(at(100).await.unwrap(), Outcome::UpToDate);
        assert_eq!(at(101).await.unwrap(), Outcome::NotDue);
        assert_eq!(at(124).await.unwrap(), Outcome::UpToDate);
    }
}
