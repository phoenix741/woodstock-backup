//! Backup management handlers

use axum::{
    body::Body,
    extract::{Path, Query, State},
    http::{header, StatusCode},
    response::Response,
    Json,
};
use futures::StreamExt;
use std::convert::Infallible;
use tracing::{debug, Instrument};
use uuid::Uuid;

use super::log_file::{read_log, LogRead};
use crate::api::{dto::Backup, ApiError, ApiResult, ApiServerState};
use crate::auth::authz::CurrentUser;

/// List backups for a host
#[utoipa::path(
    get,
    path = "/api/hosts/{name}/backups",
    tag = "backups",
    params(("name" = String, Path, description = "Host name")),
    responses((status = 200, description = "List of backups", body = [Backup]), (status = 404, description = "Host not found"))
)]
pub async fn list_host_backups(
    State(state): State<ApiServerState>,
    current_user: CurrentUser,
    Path(name): Path<String>,
) -> ApiResult<Json<Vec<Backup>>> {
    current_user.require_can_see_host(&name)?;
    // Validate host exists
    let hosts = state
        .hosts_service
        .list_hosts()
        .await
        .map_err(|_| ApiError::InternalServerError("Failed to list hosts".into()))?;
    if !hosts.contains(&name) {
        return Err(ApiError::NotFound(format!(
            "Can't find the host with the name {}",
            name
        )));
    }

    let backups = state
        .backups_service
        .get_backups(&name)
        .await
        .map_err(|e| {
            tracing::error!("Failed to get backups for {}: {}", name, e);
            ApiError::InternalServerError("Failed to retrieve backups".into())
        })?;
    Ok(Json(backups))
}

/// Create a new backup for a host (enqueue job)
#[utoipa::path(
    post,
    path = "/api/hosts/{name}/backups",
    tag = "backups",
    params(("name" = String, Path, description = "Host name")),
    responses(
        (status = 201, description = "Backup job enqueued"),
        (status = 202, description = "Backup already scheduled recently (idempotent)"),
        (status = 404, description = "Host not found")
    )
)]
pub async fn create_host_backup(
    State(state): State<ApiServerState>,
    current_user: CurrentUser,
    Path(name): Path<String>,
) -> ApiResult<StatusCode> {
    current_user.require_can_see_host(&name)?;
    let hosts = state
        .hosts_service
        .list_hosts()
        .await
        .map_err(|_| ApiError::InternalServerError("Failed to list hosts".into()))?;
    if !hosts.contains(&name) {
        return Err(ApiError::NotFound(format!(
            "Can't find the host with the name {}",
            name
        )));
    }

    // Enqueue backup job with uniqueness (like GraphQL create_backup)
    let mut producers = state.producers.lock().await;
    match producers
        .enqueue_backup_unique(&name, true)
        .await
        .map_err(|e| ApiError::InternalServerError(e.to_string()))?
    {
        Some(job_id) => {
            tracing::info!("Backup job enqueued for host {}: {}", name, job_id);
            Ok(StatusCode::CREATED)
        }
        None => {
            // Unicité: un job équivalent récent existe déjà
            tracing::info!("Backup already scheduled recently for host {}", name);
            Ok(StatusCode::ACCEPTED)
        }
    }
}

/// Remove a backup for a host (enqueue job)
#[utoipa::path(
    delete,
    path = "/api/hosts/{name}/backups/{id}",
    tag = "backups",
    params(
        ("name" = String, Path, description = "Host name"),
        ("id" = String, Path, description = "Backup UUID")
    ),
    responses((status = 200, description = "Delete a backup"), (status = 404, description = "Host not found"))
)]
pub async fn remove_host_backup(
    State(state): State<ApiServerState>,
    current_user: CurrentUser,
    Path((name, id)): Path<(String, String)>,
) -> ApiResult<StatusCode> {
    current_user.require_can_see_host(&name)?;
    let hosts = state
        .hosts_service
        .list_hosts()
        .await
        .map_err(|_| ApiError::InternalServerError("Failed to list hosts".into()))?;
    if !hosts.contains(&name) {
        return Err(ApiError::NotFound(format!(
            "Can't find the host with the name {}",
            name
        )));
    }

    let backup_id = Uuid::parse_str(&id).map_err(|e| ApiError::BadRequest(e.to_string()))?;

    // Validate backup exists
    let Some(backup) = state
        .backups_service
        .get_backup(&name, backup_id)
        .await
        .map_err(|e| ApiError::InternalServerError(e.to_string()))?
    else {
        return Err(ApiError::NotFound(format!(
            "Can't find the backup {} for the host {}",
            id, name
        )));
    };

    let mut producers = state.producers.lock().await;
    let job_id = producers
        .enqueue_remove(&name, backup_id, backup.number)
        .await
        .map_err(|e| ApiError::InternalServerError(e.to_string()))?;
    tracing::info!(
        "Remove backup job enqueued for host {} number {}: {}",
        name,
        backup.number,
        job_id
    );
    Ok(StatusCode::OK)
}

