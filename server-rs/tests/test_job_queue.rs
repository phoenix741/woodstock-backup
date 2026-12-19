//! Behaviour of the job queues, against a real Valkey/Redis (`REDIS_HOST`).

use std::{
    sync::{
        atomic::{AtomicUsize, Ordering},
        Arc,
    },
    time::Duration,
};

use apalis::prelude::*;
use tokio::sync::mpsc;
use woodstock_server_rs::jobs::storage::{enqueue, queue_storage, worker_builder};

fn redis_url() -> String {
    let host = std::env::var("REDIS_HOST").unwrap_or_else(|_| "localhost".into());
    format!("redis://{host}/")
}

/// Every test gets its own queue, so runs never see each other's jobs.
fn queue_name(test: &str) -> String {
    format!("test:{test}:{}", ulid::Ulid::generate())
}

#[tokio::test]
async fn an_enqueued_job_reaches_a_worker_with_the_id_returned_to_the_caller() {
    let queue = queue_name("delivery");
    let mut storage = queue_storage::<u32>(&redis_url(), &queue, Duration::from_secs(60))
        .await
        .unwrap();
    let (sent, mut received) = mpsc::unbounded_channel();

    let worker =
        worker_builder("delivery", storage.clone(), 1).build(move |job: u32, task_id: TaskId| {
            let sent = sent.clone();
            async move {
                sent.send((job, task_id.to_string())).unwrap();
                Ok::<(), BoxDynError>(())
            }
        });
    let running = tokio::spawn(worker.run());

    // Enqueued while the worker is already idle: the common case in production.
    tokio::time::sleep(Duration::from_secs(1)).await;
    let id = enqueue(&mut storage, 42).await.unwrap();

    let delivered = tokio::time::timeout(Duration::from_secs(2), received.recv())
        .await
        .expect("an idle worker must pick the job up within 2s");
    assert_eq!(delivered, Some((42, id)));
    running.abort();
}

#[tokio::test]
async fn a_job_that_always_fails_runs_four_times_then_is_given_up() {
    let queue = queue_name("failure");
    let mut storage = queue_storage::<u32>(&redis_url(), &queue, Duration::from_secs(60))
        .await
        .unwrap();
    let runs = Arc::new(AtomicUsize::new(0));

    let counter = runs.clone();
    let worker = worker_builder("failure", storage.clone(), 1).build(move |_: u32| {
        let counter = counter.clone();
        async move {
            counter.fetch_add(1, Ordering::SeqCst);
            Err::<(), BoxDynError>("always fails".into())
        }
    });
    let running = tokio::spawn(worker.run());
    enqueue(&mut storage, 1).await.unwrap();

    tokio::time::sleep(Duration::from_secs(15)).await;
    assert_eq!(runs.load(Ordering::SeqCst), 4);
    running.abort();
}

#[tokio::test]
async fn a_busy_worker_keeps_its_job_when_another_worker_joins_the_queue() {
    let queue = queue_name("busy");
    // Shorter than the job: only a live heartbeat keeps the job where it is.
    let orphaned_after = Duration::from_secs(20);
    let mut storage = queue_storage::<u32>(&redis_url(), &queue, orphaned_after)
        .await
        .unwrap();
    let runs = Arc::new(AtomicUsize::new(0));

    let workers: Vec<_> = (0..2)
        .map(|_| {
            let counter = runs.clone();
            let worker = worker_builder("busy", storage.clone(), 1).build(move |_: u32| {
                let counter = counter.clone();
                async move {
                    counter.fetch_add(1, Ordering::SeqCst);
                    tokio::time::sleep(Duration::from_secs(35)).await;
                    Ok::<(), BoxDynError>(())
                }
            });
            tokio::spawn(worker.run())
        })
        .collect();
    enqueue(&mut storage, 1).await.unwrap();

    tokio::time::sleep(Duration::from_secs(34)).await;
    assert_eq!(runs.load(Ordering::SeqCst), 1);
    for worker in &workers {
        assert!(!worker.is_finished(), "both workers must stay registered");
    }
    workers.iter().for_each(|w| w.abort());
}
