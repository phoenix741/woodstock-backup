//! Queue service for API business logic

use std::sync::Arc;

use apalis_redis::RedisStorage;
use eyre::Result;
use woodstock::config::Configuration;

use crate::jobs::{
    storage::ApalisRedisStorage,
    types::{ArchiveJobData, BackupQueueJob, MaintenanceJobData, RestoreJobData, ScheduleQueueJob},
};

/// Queue service for API business logic
/// Provides shared logic for REST and GraphQL endpoints
#[allow(dead_code)]
pub struct QueueService {
    /// Redis-backed storages (Apalis) par file
    schedule_storage: RedisStorage<ScheduleQueueJob>,
    backup_storage: RedisStorage<BackupQueueJob>,
    interactive_storage: RedisStorage<RestoreJobData>,
    maintenance_storage: RedisStorage<MaintenanceJobData>,
    archive_storage: RedisStorage<ArchiveJobData>,
}

impl QueueService {
    /// Create new QueueService instance
    pub async fn new(config: Arc<Configuration>) -> Result<Self> {
        let storage = ApalisRedisStorage::new(&config.redis_url()).await?;

        Ok(Self {
            schedule_storage: storage.schedule_storage,
            backup_storage: storage.backup_storage,
            interactive_storage: storage.interactive_storage,
            maintenance_storage: storage.maintenance_storage,
            archive_storage: storage.archive_storage,
        })
    }

    pub fn schedule_storage(&self) -> RedisStorage<ScheduleQueueJob> {
        self.schedule_storage.clone()
    }

    pub fn backup_storage(&self) -> RedisStorage<BackupQueueJob> {
        self.backup_storage.clone()
    }

    pub fn interactive_storage(&self) -> RedisStorage<RestoreJobData> {
        self.interactive_storage.clone()
    }

    pub fn maintenance_storage(&self) -> RedisStorage<MaintenanceJobData> {
        self.maintenance_storage.clone()
    }

    pub fn archive_storage(&self) -> RedisStorage<ArchiveJobData> {
        self.archive_storage.clone()
    }
}

/// Job status
#[derive(Debug, Clone)]
pub enum JobStatus {
    Waiting,
    Active,
    Completed,
    Failed,
    Delayed,
}
