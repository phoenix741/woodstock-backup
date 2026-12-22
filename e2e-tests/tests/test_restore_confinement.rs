//! A manifest must not make a restore write out of its destination: a compromised agent
//! chooses the content of the manifest, and the restore may be done on another machine.
//!
//! The restores go through [`RestoreBackupMachine`], as the ones of the job worker and of
//! `ws_restore`, up to the real service of the agent.

#![cfg(unix)]

#[path = "../../woodstock-rs/tests/common/mod.rs"]
mod common;

use std::path::{Path, PathBuf};
use std::sync::Arc;

use common::{dir, symlink, tree, Fixture, HOST, SHARE};
use hyper_util::rt::TokioIo;
use tokio_util::sync::CancellationToken;
use tonic::transport::{Channel, Endpoint, Server, Uri};
use woodstock::config::{Backup, Backups, Context, Hosts, Scheduler};
use woodstock::server::backup::restore_machine::{RestoreBackupMachine, ShareSelection};
use woodstock::server::client::grpc::BackupGrpcClient;
use woodstock::woodstock_client_service_client::WoodstockClientServiceClient;
use woodstock::woodstock_client_service_server::WoodstockClientServiceServer;
use woodstock::{EventSource, FileManifest};
use woodstock_client_rs::config::{ClientConfig, ResolutionMode};
use woodstock_client_rs::server::WoodstockClient;

const PASSWORD: &str = "password";

/// Starts an agent in this process.
async fn agent(keys: &Path) -> WoodstockClientServiceClient<Channel> {
    let config = ClientConfig {
        hostname: HOST.to_string(),
        password: PASSWORD.to_string(),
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
        log_directory: None,
        allowed_paths: vec![],
        snapshot: false,
    };
    let service = WoodstockClientServiceServer::new(WoodstockClient::new(keys, &config).unwrap());

    let (client, server) = tokio::io::duplex(1024);
    tokio::spawn(
        Server::builder()
            .add_service(service)
            .serve_with_incoming(tokio_stream::once(Ok::<_, std::io::Error>(server))),
    );

    let mut client = Some(TokioIo::new(client));
    let connector = tower::service_fn(move |_: Uri| {
        let client = client.take().ok_or(std::io::ErrorKind::NotConnected);
        async move { client.map_err(std::io::Error::from) }
    });
    let endpoint = Endpoint::from_static("http://unused");
    WoodstockClientServiceClient::new(endpoint.connect_with_connector(connector).await.unwrap())
}

/// Where the tests restore.
fn destination(host: &Fixture) -> PathBuf {
    let destination = host.tmp.path().join("restored");
    std::fs::create_dir_all(&destination).unwrap();
    destination
}

/// Restores the entries of `shares` below one of `filters`.
async fn restore(host: &Fixture, backup: &Backup, shares: &[&str], filters: &[&str]) {
    let config = &host.config;
    let keys = &config.path.certificates_path;
    std::fs::create_dir_all(keys).unwrap();
    for key in ["private_key.pem", "public_key.pem"] {
        std::fs::copy(Path::new("data").join(key), keys.join(key)).unwrap();
    }
    std::fs::create_dir_all(&config.path.config_path).unwrap();
    std::fs::write(&config.path.config_path_hosts, format!("- {HOST}\n")).unwrap();
    std::fs::write(
        config.path.config_path.join(format!("{HOST}.yml")),
        format!("password: {PASSWORD}\noperations: {{}}\n"),
    )
    .unwrap();

    let client = BackupGrpcClient::with_client(HOST, "127.0.0.1", agent(keys).await, keys);
    let scheduler = Arc::new(Scheduler::new(config.clone()));
    let mut machine = RestoreBackupMachine::new(
        client,
        HOST,
        backup.id,
        &Context {
            source: EventSource::Cli,
            username: None,
        },
        None,
        config.clone(),
        Arc::new(Hosts::new(config.clone(), scheduler)),
        Arc::new(Backups::new(config.clone())),
        CancellationToken::new(),
    )
    .await
    .unwrap();

    let selections: Vec<_> = shares
        .iter()
        .map(|share| ShareSelection {
            share: *share,
            selection: filters.to_vec(),
        })
        .collect();
    let state = machine.execute(destination(host), &selections).await;
    let progression = state.unwrap().global_progression;
    assert_eq!(progression.progress_current, progression.progress_max);
}

