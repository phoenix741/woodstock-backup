//! What the Updater remembers from one run to the next.

use semver::Version;
use serde::{Deserialize, Serialize};
use std::path::Path;

/// Failed installations after which a version is given up.
const MAX_ATTEMPTS: u32 = 3;
/// Delay between two checks, one hour short of a day so that a task running
/// every hour does not drift.
const CHECK_INTERVAL: u64 = 23 * 3600;

const FILE_NAME: &str = "state.json";

/// An installation that was started and whose result is not known yet.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Attempt {
    /// Version being installed.
    pub(super) version: Version,
    /// Number of times its installation was started.
    pub(super) attempts: u32,
}

/// State of the Updater, stored as JSON.
#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct UpdateState {
    last_check: Option<u64>,
    postponed: bool,
    pending: Option<Attempt>,
    abandoned: Vec<Version>,
}

impl UpdateState {
    /// Reads the state, starting afresh if there is none or it is unreadable.
    #[must_use]
    pub fn load(directory: &Path) -> Self {
        std::fs::read(directory.join(FILE_NAME))
            .ok()
            .and_then(|content| serde_json::from_slice(&content).ok())
            .unwrap_or_default()
    }

    /// Writes the state.
    ///
    /// # Errors
    /// Returns an error if the file cannot be written.
    pub fn save(&self, directory: &Path) -> eyre::Result<()> {
        let temporary = directory.join("state.json.tmp");
        std::fs::write(&temporary, serde_json::to_vec_pretty(self)?)?;
        std::fs::rename(temporary, directory.join(FILE_NAME))?;
        Ok(())
    }

    /// Settles the pending installation against the version now running, and
    /// returns it if it failed. A version that failed too often is abandoned,
    /// and the releases are checked again at once.
    pub fn settle(&mut self, current: &Version) -> Option<Attempt> {
        let pending = self.pending.clone()?;
        if *current >= pending.version {
            self.pending = None;
            return None;
        }
        if pending.attempts >= MAX_ATTEMPTS {
            self.abandoned.push(pending.version.clone());
            self.pending = None;
            self.last_check = None;
        }
        Some(pending)
    }

    /// Returns `true` if the releases must be checked now.
    #[must_use]
    pub fn check_due(&self, now: u64) -> bool {
        self.postponed
            || self.pending.is_some()
            || self
                .last_check
                .is_none_or(|last| now.saturating_sub(last) >= CHECK_INTERVAL)
    }

    /// Versions that are not to be installed any more.
    #[must_use]
    pub fn abandoned(&self) -> &[Version] {
        &self.abandoned
    }

    /// Records a check that found nothing to install.
    pub fn checked(&mut self, now: u64) {
        self.last_check = Some(now);
        self.postponed = false;
        self.pending = None;
    }

    /// Records an update waiting for the Agent to be idle.
    pub fn postpone(&mut self) {
        self.postponed = true;
    }

    /// Records the start of an installation.
    pub fn attempting(&mut self, version: Version, now: u64) {
        let attempts = match &self.pending {
            Some(pending) if pending.version == version => pending.attempts + 1,
            _ => 1,
        };
        self.last_check = Some(now);
        self.postponed = false;
        self.pending = Some(Attempt { version, attempts });
    }
}
