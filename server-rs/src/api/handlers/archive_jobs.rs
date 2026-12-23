//! Logs of the archive jobs

use axum::{
    extract::{Path, Query, State},
    http::{header, HeaderValue, StatusCode},
    response::{IntoResponse, Response},
};
use serde::Deserialize;
use ulid::Ulid;

use super::log_file::{read_log, LogRead};
use crate::api::{ApiError, ApiResult, ApiServerState};
use crate::auth::authz::CurrentUser;
use crate::jobs::layers::job_log::{job_log_path, JobLogKind};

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
        (status = 200, description = "Log, or its last megabyte", content_type = "text/plain"),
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
    archive_log(&state, &current_user, &job_id, JobLogKind::Full, &query).await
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
        (status = 200, description = "Log, or its last megabyte", content_type = "text/plain"),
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
    archive_log(&state, &current_user, &job_id, JobLogKind::Errors, &query).await
}

async fn archive_log(
    state: &ApiServerState,
    current_user: &CurrentUser,
    job_id: &str,
    kind: JobLogKind,
    query: &ArchiveLogQuery,
) -> ApiResult<Response> {
    // A run covers hosts of several owners.
    current_user.require_admin()?;
    // Only in the form that the server gives it: it is then safe in a file name and in a
    // header. The parser also accepts other spellings, such as lower case.
    if Ulid::from_string(job_id).map_or(true, |id| id.to_string() != job_id) {
        return Err(ApiError::BadRequest("Invalid job identifier".to_string()));
    }

    // The prefix belongs to the archive jobs: the logs of the other jobs cannot be reached.
    let file_name = job_log_path("archive", job_id, kind);
    let path = state.config.path.jobs_path.join(&file_name);
    if !tokio::fs::try_exists(&path).await.unwrap_or(true) {
        // Plain text: this is what the dialog of the interface displays.
        let message = "This log does not exist: it was deleted, or the run did not write any.";
        return Ok((StatusCode::NOT_FOUND, message).into_response());
    }

    if !query.download {
        return read_log(&path, LogRead::End).await;
    }
    let mut response = read_log(&path, LogRead::Whole).await?;
    let disposition = format!("attachment; filename=\"{}\"", file_name.display());
    let disposition = HeaderValue::from_str(&disposition)
        .map_err(|e| ApiError::InternalServerError(e.to_string()))?;
    response
        .headers_mut()
        .insert(header::CONTENT_DISPOSITION, disposition);
    Ok(response)
}
