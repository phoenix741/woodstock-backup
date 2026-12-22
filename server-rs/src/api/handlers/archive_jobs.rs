//! Logs of the archive jobs

use axum::{
    body::Body,
    extract::{Path, Query, State},
    http::{header, HeaderMap, HeaderValue},
    response::{IntoResponse, Response},
};
use serde::Deserialize;
use tokio_util::io::ReaderStream;

use crate::api::services::archive_logs::{ArchiveJobId, ArchiveLog, ArchiveLogKind};
use crate::api::{ApiError, ApiResult, ApiServerState};
use crate::auth::authz::CurrentUser;

/// Set to `true` when only the end of the log is returned.
const LOG_TRUNCATED: &str = "x-log-truncated";
/// Size in bytes of the whole log.
const LOG_SIZE: &str = "x-log-size";

#[derive(Debug, Default, Deserialize)]
pub struct ArchiveLogQuery {
    /// Get the whole file instead of its last megabyte.
    #[serde(default)]
    download: bool,
}

/// Get the complete log of an archive job
#[utoipa::path(
    get,
    path = "/api/archive-jobs/{job_id}/log/archive.log",
    tag = "archive",
    params(
        ("job_id" = String, Path, description = "Job identifier"),
        ("download" = Option<bool>, Query, description = "Download the whole file instead of displaying its last megabyte")
    ),
    responses(
        (status = 200, description = "Log, truncated if the header `x-log-truncated` is `true`", content_type = "text/plain"),
        (status = 400, description = "Invalid job identifier"),
        (status = 403, description = "Administrator privileges required"),
        (status = 404, description = "The log does not exist or no longer exists")
    )
)]
pub async fn get_archive_log(
    State(state): State<ApiServerState>,
    current_user: CurrentUser,
    Path(job_id): Path<String>,
    Query(query): Query<ArchiveLogQuery>,
) -> ApiResult<Response> {
    archive_log(&state, &current_user, &job_id, ArchiveLogKind::Full, &query).await
}

/// Get the warnings and errors of an archive job
#[utoipa::path(
    get,
    path = "/api/archive-jobs/{job_id}/log/archive.error.log",
    tag = "archive",
    params(
        ("job_id" = String, Path, description = "Job identifier"),
        ("download" = Option<bool>, Query, description = "Download the whole file instead of displaying its last megabyte")
    ),
    responses(
        (status = 200, description = "Log, truncated if the header `x-log-truncated` is `true`", content_type = "text/plain"),
        (status = 400, description = "Invalid job identifier"),
        (status = 403, description = "Administrator privileges required"),
        (status = 404, description = "The log does not exist or no longer exists")
    )
)]
pub async fn get_archive_error_log(
    State(state): State<ApiServerState>,
    current_user: CurrentUser,
    Path(job_id): Path<String>,
    Query(query): Query<ArchiveLogQuery>,
) -> ApiResult<Response> {
    archive_log(
        &state,
        &current_user,
        &job_id,
        ArchiveLogKind::Errors,
        &query,
    )
    .await
}

async fn archive_log(
    state: &ApiServerState,
    current_user: &CurrentUser,
    job_id: &str,
    kind: ArchiveLogKind,
    query: &ArchiveLogQuery,
) -> ApiResult<Response> {
    // A run covers hosts of several owners.
    current_user.require_admin()?;
    let job_id = ArchiveJobId::parse(job_id)
        .ok_or_else(|| ApiError::BadRequest("Invalid job identifier".to_string()))?;

    let unreadable = |err: std::io::Error| {
        tracing::error!("Failed to read the log of an archive job: {err}");
        ApiError::InternalServerError("Failed to read the log".to_string())
    };
    let log = ArchiveLog::open(&state.config.path.jobs_path, job_id, kind)
        .await
        .map_err(unreadable)?
        .ok_or_else(|| ApiError::NotFound("This log does not exist or was deleted".to_string()))?;

    // The agents choose some of the content: it must never be taken for a page.
    let mut headers = HeaderMap::new();
    headers.insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static("text/plain; charset=utf-8"),
    );
    headers.insert(
        header::X_CONTENT_TYPE_OPTIONS,
        HeaderValue::from_static("nosniff"),
    );
    headers.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    headers.insert(LOG_SIZE, log.size().into());

    if query.download {
        let file_name = ArchiveLog::file_name(job_id, kind);
        let disposition = format!("attachment; filename=\"{}\"", file_name.display());
        headers.insert(
            header::CONTENT_DISPOSITION,
            HeaderValue::from_str(&disposition)
                .map_err(|e| ApiError::InternalServerError(e.to_string()))?,
        );
        headers.insert(header::CONTENT_LENGTH, log.size().into());
        let body = Body::from_stream(ReaderStream::new(log.into_reader()));
        return Ok((headers, body).into_response());
    }

    let tail = log.tail().await.map_err(unreadable)?;
    let truncated = if tail.truncated { "true" } else { "false" };
    headers.insert(LOG_TRUNCATED, HeaderValue::from_static(truncated));
    Ok((headers, tail.content).into_response())
}
