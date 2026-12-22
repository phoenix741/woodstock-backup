//! Layer tracing qui écrit les logs de chaque job dans des fichiers dédiés.
//!
//! Pour les backups et restores, les fichiers sont créés dans le répertoire du backup :
//!   - `<hosts_path>/<host>/<backup_id>/backup.log`       (tous les niveaux)
//!   - `<hosts_path>/<host>/<backup_id>/backup-error.log` (WARN et ERROR uniquement)
//!   - `<hosts_path>/<host>/<backup_id>/restore.log`
//!   - `<hosts_path>/<host>/<backup_id>/restore-error.log`
//!
//! Pour remove, refcnt, fsck, archive : dans `jobs_path` :
//!   - `<jobs_path>/<job_type>-<task_id>.log`
//!   - `<jobs_path>/<job_type>-<task_id>-error.log`
//!
//! Le layer est activé par les champs `job_type`, `host`, `backup_id` et `task_id`
//! déclarés dans les macros `#[instrument(fields(...))]` des handlers.

use chrono::Utc;
use std::collections::HashMap;
use std::fmt;
use std::fs::{self, File, OpenOptions};
use std::io::{BufWriter, Write};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, RwLock};
use std::time::{Duration, Instant};
use tracing::field::{Field, Visit};
use tracing::span::{Attributes, Id};
use tracing::{Event, Level, Subscriber};
use tracing_subscriber::layer::Context;
use tracing_subscriber::registry::LookupSpan;
use tracing_subscriber::Layer;

// ---------------------------------------------------------------------------
// Extracteur de champs de span
// ---------------------------------------------------------------------------

/// Visite les attributs d'un span et extrait les champs job_type / host /
/// backup_id / task_id positionnés par `#[instrument(fields(...))]`.
#[derive(Default)]
struct SpanFieldExtractor {
    job_type: Option<String>,
    host: Option<String>,
    backup_id: Option<String>,
    task_id: Option<String>,
}

impl SpanFieldExtractor {
    fn accept(&mut self, name: &str, value: &str) {
        match name {
            "job_type" => self.job_type = Some(value.to_string()),
            "host" => self.host = Some(value.to_string()),
            "backup_id" => self.backup_id = Some(value.to_string()),
            "task_id" => self.task_id = Some(value.to_string()),
            _ => {}
        }
    }
}

impl Visit for SpanFieldExtractor {
    // Champs string littéraux : job_type="backup"
    fn record_str(&mut self, field: &Field, value: &str) {
        self.accept(field.name(), value);
    }
    // Champs Display (%host, %backup_number, %task_id) → Debug délègue à Display
    fn record_debug(&mut self, field: &Field, value: &dyn fmt::Debug) {
        self.accept(field.name(), &format!("{value:?}"));
    }
}

// ---------------------------------------------------------------------------
// Extracteur du message d'un Event
// ---------------------------------------------------------------------------

struct EventMessageExtractor(String);

impl Visit for EventMessageExtractor {
    fn record_str(&mut self, field: &Field, value: &str) {
        if field.name() == "message" {
            self.0 = value.to_string();
        }
    }
    fn record_debug(&mut self, field: &Field, value: &dyn fmt::Debug) {
        if field.name() == "message" {
            self.0 = format!("{value:?}");
        }
    }
}

/// Formate un événement tracing en ligne de log lisible.
fn format_event(event: &Event<'_>) -> String {
    let meta = event.metadata();
    let ts = Utc::now().format("%Y-%m-%dT%H:%M:%S%.3fZ");
    let level = meta.level();
    let target = meta.target();

    let mut v = EventMessageExtractor(String::new());
    event.record(&mut v);

    format!("{ts} {level:5} {target}: {}\n", v.0)
}

// ---------------------------------------------------------------------------
// Entrée de log par span (deux writers : full et error)
// ---------------------------------------------------------------------------

/// Retard maximal d'un fichier de log sur le job, tant que celui-ci écrit.
const FLUSH_INTERVAL: Duration = Duration::from_secs(1);

/// Un fichier de log, lisible pendant l'exécution du job : son tampon est vidé après chaque
/// WARN ou ERROR, et sinon à la première ligne écrite plus de [`FLUSH_INTERVAL`] après le
/// dernier vidage.
struct LogWriter {
    writer: BufWriter<File>,
    last_flush: Instant,
}

impl LogWriter {
    fn new(file: File) -> Self {
        Self {
            writer: BufWriter::new(file),
            last_flush: Instant::now(),
        }
    }

    fn write_line(&mut self, line: &[u8], is_problem: bool) {
        let _ = self.writer.write_all(line);
        if is_problem || self.last_flush.elapsed() > FLUSH_INTERVAL {
            self.flush();
        }
    }

