//! Lets the Updater know that the Agent is running a backup or a restore.
//!
//! The Agent holds a shared lock on a file while it works. The system releases
//! it if the Agent dies, so a crash never blocks updates.

use std::fs::{File, OpenOptions};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;
use tracing::warn;

const FILE_NAME: &str = "agent.busy";
/// How long the Agent stays busy after its last request: the server pauses
/// between the requests of one backup.
const IDLE_DELAY: Duration = Duration::from_secs(10 * 60);

#[derive(Debug, Default)]
struct State {
    running: usize,
    generation: u64,
    lock: Option<File>,
    /// A read-only folder would otherwise warn at every request.
    warned: bool,
}

/// Tracks the work of the Agent. Clones share the same state.
#[derive(Debug, Clone)]
pub struct Activity {
    path: PathBuf,
    idle_delay: Duration,
    state: Arc<Mutex<State>>,
}

/// One request in progress.
#[derive(Debug)]
pub struct ActivityGuard {
    activity: Activity,
}

fn open(path: &Path) -> std::io::Result<File> {
    OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(path)
}

impl Activity {
    /// Tracks the work of the Agent configured in `config_dir`.
    #[must_use]
    pub fn new(config_dir: &Path) -> Self {
        Self::with_idle_delay(config_dir, IDLE_DELAY)
    }

    fn with_idle_delay(config_dir: &Path, idle_delay: Duration) -> Self {
        Self {
            path: config_dir.join(FILE_NAME),
            idle_delay,
            state: Arc::default(),
        }
    }

    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Marks the Agent busy until the guard is dropped, then for a while.
    #[must_use]
    pub fn begin(&self) -> ActivityGuard {
        let mut state = self.state();
        state.running += 1;
        state.generation += 1;
        if state.lock.is_none() {
            let locked = open(&self.path).and_then(|file| {
                file.try_lock_shared()?;
                Ok(file)
            });
            match locked {
                Ok(file) => state.lock = Some(file),
                Err(err) if !state.warned => {
                    state.warned = true;
                    warn!("Cannot signal activity to the updater: {err}");
                }
                Err(_) => {}
            }
        }
        ActivityGuard {
            activity: self.clone(),
        }
    }

    /// Marks the Agent idle at once, unless a request is still running.
    pub fn finish(&self) {
        let mut state = self.state();
        if state.running == 0 {
            state.lock = None;
        }
    }
}

impl Drop for ActivityGuard {
    fn drop(&mut self) {
        let generation = {
            let mut state = self.activity.state();
            state.running -= 1;
            if state.running > 0 {
                return;
            }
            state.generation
        };

        let activity = self.activity.clone();
        let release = async move {
            tokio::time::sleep(activity.idle_delay).await;
            if activity.state().generation == generation {
                activity.finish();
            }
        };
        match tokio::runtime::Handle::try_current() {
            Ok(runtime) => {
                runtime.spawn(release);
            }
            Err(_) => self.activity.finish(),
        }
    }
}

/// Returns `true` while the Agent configured in `config_dir` is working.
#[must_use]
pub fn is_busy(config_dir: &Path) -> bool {
    open(&config_dir.join(FILE_NAME))
        .is_ok_and(|file| matches!(file.try_lock(), Err(std::fs::TryLockError::WouldBlock)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn busy_while_a_request_runs_and_during_the_idle_delay() {
        let directory = tempfile::tempdir().unwrap();
        let activity = Activity::with_idle_delay(directory.path(), Duration::from_millis(50));
        assert!(!is_busy(directory.path()));

        let guard = activity.begin();
        assert!(is_busy(directory.path()));
        drop(guard);
        assert!(is_busy(directory.path()));

        tokio::time::sleep(Duration::from_millis(500)).await;
        assert!(!is_busy(directory.path()));
    }

    #[tokio::test]
    async fn closing_the_session_frees_the_agent_at_once() {
        let directory = tempfile::tempdir().unwrap();
        let activity = Activity::new(directory.path());
        let running = activity.begin();
        let other = activity.begin();
        drop(other);

        activity.finish();
        assert!(is_busy(directory.path()));
        drop(running);
        activity.finish();
        assert!(!is_busy(directory.path()));
    }
}
