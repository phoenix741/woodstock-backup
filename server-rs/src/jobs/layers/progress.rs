//! Middleware Tower pour publier Started/Completed/Failed automatiquement

use std::fmt::Display;
use std::future::Future;
use std::pin::Pin;
use std::task::{Context, Poll};

use apalis::prelude::Task;
use tower::{Layer, Service};
use tracing::{debug, warn};

use crate::jobs::progress::{JobKind, JobStatus, ProgressPublisher, ToJobKind};

/// Layer qui enveloppe un service Apalis et publie les statuts Started/Completed/Failed
#[derive(Clone)]
pub struct ProgressLayer {
    publisher: ProgressPublisher,
}

impl ProgressLayer {
    pub fn new(publisher: ProgressPublisher) -> Self {
        Self { publisher }
    }
}

impl<S> Layer<S> for ProgressLayer {
    type Service = ProgressService<S>;

    fn layer(&self, inner: S) -> Self::Service {
        ProgressService {
            inner,
            publisher: self.publisher.clone(),
        }
    }
}

/// Service Tower enveloppant l'appel du handler
#[derive(Clone)]
pub struct ProgressService<S> {
    inner: S,
    publisher: ProgressPublisher,
}

impl<S, J> Service<Task<J>> for ProgressService<S>
where
    S: Service<Task<J>> + 'static,
    S::Error: Display + Send + Sync + 'static,
    S::Future: Send + 'static,
    S::Response: Send + 'static,
    J: ToJobKind,
{
    type Response = S::Response;
    type Error = S::Error;
    type Future = Pin<Box<dyn Future<Output = Result<Self::Response, Self::Error>> + Send>>;

    fn poll_ready(&mut self, cx: &mut Context<'_>) -> Poll<Result<(), Self::Error>> {
        self.inner.poll_ready(cx)
    }

    fn call(&mut self, req: Task<J>) -> Self::Future
    where
        <S as Service<Task<J>>>::Response: Send,
    {
        // Récupère l'identifiant du job depuis les parties de la requête
        let task_id_str = req
            .ctx()
            .task_id()
            .map(ToString::to_string)
            .unwrap_or_default();
        // Capture le kind/host du job avant que `req` soit consommé, pour
        // pouvoir recréer son snapshot de progression s'il a été perdu.
        let (kind, host) = req.args.to_job_kind();

        // Prépare l'appel interne (ne démarre pas tant qu'on n'attend pas le futur)
        let fut = self.inner.call(req);
        let publisher = self.publisher.clone();
        Box::pin(run_with_status::<_, _, _>(
            publisher,
            task_id_str,
            kind,
            host,
            fut,
        ))
    }
}

// Fonction principale extraite du Box::pin: garde le même contrat de sortie
async fn run_with_status<R, E, F>(
    publisher: ProgressPublisher,
    task_id_str: String,
    kind: JobKind,
    host: Option<String>,
    fut: F,
) -> Result<R, E>
where
    F: Future<Output = Result<R, E>> + Send + 'static,
    R: Send + 'static,

    E: Display + Send + Sync + 'static,
{
    // Publie Started avant d'exécuter le handler. Dans l'immense majorité
    // des cas, le snapshot créé à l'enfilement (Producers::create_job_best_effort)
    // existe déjà et cet appel réussit du premier coup — même coût qu'avant
    // l'ajout du filet de rattrapage ci-dessous. Ce n'est que si le snapshot
    // manque (écriture Redis perdue à l'enfilement) qu'on paie le coût de le
    // recréer ici, avec les données réelles du job dequeue, puis de
    // republier Started.
    debug!("Marking job {} as Started", task_id_str);
    if let Err(e) = publisher
        .update_status(&task_id_str, JobStatus::Started)
        .await
    {
        warn!(
            "Failed to publish Started for job {} (snapshot likely missing), recreating it: {}",
            task_id_str, e
        );
        if let Err(e) = publisher
            .ensure_job(&task_id_str, kind, host.as_deref())
            .await
        {
            warn!(
                "Failed to ensure progress snapshot for job {}: {}",
                task_id_str, e
            );
        } else if let Err(e) = publisher
            .update_status(&task_id_str, JobStatus::Started)
            .await
        {
            warn!(
                "Failed to publish Started for job {} even after recreating its snapshot: {}",
                task_id_str, e
            );
        }
    }

    debug!("Running job handler for job {}", task_id_str);
    let result = fut.await;

    match &result {
        Ok(_) => {
            // debug!("Publish last event for job {}", task_id_str);
            // publisher
            //     .update_progress(&task_id_str, ProgressUpdate::Backup(state.clone()))
            //     .await?;
            debug!("Marking job {} as Completed", task_id_str);
            if let Err(e) = publisher.mark_completed(&task_id_str).await {
                warn!("Failed to publish Completed for job {}: {}", task_id_str, e);
            }
        }
        Err(err) => {
            debug!("Marking job {} as Failed with reason {}", task_id_str, err);
            let msg = err.to_string();
            if let Err(e) = publisher.mark_failed(&task_id_str, &msg).await {
                warn!(
                    "Failed to publish Failed for job {} ({}): {}",
                    task_id_str, msg, e
                );
            }
        }
    }

    result
}
