//! Reading of the log files that the API serves: those of the backups and of the archive
//! jobs.

use std::io::SeekFrom;
use std::path::Path;

use axum::{
    body::Body,
    http::{header, StatusCode},
    response::Response,
};
use tokio::fs::File;
use tokio::io::{AsyncReadExt, AsyncSeekExt};
use tokio_util::io::ReaderStream;
use tracing::Instrument;

use crate::api::{ApiError, ApiResult};

/// How much of the end of a log [`LogRead::End`] returns.
const END_BYTES: u64 = 1024 * 1024;

/// What to return of a log. They can weigh hundreds of megabytes: a file is never loaded
/// whole.
#[derive(Debug, Clone, Copy)]
pub(super) enum LogRead {
    /// The file as it is now.
    Whole,
    /// The file, then what is added to it.
    Follow,
    /// The last megabyte, from the beginning of a line.
    End,
}

impl LogRead {
    pub(super) fn following(follow: bool) -> Self {
        if follow {
            Self::Follow
        } else {
            Self::Whole
        }
    }
}

pub(super) async fn read_log(path: &Path, read: LogRead) -> ApiResult<Response> {
    match read {
        LogRead::Follow => follow_log(path),
        LogRead::Whole => {
            let (file, size) = open_log(path).await?;
            // The job may still be writing: what comes after `size` is left out.
            let body = Body::from_stream(ReaderStream::new(file.take(size)));
            text_response(body, Some(size))
        }
        LogRead::End => {
            let (file, size) = open_log(path).await?;
            let content = end_of_log(file, size)
                .await
                .map_err(|e| ApiError::InternalServerError(e.to_string()))?;
            text_response(Body::from(content), None)
        }
    }
}

async fn open_log(path: &Path) -> ApiResult<(File, u64)> {
    let not_found = |e| ApiError::NotFound(format!("Log file not found: {e}"));
    let file = File::open(path).await.map_err(not_found)?;
    let size = file.metadata().await.map_err(not_found)?.len();
    Ok((file, size))
}

async fn end_of_log(mut file: File, size: u64) -> std::io::Result<Vec<u8>> {
    let start = size.saturating_sub(END_BYTES);
    file.seek(SeekFrom::Start(start)).await?;
    let mut content = Vec::new();
    file.take(size - start).read_to_end(&mut content).await?;
    if start == 0 {
        return Ok(content);
    }
    let first_line = content
        .iter()
        .position(|byte| *byte == b'\n')
        .map_or(0, |end| end + 1);
    let mut shown = format!(
        "[Only the end of this log is shown, of {size} bytes: download it to read the rest]\n"
    )
    .into_bytes();
    shown.extend_from_slice(&content[first_line..]);
    Ok(shown)
}

/// A log is plain text, whatever it holds: a part of it is chosen by the agents.
fn text_response(body: Body, size: Option<u64>) -> ApiResult<Response> {
    let mut response = Response::builder()
        .status(StatusCode::OK)
        .header(header::CONTENT_TYPE, "text/plain; charset=utf-8")
        .header(header::X_CONTENT_TYPE_OPTIONS, "nosniff");
    if let Some(size) = size {
        response = response.header(header::CONTENT_LENGTH, size);
    }
    response
        .body(body)
        .map_err(|e| ApiError::InternalServerError(e.to_string()))
}

fn follow_log(path: &Path) -> ApiResult<Response> {
    // Streaming continu comme 'tail -f' :
    // 1) envoyer tout le contenu actuel depuis le début
    // 2) surveiller les ajouts et pousser les nouveaux octets
    use axum::body::Bytes;
    use tokio_stream::wrappers::ReceiverStream;

    let (tx, rx) = tokio::sync::mpsc::channel::<Result<Bytes, std::convert::Infallible>>(64);
    let path_clone = path.to_path_buf();

    tokio::spawn(
        async move {
            let res: eyre::Result<()> = async {
                use std::time::Duration;

                // Ouvrir le fichier et envoyer son contenu existant
                let mut file = File::open(&path_clone).await?;
                let mut pos: u64 = 0;

                // Lire le contenu initial par chunks
                let mut buf = vec![0u8; 8 * 1024];
                loop {
                    let n = file.read(&mut buf).await?;
                    if n == 0 {
                        break;
                    }
                    if tx
                        .send(Ok(Bytes::copy_from_slice(&buf[..n])))
                        .await
                        .is_err()
                    {
                        return Ok(()); // Client déconnecté
                    }
                    pos += n as u64;
                }

                // Boucle de surveillance des ajouts
                let mut interval = tokio::time::interval(Duration::from_millis(500));
                loop {
                    interval.tick().await;

                    // Si le fichier a été tronqué ou remplacé, réouvrir et repartir du début
                    let meta = match tokio::fs::metadata(&path_clone).await {
                        Ok(m) => m,
                        Err(e) => {
                            // Fichier supprimé ou inaccessible : arrêter proprement
                            tracing::warn!(
                                "Log file {:?} is not accessible anymore: {}",
                                path_clone,
                                e
                            );
                            break;
                        }
                    };
                    let size = meta.len();

                    if size < pos {
                        // Troncature/rotation : réouvrir et repartir de 0
                        file = File::open(&path_clone).await?;
                        pos = 0;
                    }

                    if size > pos {
                        file.seek(SeekFrom::Start(pos)).await?;

                        let mut remaining = size - pos;
                        while remaining > 0 {
                            let to_read = std::cmp::min(remaining, buf.len() as u64) as usize;
                            let n = file.read(&mut buf[..to_read]).await?;
                            if n == 0 {
                                break;
                            }
                            if tx
                                .send(Ok(Bytes::copy_from_slice(&buf[..n])))
                                .await
                                .is_err()
                            {
                                return Ok(()); // Client déconnecté
                            }
                            pos += n as u64;
                            remaining -= n as u64;
                        }
                    }
                }

                Ok(())
            }
            .await;

            if let Err(e) = res {
                tracing::error!("Failed to tail log file {:?}: {}", path_clone, e);
            }
        }
        .in_current_span(),
    );

    let stream = ReceiverStream::new(rx);
    let body = Body::from_stream(stream);

    let resp = Response::builder()
        .status(StatusCode::OK)
        .header(header::CONTENT_TYPE, "text/plain; charset=utf-8")
        .header(header::CACHE_CONTROL, "no-cache")
        .header("X-Accel-Buffering", "no") // Nginx: disable buffering pour streaming temps réel
        .body(body)
        .map_err(|e| ApiError::InternalServerError(e.to_string()))?;
    Ok(resp)
}
