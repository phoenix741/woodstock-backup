//! In-process agent and server client shared by the server tests.

use std::path::{Path, PathBuf};

use futures::Future;
use hyper_util::rt::TokioIo;
use tonic::transport::{Endpoint, Server, Uri};
use tower::service_fn;
use woodstock::{
    server::client::grpc::BackupGrpcClient,
    woodstock_client_service_client::WoodstockClientServiceClient,
    woodstock_client_service_server::WoodstockClientServiceServer,
};
use woodstock_client_rs::config::{ClientConfig, ResolutionMode};
use woodstock_client_rs::server::WoodstockClient;

/// Starts an agent allowed to read `allowed_path` and connects a server client to it.
/// The returned future serves the agent and must be spawned by the caller.
pub async fn agent_stub(allowed_path: PathBuf) -> (impl Future<Output = ()>, BackupGrpcClient) {
    let config_path = Path::new("./data");

    let config = ClientConfig {
        hostname: "localhost".to_string(),
        password: "password".to_string(),
        bind: "localhost".to_string(),
        secret: "secret".to_string(),
        acl: false,
        xattr: false,
        resolution_mode: ResolutionMode::default(),
        mdns_interfaces: None,
        server: None,
        disable_restauration: false,
        backup_timeout: 1000,
        max_backup_seconds: 1000,
        log_directory: Some(PathBuf::from("./data")),
        allowed_paths: vec![allowed_path],
        snapshot: false,
    };

    let woodstock_client = WoodstockClient::new(config_path, &config).unwrap();

    let (client, server) = tokio::io::duplex(1024);

    let serve_future = async {
        let result = Server::builder()
            .add_service(WoodstockClientServiceServer::new(woodstock_client))
            .serve_with_incoming(tokio_stream::once(Ok::<_, std::io::Error>(server)))
            .await;

        assert!(result.is_ok());
    };

    // Connect to the agent through the in-memory duplex stream
    // The URL will be ignored.
    let mut client = Some(client);
    let channel = Endpoint::try_from("http://any.url")
        .unwrap()
        .connect_with_connector(service_fn(move |_: Uri| {
            let client = client.take();

            async move {
                if let Some(client) = client {
                    Ok(TokioIo::new(client))
                } else {
                    Err(std::io::Error::new(
                        std::io::ErrorKind::Other,
                        "Client already taken",
                    ))
                }
            }
        }))
        .await
        .unwrap();

    let client = WoodstockClientServiceClient::new(channel);
    let client = BackupGrpcClient::with_client("localhost", "127.0.0.1", client, config_path);

    (serve_future, client)
}

/// Redis host of the test environment.
pub fn redis_configuration() -> woodstock::config::RedisConfiguration {
    let redis_host = std::env::var("REDIS_HOST").unwrap_or_else(|_| "localhost".to_string());
    woodstock::config::RedisConfiguration {
        host: redis_host,
        port: 6379,
    }
}

/// Context of a backup launched from the command line.
pub fn context() -> woodstock::config::Context {
    woodstock::config::Context {
        source: woodstock::EventSource::Cli,
        username: None,
    }
}
