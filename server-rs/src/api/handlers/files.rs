//! File management handlers

use async_zip::tokio::write::ZipFileWriter as AsyncZipWriter;
use async_zip::{Compression, StringEncoding, ZipEntryBuilder, ZipString};
use axum::{
    body::Body,
    extract::{Path, Query, State},
    http::{header, StatusCode},
    response::Response,
    Json,
};
use futures_util::io::AsyncWriteExt as FuturesAsyncWriteExt;
use std::path::{Path as FsPath, PathBuf};
use tokio::io::duplex;
use tokio::io::AsyncReadExt;
use tokio_util::io::ReaderStream;
use tracing::{debug, warn, Instrument};
// removed unused tracing_subscriber::field::debug import
use woodstock::manifest::path_guard::relative_path;
use woodstock::utils::path::{path_to_vec, unmangle, unmangle_buffer, unmangle_path}; // for read_to_end on AsyncRead/AsyncBufRead
                                                                                     // PathManifest trait not required; we read last_modified from stats

use crate::api::{dto::FileDescription, ApiError, ApiResult, ApiServerState};
use crate::auth::authz::CurrentUser;

#[derive(Debug, serde::Deserialize)]
pub struct FilesQuery {
    #[serde(rename = "sharePath")]
    pub share_path: Option<String>,
    pub path: Option<String>,
}

/// List shares or files depending on query params (matches NestJS behavior)
#[utoipa::path(
    get,
    path = "/api/hosts/{name}/backups/{id}/files",
    tag = "files",
    params(
        ("name" = String, Path, description = "Host name"),
        ("id" = String, Path, description = "Backup UUID"),
        ("sharePath" = Option<String>, Query, description = "Share path"),
        ("path" = Option<String>, Query, description = "Sub path")
    ),
    responses((status = 200, description = "List of files", body = [FileDescription]))
)]
pub async fn list_files_or_shares(
    State(state): State<ApiServerState>,
    current_user: CurrentUser,
    Path((name, id)): Path<(String, String)>,
    Query(q): Query<FilesQuery>,
) -> ApiResult<Json<Vec<FileDescription>>> {
    current_user.require_can_see_host(&name)?;
    let backup_id = uuid::Uuid::parse_str(&id).map_err(|e| ApiError::BadRequest(e.to_string()))?;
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

    let mut files = (*state.files_service).clone();
    if q.share_path.is_none() {
        let shares = files.list_shares(&name, backup_id).await?;

        Ok(Json(shares))
    } else {
        // SAFETY: share_path is Some here — the is_none() check above returned the early branch
        let share = q.share_path.unwrap();
        let subpath = q.path.unwrap_or_else(|| "/".into());
        let subpath = unmangle_buffer(&subpath);

        let files = files.list_files(&name, backup_id, &share, &subpath).await?;

        Ok(Json(files))
    }
}

#[derive(Debug, serde::Deserialize)]
pub struct DownloadQuery {
    #[serde(rename = "sharePath")]
    pub share_path: String,
    pub path: String,
}

fn sanitize_filename(s: &str) -> String {
    s.chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '_' })
        .collect()
}

/// The name of a file in the archive, or `None` if it has to be left out.
///
/// The paths of a manifest are chosen by the agent, which may be compromised, and the
/// archive is extracted on a machine that may be a Windows one: no name may lead the
/// extraction out of its directory. A name that only Windows reads differently is valid
/// elsewhere: it is renamed, so that the file is not lost.
fn zip_entry_name(path: &FsPath) -> Option<PathBuf> {
    let name = relative_path(path).ok()?;
    let parts = name.iter().enumerate().map(|(index, part)| {
        let text = part.to_string_lossy();
        // Windows drops the trailing dots and spaces: `.. ` could be `..`.
        if text.trim_end_matches(['.', ' ']).is_empty() {
            return "_".repeat(text.len()).into();
        }
        // `C:` in front is a drive for Windows.
        match text.as_bytes() {
            [letter, b':', ..] if index == 0 && letter.is_ascii_alphabetic() => {
                text.replacen(':', "_", 1).into()
            }
            _ => part.to_os_string(),
        }
    });
    Some(parts.collect())
}

