mod common;

use std::{path::PathBuf, sync::Arc, vec};

use eyre::Result;
use futures::Future;
use tokio::{
    fs::File,
    io::{AsyncWriteExt, BufWriter},
};
use woodstock::{
    config::{
        BackupStatus, Backups, Configuration, ConfigurationPath, Context, OptionalConfigurationPath,
    },
    server::{backup::save::BackupSave, client::grpc::BackupGrpcClient},
    utils::compression::CompressionFormat,
    ChunkAlgorithm, Share,
};

fn create_context() -> Context {
    Context {
        source: woodstock::EventSource::Cli,
        username: None,
    }
}

fn create_config() -> Configuration {
    Configuration {
        redis: common::redis_configuration(),
        path: ConfigurationPath::new(
            PathBuf::from("./data/server"),
            OptionalConfigurationPath {
                certificates_path: Some(PathBuf::from("./data")),
                config_path: Some(PathBuf::from("./data")),
                ..Default::default()
            },
        ),
        log_level: tracing::Level::WARN,
        cache_size: 1,
        chunk_algorithm: ChunkAlgorithm::Blake3,
        compression_format: CompressionFormat::Zstd,
    }
}

async fn server_and_client_stub(
    context: &Context,
    app_config: Arc<Configuration>,
) -> (impl Future<Output = ()>, BackupSave<BackupGrpcClient>) {
    let (serve_future, client) = common::agent_stub(PathBuf::from("./data/server")).await;

    let backups = Arc::new(Backups::new(app_config.clone()));
    let backup_id = uuid::Uuid::now_v7();
    let client = BackupSave::new(
        client,
        "localhost",
        backup_id,
        0,
        None,
        context,
        app_config,
        backups,
        tokio_util::sync::CancellationToken::new(),
    );

    (serve_future, client)
}

/// Generate a file of 1Gb containing uint128 number increasing
async fn generate_big_data() -> Result<()> {
    let file = File::create("data/big_data").await?;
    let mut file = BufWriter::new(file);

    for i in 0u32..20_971_520 {
        let bytes = i.to_be_bytes();
        file.write_all(&bytes).await?;
    }

    file.flush().await?;

    Ok(())
}

struct CleanUpTest {}

impl Drop for CleanUpTest {
    fn drop(&mut self) {
        let _ = std::fs::remove_file("data/big_data");
        let _ = std::fs::remove_dir_all("data/server");
    }
}

#[tokio::test]
async fn test_server_backup() {
    let _clean_up = CleanUpTest {};

    let current_path = std::env::current_dir().unwrap();
    let share_path = current_path.to_str().unwrap().to_string();

    let context = create_context();
    let config = Arc::new(create_config());
    let (serve_future, client) = server_and_client_stub(&context, config).await;

    tokio::spawn(async move {
        serve_future.await;
    });

    let request_future = async {
        generate_big_data().await.unwrap();

        client.authenticate("password").await.unwrap();

        client
            .init_backup_directory(&[(share_path.as_str())])
            .await
            .unwrap();

        let share = Share {
            includes: vec![],
            excludes: vec![],
            share_path: share_path.clone(),
        };

        client.synchronize_file_list(&share, None).await.unwrap();

        client.create_backup(&share_path, None).await.unwrap();

        client.close(false).await.unwrap();

        client.compact(&share_path).await.unwrap();

        client.count_references().await.unwrap();

        client.save_backup(BackupStatus::Completed).await.unwrap();
    };

    // Wait for completion, when the client request future completes
    request_future.await;
}
