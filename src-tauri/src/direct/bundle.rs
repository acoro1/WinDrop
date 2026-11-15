//! Stored ZIP64 streamed through a bounded channel; originals are never buffered in full.
use super::*;
use axum::{
    body::{Body, Bytes},
    extract::{ConnectInfo, Path, State},
    http::{header, HeaderMap, StatusCode},
    response::{IntoResponse, Response},
    Json,
};
use sha2::Digest;
use std::io::{self, Write};
use tokio_stream::wrappers::ReceiverStream;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Selection {
    file_ids: Vec<String>,
}

pub(super) async fn prepare(
    State(s): State<DirectTransport>,
    ConnectInfo(ip): ConnectInfo<SocketAddr>,
    h: HeaderMap,
    Json(input): Json<Selection>,
) -> Result<Json<Transfer>, ApiError> {
    let peer = super::http::auth(&s, &h, ip, true)?;
    if input.file_ids.is_empty() || input.file_ids.len() > 256 {
        return Err(bad("Selecciona entre 1 y 256 archivos"));
    }
    let unique: std::collections::BTreeSet<_> = input.file_ids.iter().collect();
    if unique.len() != input.file_ids.len() {
        return Err(bad("Identificadores repetidos"));
    }
    let mut c = s.lock();
    if c.updating {
        return Err((StatusCode::SERVICE_UNAVAILABLE, "Instalación en curso"));
    }
    if c.transfers
        .values()
        .filter(|e| !terminal(&e.info.phase))
        .count()
        >= 64
    {
        return Err((StatusCode::TOO_MANY_REQUESTS, "Cola completa"));
    }
    let mut size = 0u64;
    for id in &input.file_ids {
        size = size
            .checked_add(
                c.sources
                    .get(id)
                    .ok_or((StatusCode::NOT_FOUND, "Archivo retirado"))?
                    .info
                    .size,
            )
            .ok_or(bad("Lote demasiado grande"))?;
    }
    let id = files::random_id().map_err(|_| bad("Aleatoriedad no disponible"))?;
    let info = Transfer {
        id: id.clone(),
        peer_id: peer,
        name: "WinDrop-files.zip".into(),
        direction: "outgoing".into(),
        size,
        done: 0,
        phase: "accepted".into(),
        sha256: None,
        started_at: now(),
        updated_at: now(),
        bytes_per_second: 0,
        eta_seconds: None,
        error: None,
    };
    c.transfers.insert(
        id,
        Entry {
            info: info.clone(),
            cancel: CancellationToken::new(),
            file_id: None,
            bundle: input.file_ids,
        },
    );
    Ok(Json(info))
}

struct ChannelWriter {
    tx: tokio::sync::mpsc::Sender<Result<Bytes, io::Error>>,
    cancel: CancellationToken,
    digest: Arc<Mutex<(Sha256, u64)>>,
}
impl Write for ChannelWriter {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        if self.cancel.is_cancelled() {
            return Err(io::Error::other("Cancelada"));
        }
        // Bound both queue memory and stalled-reader lifetime, including ZIP metadata.
        for chunk in bytes.chunks(128 * 1024) {
            let result = tokio::runtime::Handle::current().block_on(async {
                tokio::select! {
                    _ = self.cancel.cancelled() => false,
                    r = tokio::time::timeout(Duration::from_secs(30), self.tx.send(Ok(Bytes::copy_from_slice(chunk)))) => matches!(r, Ok(Ok(())))
                }
            });
            if !result {
                return Err(io::Error::other("Descarga desconectada o cancelada"));
            }
        }
        let mut digest = self.digest.lock().unwrap();
        digest.0.update(bytes);
        digest.1 += bytes.len() as u64;
        Ok(bytes.len())
    }
    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

