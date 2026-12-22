//! Access to the logs of the archive jobs, against a real Valkey/Redis (`REDIS_HOST`).

use std::future::Future;
use std::sync::{Arc, LazyLock};

use axum::{
    body::Body,
    http::{header, HeaderMap, Request, StatusCode},
    Router,
};
use futures::StreamExt;
use tower::ServiceExt;
use woodstock::config::Configuration;
use woodstock_server_rs::{
    api::{
        config::OidcConfig, routes::create_router, services::archive_logs::ArchiveJobId,
        ApiServerState,
    },
    auth::session::{create_session, SessionData},
};

const MIB: usize = 1024 * 1024;

/// The metrics are global to the process, so there can only be one API, which outlives the
/// runtime that `tokio::test` gives to each test.
static RUNTIME: LazyLock<tokio::runtime::Runtime> =
    LazyLock::new(|| tokio::runtime::Runtime::new().unwrap());
static API: LazyLock<Api> = LazyLock::new(|| RUNTIME.block_on(Api::new()));

fn with_api<F: Future<Output = ()>>(test: impl FnOnce(&'static Api) -> F) {
    let api = &*API;
    RUNTIME.block_on(test(api));
}

struct Api {
    root: tempfile::TempDir,
    config: Arc<Configuration>,
    router: Router,
    redis: redis::Client,
    oidc: OidcConfig,
}

impl Api {
    /// An API where everybody has to be logged in.
    async fn new() -> Self {
        // Two crates bring their own TLS provider: the binary has to choose as well.
        #[allow(deprecated)]
        let _ = rustls::crypto::ring::default_provider().install_default();
        let root = tempfile::tempdir().unwrap();
        let config = Arc::new(Configuration::from_backup_path(root.path().to_path_buf()));
        std::fs::create_dir_all(&config.path.jobs_path).unwrap();
        let oidc = OidcConfig {
            enabled: true,
            ..Default::default()
        };
        let state = ApiServerState::new(config.clone(), oidc.clone())
            .await
            .unwrap();
        Self {
            root,
            redis: state.redis_client.clone(),
            router: create_router(state, None),
            config,
            oidc,
        }
    }

    async fn session(&self, is_admin: bool) -> String {
        let data = SessionData {
            subject: "subject".into(),
            identity: "someone".into(),
            is_admin,
            id_token: String::new(),
        };
        create_session(&self.redis, &data, 60).await.unwrap()
    }

    fn write_log(&self, name: &str, content: &[u8]) {
        std::fs::write(self.config.path.jobs_path.join(name), content).unwrap();
    }

    async fn request(&self, session: Option<&str>, path: &str) -> axum::response::Response {
        let mut request = Request::get(format!("/api/archive-jobs/{path}"));
        if let Some(session) = session {
            let cookie = format!("{}={session}", self.oidc.cookie_name);
            request = request.header(header::COOKIE, cookie);
        }
        let request = request.body(Body::empty()).unwrap();
        self.router.clone().oneshot(request).await.unwrap()
    }

    /// As an administrator.
    async fn get(&self, path: &str) -> (StatusCode, HeaderMap, Vec<u8>) {
        let session = self.session(true).await;
        let response = self.request(Some(&session), path).await;
        let (parts, body) = response.into_parts();
        let body = axum::body::to_bytes(body, usize::MAX).await.unwrap();
        (parts.status, parts.headers, body.to_vec())
    }
}

#[test]
fn an_administrator_reads_both_logs() {
    with_api(|api| async move {
        let id = ulid::Ulid::generate().to_string();
        api.write_log(&format!("archive-{id}.log"), b"INFO started\nERROR <b>\n");
        api.write_log(&format!("archive-{id}-error.log"), b"ERROR <b>\n");

        let (status, headers, body) = api.get(&format!("{id}/log/archive.log")).await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(body, b"INFO started\nERROR <b>\n");
        assert_eq!(headers["x-log-truncated"], "false");
        assert_eq!(headers["x-log-size"], "23");
        // The content must not be interpreted by a browser.
        assert_eq!(headers[header::CONTENT_TYPE], "text/plain; charset=utf-8");
        assert_eq!(headers[header::X_CONTENT_TYPE_OPTIONS], "nosniff");

        let (_, _, body) = api.get(&format!("{id}/log/archive.error.log")).await;
        assert_eq!(body, b"ERROR <b>\n");
    });
}

#[test]
fn nobody_else_reads_them() {
    with_api(|api| async move {
        let id = ulid::Ulid::generate().to_string();
        api.write_log(&format!("archive-{id}.log"), b"secret");
        api.write_log(&format!("archive-{id}-error.log"), b"secret");
        let user = api.session(false).await;

        for log in [
            "archive.log",
            "archive.error.log",
            "archive.log?download=true",
        ] {
            let path = format!("{id}/log/{log}");
            let status = api.request(Some(&user), &path).await.status();
            assert_eq!(status, StatusCode::FORBIDDEN);
            let status = api.request(None, &path).await.status();
            assert_eq!(status, StatusCode::UNAUTHORIZED);
        }
    });
}

#[test]
fn only_the_identifier_of_an_archive_job_is_accepted() {
    with_api(|api| async move {
        let id = ulid::Ulid::generate().to_string();
        api.write_log("archive-x.log", b"secret");
        api.write_log(&format!("fsck-{id}.log"), b"secret");
        std::fs::write(api.root.path().join("secret.log"), b"secret").unwrap();

        for invalid in [
            "x".to_string(),
            "..".to_string(),
            "..%2F..%2Fsecret".to_string(),
            "x%2F..%2F..%2Fsecret".to_string(),
            "%2Fetc%2Fpasswd".to_string(),
            id.to_lowercase(),
            format!("{id}%0A"),
            format!("{id}%00"),
            format!("{id}-error"),
            uuid::Uuid::new_v4().to_string(),
        ] {
            let (status, _, body) = api.get(&format!("{invalid}/log/archive.log")).await;
            assert_eq!(status, StatusCode::BAD_REQUEST, "{invalid}");
            assert!(!String::from_utf8_lossy(&body).contains("secret"));
        }
        assert!(ArchiveJobId::parse(&id).is_some());

        // The job exists, but is not an archive job.
        let (status, _, _) = api.get(&format!("{id}/log/archive.log")).await;
        assert_eq!(status, StatusCode::NOT_FOUND);
    });
}

#[cfg(unix)]
#[test]
fn a_link_or_a_deleted_log_is_not_found() {
    with_api(|api| async move {
        let id = ulid::Ulid::generate().to_string();
        let secret = api.root.path().join("secret.log");
        std::fs::write(&secret, b"secret").unwrap();
        let link = api.config.path.jobs_path.join(format!("archive-{id}.log"));
        std::os::unix::fs::symlink(&secret, link).unwrap();

        for log in [
            "archive.log",
            "archive.error.log",
            "archive.log?download=true",
        ] {
            let (status, _, body) = api.get(&format!("{id}/log/{log}")).await;
            assert_eq!(status, StatusCode::NOT_FOUND);
            assert!(!String::from_utf8_lossy(&body).contains("secret"));
        }
    });
}

#[test]
fn a_long_log_is_displayed_from_its_first_whole_line_in_the_last_megabyte() {
    with_api(|api| async move {
        let id = ulid::Ulid::generate().to_string();
        // The last megabyte starts in the middle of a line.
        let line = format!("{}\n", "é".repeat(500));
        api.write_log(&format!("archive-{id}.log"), line.repeat(3000).as_bytes());
        // And here, in the middle of a character of the only line.
        let only_line = format!("a{}", "é".repeat(MIB));
        api.write_log(&format!("archive-{id}-error.log"), only_line.as_bytes());

        let (_, headers, body) = api.get(&format!("{id}/log/archive.log")).await;
        assert_eq!(headers["x-log-truncated"], "true");
        assert_eq!(headers["x-log-size"], "3003000");
        assert!(body.len() <= MIB && body.len() > MIB - line.len());
        let text = String::from_utf8(body).unwrap();
        assert!(text.split_inclusive('\n').all(|found| found == line));

        let (_, _, body) = api.get(&format!("{id}/log/archive.error.log")).await;
        let text = String::from_utf8(body).expect("whole characters only");
        assert!(text.len() >= MIB - 1 && text.chars().all(|c| c == 'é'));
    });
}

#[test]
fn a_character_being_written_is_left_out() {
    with_api(|api| async move {
        let id = ulid::Ulid::generate().to_string();
        api.write_log(&format!("archive-{id}.log"), b"line\n\xc3");
        let (_, _, body) = api.get(&format!("{id}/log/archive.log")).await;
        assert_eq!(body, b"line\n");
    });
}

/// 4 GB without a single block on disk: loading it would be noticed.
#[test]
fn a_huge_log_is_downloaded_piece_by_piece() {
    with_api(|api| async move {
        const SIZE: u64 = 4 << 30;
        let id = ulid::Ulid::generate().to_string();
        let name = format!("archive-{id}.log");
        let file = std::fs::File::create(api.config.path.jobs_path.join(&name)).unwrap();
        file.set_len(SIZE).unwrap();

        let session = api.session(true).await;
        let path = format!("{id}/log/archive.log?download=true");
        let response = api.request(Some(&session), &path).await;
        let headers = response.headers();
        assert_eq!(headers[header::CONTENT_LENGTH], SIZE.to_string().as_str());
        assert_eq!(
            headers[header::CONTENT_DISPOSITION],
            format!("attachment; filename=\"{name}\"").as_str()
        );

        let mut pieces = response.into_body().into_data_stream();
        for _ in 0..100 {
            let piece = pieces.next().await.unwrap().unwrap();
            assert!(piece.len() <= MIB);
        }
        drop(pieces);

        let (_, headers, body) = api.get(&format!("{id}/log/archive.log")).await;
        assert_eq!(headers["x-log-truncated"], "true");
        assert_eq!(body.len(), MIB);
    });
}

#[test]
fn a_small_log_is_downloaded_whole() {
    with_api(|api| async move {
        let id = ulid::Ulid::generate().to_string();
        let content = "line\n".repeat(MIB / 2);
        api.write_log(&format!("archive-{id}.log"), content.as_bytes());
        let (status, _, body) = api
            .get(&format!("{id}/log/archive.log?download=true"))
            .await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(body, content.as_bytes());
    });
}