    fn flush(&mut self) {
        let _ = self.writer.flush();
        self.last_flush = Instant::now();
    }
}

struct SpanLogEntry {
    writer_full: Mutex<LogWriter>,
    writer_error: Mutex<LogWriter>,
}

impl SpanLogEntry {
    fn write(&self, event: &Event<'_>) {
        let line = format_event(event);
        let bytes = line.as_bytes();
        let is_problem = *event.metadata().level() <= Level::WARN;

        if let Ok(mut w) = self.writer_full.lock() {
            w.write_line(bytes, is_problem);
        }
        // WARN et ERROR vont aussi dans le fichier erreur
        if is_problem {
            if let Ok(mut w) = self.writer_error.lock() {
                w.write_line(bytes, is_problem);
            }
        }
    }

    fn flush(&self) {
        for writer in [&self.writer_full, &self.writer_error] {
            if let Ok(mut w) = writer.lock() {
                w.flush();
            }
        }
    }
}

/// Lequel des deux fichiers de log d'un job.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JobLogKind {
    /// Tous les niveaux.
    Full,
    /// WARN et ERROR uniquement.
    Errors,
}

/// Nom d'un fichier de log d'un job dans `jobs_path`.
pub(crate) fn job_log_path(job_type: &str, task_id: &str, kind: JobLogKind) -> PathBuf {
    let suffix = match kind {
        JobLogKind::Full => "",
        JobLogKind::Errors => "-error",
    };
    PathBuf::from(format!("{job_type}-{task_id}{suffix}.log"))
}

// ---------------------------------------------------------------------------
// Layer principal
// ---------------------------------------------------------------------------

/// Layer tracing qui route les événements de chaque job vers des fichiers dédiés.
pub struct JobLogLayer {
    hosts_path: PathBuf,
    jobs_path: PathBuf,
    /// Associe l'identifiant numérique d'un span à son entrée de log.
    span_map: RwLock<HashMap<u64, SpanLogEntry>>,
}

impl JobLogLayer {
    /// Crée le layer. `jobs_path` est créé si inexistant.
    pub fn new(hosts_path: PathBuf, jobs_path: PathBuf) -> Result<Self, std::io::Error> {
        fs::create_dir_all(&jobs_path)?;
        Ok(Self {
            hosts_path,
            jobs_path,
            span_map: RwLock::new(HashMap::new()),
        })
    }

    /// Ouvre (ou crée) les deux fichiers de log pour une entrée de span.
    fn open_entry(
        &self,
        path_full: &Path,
        path_error: &Path,
    ) -> Result<SpanLogEntry, std::io::Error> {
        if let Some(parent) = path_full.parent() {
            fs::create_dir_all(parent)?;
        }
        let file_full = OpenOptions::new()
            .create(true)
            .append(true)
            .open(path_full)?;
        let file_error = OpenOptions::new()
            .create(true)
            .append(true)
            .open(path_error)?;
        Ok(SpanLogEntry {
            writer_full: Mutex::new(LogWriter::new(file_full)),
            writer_error: Mutex::new(LogWriter::new(file_error)),
        })
    }
}