/// Download an archive (ZIP) of selected files
#[utoipa::path(
    get,
    path = "/api/hosts/{name}/backups/{id}/files/download",
    tag = "files",
    params(
        ("name" = String, Path, description = "Host name"),
        ("id" = String, Path, description = "Backup UUID"),
        ("sharePath" = String, Query, description = "Share path"),
        ("path" = String, Query, description = "Sub path")
    ),
    responses((status = 200, description = "Archive file", content_type = "application/zip"))
)]
pub async fn download_archive(
    State(state): State<ApiServerState>,
    current_user: CurrentUser,
    Path((name, id)): Path<(String, String)>,
    Query(q): Query<DownloadQuery>,
    _headers: axum::http::HeaderMap,
) -> ApiResult<Response> {
    current_user.require_can_see_host(&name)?;
    // viewer créé dans la tâche d'écriture pour limiter l'usage mémoire
    let base_in_archive = sanitize_filename(&format!("{}_{}", q.share_path, q.path));
    let base_in_archive_header = base_in_archive.clone();

    let backup_id = uuid::Uuid::parse_str(&id).map_err(|e| ApiError::BadRequest(e.to_string()))?;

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

    // Prepare streaming ZIP via duplex
    let (mut writer, reader) = duplex(64 * 1024);
    let view = woodstock::view::WoodstockView::new(
        state.config.clone(),
        state.hosts.clone(),
        state.backups.clone(),
    );

    let name_c = name.clone();
    let share_c = unmangle(&q.share_path);
    let subpath_c = unmangle_path(&q.path);

    let pool_path = state.config.path.pool_path.clone();

    tokio::spawn(
        async move {
            let res: eyre::Result<()> = async {
                let mut zip = AsyncZipWriter::with_tokio(&mut writer);
                let mut view = view;

                debug!("Base path for archive: {name_c}, {backup_id}, {subpath_c:?}");

                let all = view
                    .list_all_files(&name_c, backup_id, &share_c, &subpath_c)
                    .await?;

                for manifest in all {
                    debug!("Adding to archive: {:?}", manifest.path());

                    if !manifest.is_regular_file() {
                        continue;
                    }
                    debug!("Added");

                    let manifest_path = manifest.path();
                    let Some(rel) = zip_entry_name(
                        manifest_path
                            .strip_prefix(&subpath_c)
                            .unwrap_or(manifest_path.as_path()),
                    ) else {
                        warn!(
                            "Leaving {manifest_path:?} of {name_c} out of the archive: unsafe path"
                        );
                        continue;
                    };
                    let rel = path_to_vec(&rel);

                    let reader = manifest.open_from_pool(&pool_path);

                    // Stream file content directly into the ZIP entry to avoid buffering large files in memory
                    let builder = ZipEntryBuilder::new(
                        ZipString::new(rel, StringEncoding::Utf8),
                        Compression::Deflate,
                    );

                    let mut entry = zip.write_entry_stream(builder).await?;

                    // Stream from potentially non-Unpin reader into futures::AsyncWrite entry
                    let mut buf = vec![0u8; 64 * 1024];
                    tokio::pin!(reader);
                    loop {
                        let n = reader.read(&mut buf).await?;
                        if n == 0 {
                            break;
                        }
                        FuturesAsyncWriteExt::write_all(&mut entry, &buf[..n]).await?;
                    }
                    entry.close().await?;
                }

                zip.close().await?;
                Ok(())
            }
            .await;
            if let Err(e) = res {
                tracing::error!("Failed to create ZIP archive: {}", e);
            }
        }
        .in_current_span(),
    );

    // Build response
    let body = Body::from_stream(ReaderStream::new(reader));
    let content_disposition = format!("attachment; filename=\"{}.zip\"", base_in_archive_header);
    let resp = Response::builder()
        .status(StatusCode::OK)
        .header(header::CONTENT_TYPE, "application/zip")
        .header(header::CONTENT_DISPOSITION, content_disposition)
        .body(body)
        .map_err(|e| crate::api::ApiError::InternalServerError(e.to_string()))?;
    Ok(resp)
}

#[cfg(test)]
mod tests {
    use super::*;
    use woodstock::FileManifest;

    /// The path of a manifest entry, as the download reads it.
    fn path(bytes: &str) -> PathBuf {
        FileManifest {
            path: bytes.as_bytes().to_vec(),
            ..Default::default()
        }
        .path()
    }

    #[test]
    fn a_name_cannot_lead_out_of_the_extraction_directory() {
        for hostile in ["../x", "a/../../x", "/etc/passwd", "..\\..\\x"] {
            assert_eq!(zip_entry_name(&path(hostile)), None, "{hostile}");
        }
    }

    #[test]
    fn a_name_that_windows_reads_differently_is_renamed() {
        for (name, renamed) in [
            ("C:/Windows/x", "C_/Windows/x"),
            ("c:x", "c_x"),
            ("a/.. /x", "a/___/x"),
            ("a/...", "a/___"),
        ] {
            assert_eq!(
                zip_entry_name(&path(name)),
                Some(PathBuf::from(renamed)),
                "{name}"
            );
        }
    }

    #[test]
    fn an_ordinary_name_is_kept() {
        for name in ["a/b", "..hidden", "logs/12:00", "a b./c"] {
            assert_eq!(zip_entry_name(&path(name)), Some(path(name)), "{name}");
        }
    }
}