async fn restore_entries(host: &Fixture, entries: Vec<FileManifest>) {
    let backup = host.backup(entries).await;
    restore(host, &backup, &[SHARE], &[""]).await;
}

#[tokio::test]
async fn an_absolute_path_is_not_restored() {
    let host = Fixture::new();
    let outside = host.outside();
    let before = tree(&outside);
    let absolute = |name| outside.join(name).display().to_string();

    let entries = vec![
        host.file(&absolute("file"), b"evil").await,
        dir(&absolute("dir")),
        symlink(&absolute("link"), "target"),
        host.file("legit", b"content").await,
    ];
    restore_entries(&host, entries).await;

    assert_eq!(tree(&outside), before);
    assert_eq!(tree(&destination(&host)), ["legit f:content"]);
}

#[tokio::test]
async fn a_path_with_a_parent_component_is_not_restored() {
    let host = Fixture::new();
    let outside = host.outside();
    let before = tree(&outside);

    let entries = vec![
        host.file("../outside/file", b"evil").await,
        host.file("..\\outside\\windows", b"evil").await,
        dir("a/../../outside/dir"),
        symlink("../outside/link", "target"),
        host.file("legit", b"content").await,
    ];
    restore_entries(&host, entries).await;

    assert_eq!(tree(&outside), before);
    assert_eq!(tree(&destination(&host)), ["legit f:content"]);
}

#[tokio::test]
async fn an_entry_below_a_link_is_not_restored() {
    let host = Fixture::new();
    let outside = host.outside();
    let before = tree(&outside);

    let entries = vec![
        symlink("link", &outside),
        host.file("link/file", b"evil").await,
        dir("link/dir"),
        host.file("link/sub/file", b"evil").await,
        symlink("to-file", outside.join("witness")),
        host.file("to-file", b"evil").await,
        host.file("legit", b"content").await,
    ];
    restore_entries(&host, entries).await;

    assert_eq!(tree(&outside), before);
    assert_eq!(
        tree(&destination(&host)),
        [
            "legit f:content".to_string(),
            format!("link l:{}", outside.display()),
            format!("to-file l:{}", outside.join("witness").display()),
        ]
    );
}

/// All the shares of a request are restored in the same directory.
#[tokio::test]
async fn a_link_of_a_share_does_not_divert_another_one() {
    let host = Fixture::new();
    let outside = host.outside();
    let before = tree(&outside);

    let first = vec![symlink("link", &outside)];
    let second = vec![host.file("link/file", b"evil").await];
    let backup = host
        .backup_shares(vec![("/first", first), ("/second", second)])
        .await;
    restore(&host, &backup, &["/first", "/second"], &[""]).await;

    assert_eq!(tree(&outside), before);
}

/// The link was restored by an earlier request, or is still there.
#[tokio::test]
async fn an_entry_below_a_link_that_is_not_selected_is_not_restored() {
    let host = Fixture::new();
    let outside = host.outside();
    let before = tree(&outside);

    let entries = vec![
        symlink("link", &outside),
        host.file("link/file", b"evil").await,
    ];
    let backup = host.backup(entries).await;
    std::os::unix::fs::symlink(&outside, destination(&host).join("link")).unwrap();
    restore(&host, &backup, &[SHARE], &["link/file"]).await;

    assert_eq!(tree(&outside), before);
}

#[tokio::test]
async fn a_link_that_the_machine_already_has_stays_usable() {
    let host = Fixture::new();
    let elsewhere = host.tmp.path().join("elsewhere");
    std::fs::create_dir(&elsewhere).unwrap();
    std::os::unix::fs::symlink(&elsewhere, destination(&host).join("data")).unwrap();

    let entries = vec![dir("data"), host.file("data/file", b"content").await];
    restore_entries(&host, entries).await;

    assert_eq!(tree(&elsewhere), ["file f:content"]);
}

#[tokio::test]
async fn the_target_of_a_link_is_kept_as_is() {
    let host = Fixture::new();
    let entries = vec![symlink("absolute", "/a/b"), symlink("parent", "../../x")];
    restore_entries(&host, entries).await;
    assert_eq!(
        tree(&destination(&host)),
        ["absolute l:/a/b", "parent l:../../x"]
    );
}