impl<S> Layer<S> for JobLogLayer
where
    S: Subscriber + for<'a> LookupSpan<'a>,
{
    /// Appelé à la création de chaque span.
    /// Si le span porte les champs `job_type` (obligatoire), `host` et
    /// `backup_number` (backup/restore) ou `task_id` (remove/refcnt/fsck/archive),
    /// ouvre les fichiers de log correspondants.
    fn on_new_span(&self, attrs: &Attributes<'_>, id: &Id, _ctx: Context<'_, S>) {
        let mut ext = SpanFieldExtractor::default();
        attrs.record(&mut ext);

        let job_type = match ext.job_type.as_deref() {
            Some(jt) => jt.to_string(),
            None => return,
        };

        let result: Result<SpanLogEntry, std::io::Error> = match job_type.as_str() {
            "backup" => {
                if let (Some(host), Some(backup_id)) = (&ext.host, &ext.backup_id) {
                    let dir = self.hosts_path.join(host).join(backup_id);
                    self.open_entry(&dir.join("backup.log"), &dir.join("backup-error.log"))
                } else {
                    return;
                }
            }
            "restore" => {
                if let (Some(host), Some(backup_id)) = (&ext.host, &ext.backup_id) {
                    let dir = self.hosts_path.join(host).join(backup_id);
                    self.open_entry(&dir.join("restore.log"), &dir.join("restore-error.log"))
                } else {
                    return;
                }
            }
            "remove" | "refcnt" | "fsck" | "archive" => {
                let task_id = ext.task_id.as_deref().unwrap_or("unknown");
                self.open_entry(
                    &self
                        .jobs_path
                        .join(job_log_path(&job_type, task_id, JobLogKind::Full)),
                    &self
                        .jobs_path
                        .join(job_log_path(&job_type, task_id, JobLogKind::Errors)),
                )
            }
            _ => return,
        };

        match result {
            Ok(entry) => {
                if let Ok(mut map) = self.span_map.write() {
                    map.insert(id.into_u64(), entry);
                }
            }
            Err(e) => {
                eprintln!("JobLogLayer: impossible d'ouvrir le fichier de log: {e}");
            }
        }
    }

    /// Appelé pour chaque événement tracing.
    /// Cherche l'ancêtre de span le plus proche (innermost) qui a un fichier de log
    /// et y écrit l'événement.
    fn on_event(&self, event: &Event<'_>, ctx: Context<'_, S>) {
        let map = match self.span_map.read() {
            Ok(m) => m,
            Err(_) => return,
        };

        // Parcourt la pile de spans du plus proche au plus éloigné
        let mut found_id: Option<u64> = None;
        if let Some(scope) = ctx.event_scope(event) {
            for span in scope {
                let sid = span.id().into_u64();
                if map.contains_key(&sid) {
                    found_id = Some(sid);
                    break; // ancêtre le plus proche (innermost)
                }
            }
        }

        if let Some(sid) = found_id {
            if let Some(entry) = map.get(&sid) {
                entry.write(event);
            }
        }
    }

    /// Appelé à la fermeture d'un span (fin du handler).
    /// Flush et libère les fichiers de log associés.
    fn on_close(&self, id: Id, _ctx: Context<'_, S>) {
        if let Ok(mut map) = self.span_map.write() {
            if let Some(entry) = map.remove(&id.into_u64()) {
                entry.flush();
                // entry est drop ici → les File sont fermés automatiquement
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::JobLogLayer;
    use std::fs;
    use std::time::Duration;
    use tempfile::tempdir;
    use tracing::{error, info, info_span, warn};
    use tracing_subscriber::layer::SubscriberExt;

    #[test]
    fn open_entry_appends_existing_logs() {
        let tempdir = tempdir().expect("create tempdir");
        let hosts_path = tempdir.path().join("hosts");
        let jobs_path = tempdir.path().join("jobs");
        let layer = JobLogLayer::new(hosts_path, jobs_path).expect("create layer");
        let full_path = tempdir.path().join("backup.log");
        let error_path = tempdir.path().join("backup-error.log");

        fs::write(&full_path, "first crash\n").expect("seed full log");
        fs::write(&error_path, "first error\n").expect("seed error log");

        let entry = layer
            .open_entry(&full_path, &error_path)
            .expect("open append entry");
        entry.flush();

        let full_content = fs::read_to_string(&full_path).expect("read full log");
        let error_content = fs::read_to_string(&error_path).expect("read error log");

        assert_eq!(full_content, "first crash\n");
        assert_eq!(error_content, "first error\n");
    }

    /// Runs `job` in the span of an archive job. It receives what the complete log and the log
    /// of the errors contain at the moment of the call.
    fn in_archive_job(job: impl FnOnce(&dyn Fn() -> [String; 2])) {
        let root = tempdir().expect("create tempdir");
        let jobs_path = root.path().join("jobs");
        let layer =
            JobLogLayer::new(root.path().join("hosts"), jobs_path.clone()).expect("create layer");
        let read = || {
            ["archive-1.log", "archive-1-error.log"]
                .map(|name| fs::read_to_string(jobs_path.join(name)).expect("read log"))
        };
        tracing::subscriber::with_default(tracing_subscriber::registry().with(layer), || {
            info_span!("job", job_type = "archive", task_id = "1").in_scope(|| job(&read));
        });
    }

    #[test]
    fn a_problem_can_be_read_while_the_job_is_running() {
        in_archive_job(|logs| {
            info!("started");
            error!("host failed");
            let [full, errors] = logs();
            assert!(full.contains("started") && full.contains("host failed"));
            assert!(errors.contains("host failed") && !errors.contains("started"));

            warn!("entry skipped");
            assert!(logs().iter().all(|log| log.contains("entry skipped")));
        });
    }

    #[test]
    fn the_complete_log_follows_a_job_without_problem() {
        in_archive_job(|logs| {
            info!("first host");
            std::thread::sleep(Duration::from_millis(1_100));
            info!("second host");
            let [full, _] = logs();
            assert!(full.contains("first host") && full.contains("second host"));
        });
    }
}