/// Get the application log of a backup (static or tail via query tailable=true)
#[utoipa::path(
    get,
    path = "/api/hosts/{name}/backups/{id}/log/backup.log",
    tag = "backups",
    params(
        ("name" = String, Path, description = "Host name"),
        ("id" = String, Path, description = "Backup UUID"),
        ("tailable" = bool, Query, description = "Tail the log")
    ),
    responses((status = 200, description = "Backup log", content_type = "text/plain"))
)]
pub async fn get_backup_log(
    State(state): State<ApiServerState>,
    current_user: CurrentUser,
    Path((name, id)): Path<(String, String)>,
    Query(params): Query<std::collections::HashMap<String, String>>,
) -> ApiResult<Response> {
    current_user.require_can_see_host(&name)?;
    let tailable = params
        .get("tailable")
        .and_then(|v| v.parse::<bool>().ok())
        .unwrap_or(false);

    let backup_id = Uuid::parse_str(&id).map_err(|e| ApiError::BadRequest(e.to_string()))?;

    let Some(_backup) = state
        .backups_service
        .get_backup(&name, backup_id)
        .await
        .map_err(|e| ApiError::InternalServerError(e.to_string()))?
    else {
        return Err(ApiError::NotFound(format!(
            "Backup {} not found for {}",
            id, name
        )));
    };

    let filename = state
        .backups_service
        .get_log_directory(&name, backup_id)
        .join("backup.log");

    read_log(&filename, LogRead::following(tailable)).await
}

/// Get the error log of a backup (static or tail)
#[utoipa::path(
    get,
    path = "/api/hosts/{name}/backups/{id}/log/backup.error.log",
    tag = "backups",
    params(
        ("name" = String, Path, description = "Host name"),
        ("id" = String, Path, description = "Backup UUID"),
        ("tailable" = bool, Query, description = "Tail the log")
    ),
    responses((status = 200, description = "Backup error log", content_type = "text/plain"))
)]
pub async fn get_backup_error_log(
    State(state): State<ApiServerState>,
    current_user: CurrentUser,
    Path((name, id)): Path<(String, String)>,
    Query(params): Query<std::collections::HashMap<String, String>>,
) -> ApiResult<Response> {
    current_user.require_can_see_host(&name)?;
    let tailable = params
        .get("tailable")
        .and_then(|v| v.parse::<bool>().ok())
        .unwrap_or(false);

    let backup_id = Uuid::parse_str(&id).map_err(|e| ApiError::BadRequest(e.to_string()))?;

    let Some(_backup) = state
        .backups_service
        .get_backup(&name, backup_id)
        .await
        .map_err(|e| ApiError::InternalServerError(e.to_string()))?
    else {
        return Err(ApiError::NotFound(format!(
            "Backup {} not found for {}",
            id, name
        )));
    };

    let filename = state
        .backups_service
        .get_backup_destination_directory(&name, backup_id)
        .join("backup-error.log");

    read_log(&filename, LogRead::following(tailable)).await
}

/// Get the xferLog for a backup/share
#[utoipa::path(
    get,
    path = "/api/hosts/{name}/backups/{id}/xferLog/{share}",
    tag = "backups",
    params(
        ("name" = String, Path, description = "Host name"),
        ("id" = String, Path, description = "Backup UUID"),
        ("share" = String, Path, description = "Share name")
    ),
    responses((status = 200, description = "Share transfer log", content_type = "text/plain"))
)]
pub async fn get_backup_xfer_log(
    State(state): State<ApiServerState>,
    current_user: CurrentUser,
    Path((name, id, share)): Path<(String, String, String)>,
) -> ApiResult<Response> {
    current_user.require_can_see_host(&name)?;
    // Stream log lines from manifest journal; use a channel to avoid lifetime issues
    use tokio_stream::wrappers::ReceiverStream;
    debug!("Getting xfer log for backup {id} on host {name} (share: {share})");
    let backup_id = Uuid::parse_str(&id).map_err(|e| ApiError::BadRequest(e.to_string()))?;
    let Some(_backup) = state
        .backups_service
        .get_backup(&name, backup_id)
        .await
        .map_err(|e| ApiError::InternalServerError(e.to_string()))?
    else {
        return Err(ApiError::NotFound(format!(
            "Backup {} not found for {}",
            id, name
        )));
    };
    let manifest = state.backups_service.get_manifest(&name, backup_id, &share);
    debug!("Manifest for backup {id} on host {name} (share: {share}): {manifest:?}");
    let (tx, rx) = tokio::sync::mpsc::channel::<Result<axum::body::Bytes, Infallible>>(64);

    tokio::spawn(
        async move {
            let mut stream = Box::pin(manifest.read_log_entries());
            while let Some(entry) = stream.next().await {
                let line = entry.to_log();
                if tx
                    .send(Ok(axum::body::Bytes::from(format!("{line}\n"))))
                    .await
                    .is_err()
                {
                    break;
                }
            }
        }
        .in_current_span(),
    );

    let resp = Response::builder()
        .status(StatusCode::OK)
        .header(header::CONTENT_TYPE, "text/plain; charset=utf-8")
        .body(Body::from_stream(ReceiverStream::new(rx)))
        .map_err(|e| ApiError::InternalServerError(e.to_string()))?;
    Ok(resp)
}