pub(super) async fn download(
    State(s): State<DirectTransport>,
    ConnectInfo(ip): ConnectInfo<SocketAddr>,
    h: HeaderMap,
    Path(id): Path<String>,
) -> Result<Response, ApiError> {
    let peer = super::http::auth(&s, &h, ip, true)?;
    super::http::owned(&s, &id, &peer)?;
    let permit =
        s.0.streams
            .lock()
            .unwrap()
            .clone()
            .try_acquire_owned()
            .map_err(|_| (StatusCode::TOO_MANY_REQUESTS, "Flujos ocupados; reintenta"))?;
    let (sources, cancel) = {
        let mut c = s.lock();
        let entry = c.transfers.get(&id).ok_or(bad("Lote inexistente"))?;
        if entry.bundle.is_empty()
            || !matches!(entry.info.phase.as_str(), "accepted" | "interrupted")
        {
            return Err((StatusCode::CONFLICT, "Lote no disponible"));
        }
        let sources = entry
            .bundle
            .iter()
            .map(|fid| {
                c.sources
                    .get(fid)
                    .map(|v| (v.info.clone(), v.file.clone()))
                    .ok_or((StatusCode::NOT_FOUND, "Archivo retirado"))
            })
            .collect::<Result<Vec<_>, _>>()?;
        let cancel = entry.cancel.clone();
        c.transfers.get_mut(&id).unwrap().info.phase = "sending".into();
        (sources, cancel)
    };
    let (tx, rx) = tokio::sync::mpsc::channel(4);
    tokio::task::spawn_blocking(move || {
        let _permit = permit;
        let digest = Arc::new(Mutex::new((Sha256::new(), 0u64)));
        let result = (|| -> Result<(), Box<dyn std::error::Error>> {
            let mut zip = zip::ZipWriter::new_stream(ChannelWriter {
                tx: tx.clone(),
                cancel: cancel.clone(),
                digest: digest.clone(),
            });
            let options = zip::write::SimpleFileOptions::default()
                .compression_method(zip::CompressionMethod::Stored)
                .large_file(true);
            let mut used = std::collections::BTreeSet::from(["SHA256SUMS.txt".to_lowercase()]);
            let mut manifest = String::new();
            let mut done = 0;
            for (info, file) in sources {
                let mut name = info.name.clone();
                let path = std::path::Path::new(&info.name);
                let stem = path.file_stem().and_then(|s| s.to_str()).unwrap_or("file");
                let ext = path
                    .extension()
                    .and_then(|s| s.to_str())
                    .map(|s| format!(".{s}"))
                    .unwrap_or_default();
                let mut index = 1;
                while !used.insert(name.to_lowercase()) {
                    name = format!("{stem} ({index}){ext}");
                    index += 1;
                }
                zip.start_file(&name, options)?;
                let mut offset = 0;
                let mut hash = Sha256::new();
                let mut buffer = vec![0; 128 * 1024];
                while offset < info.size {
                    if cancel.is_cancelled() {
                        return Err("Cancelada".into());
                    }
                    let length = buffer.len().min((info.size - offset) as usize);
                    let n = files::read_at(&file, &mut buffer[..length], offset)?;
                    if n == 0 {
                        return Err("Fuente truncada".into());
                    }
                    zip.write_all(&buffer[..n])?;
                    hash.update(&buffer[..n]);
                    offset += n as u64;
                    done += n as u64;
                    let mut c = s.lock();
                    c.last_activity = now();
                    if let Some(t) = c.transfers.get_mut(&id) {
                        t.info.progress(done);
                    }
                }
                if files::hex(&hash.finalize()) != info.sha256 {
                    return Err("Fuente modificada".into());
                }
                manifest.push_str(&format!("{}  {}\n", info.sha256, name));
            }
            zip.start_file("SHA256SUMS.txt", options)?;
            zip.write_all(manifest.as_bytes())?;
            zip.finish()?;
            Ok(())
        })();
        if result.is_err() {
            let _ = tx.try_send(Err(io::Error::other("Lote incompleto")));
        }
        let mut c = s.lock();
        if let Some(t) = c.transfers.get_mut(&id) {
            if !t.cancel.is_cancelled() {
                t.info.phase = if result.is_ok() {
                    "awaiting_verification"
                } else {
                    "interrupted"
                }
                .into();
                t.info.bytes_per_second = 0;
                t.info.eta_seconds = None;
            }
            if result.is_ok() {
                let digest = digest.lock().unwrap();
                t.info.sha256 = Some(files::hex(&digest.0.clone().finalize()));
                t.info.size = digest.1;
                t.info.done = digest.1;
            }
        }
    });
    Ok((
        [
            (header::CONTENT_TYPE, "application/zip"),
            (
                header::CONTENT_DISPOSITION,
                "attachment; filename=\"WinDrop-files.zip\"",
            ),
        ],
        Body::from_stream(ReceiverStream::new(rx)),
    )
        .into_response())
}
