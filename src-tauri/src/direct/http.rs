use super::*;
use axum::{
    body::{Body, Bytes},
    extract::{ConnectInfo, DefaultBodyLimit, Path, Query, Request, State},
    http::{header, HeaderMap, HeaderValue, StatusCode},
    middleware::{self, Next},
    response::{Html, IntoResponse, Response},
    routing::{get, post, put},
    Json, Router,
};
use serde::Deserialize;
use sha2::Digest;
use std::io::Write;
use tokio_stream::wrappers::ReceiverStream;

pub(super) fn router(state: DirectTransport) -> Router {
    Router::new()
        .route(
            "/",
            get(|| async { Html(include_str!("../../web/index.html")) }),
        )
        .route(
            "/client.js",
            get(|| async {
                (
                    [(header::CONTENT_TYPE, "text/javascript; charset=utf-8")],
                    include_str!("../../web/client.js"),
                )
            }),
        )
        .route("/api/pair", post(pair))
        .route("/api/state", get(state_view))
        .route("/api/uploads", post(offer))
        .route("/api/uploads/{id}", get(upload_status).delete(cancel))
        .route("/api/uploads/{id}/block", put(block))
        .route("/api/uploads/{id}/complete", post(complete))
        .route("/api/downloads", post(accept_download))
        .route("/api/downloads/{id}", axum::routing::delete(cancel))
        .route("/api/downloads/{id}/verify", post(verify_download))
        .route("/download/{id}", get(download))
        .route("/api/bundles", post(super::bundle::prepare))
        .route("/bundle/{id}", get(super::bundle::download))
        .layer(DefaultBodyLimit::max(files::BLOCK_SIZE))
        .layer(middleware::from_fn_with_state(state.clone(), guard))
        .with_state(state)
}

async fn guard(
    State(s): State<DirectTransport>,
    ConnectInfo(remote): ConnectInfo<SocketAddr>,
    req: Request,
    next: Next,
) -> Response {
    let method = req.method().clone();
    // Only log the path, never query strings, cookies, fragments or request bodies.
    let path = req
        .extensions()
        .get::<axum::extract::MatchedPath>()
        .map(|p| p.as_str())
        .unwrap_or("<otra ruta>")
        .to_owned();
    {
        let mut c = s.lock();
        c.requests_received = c.requests_received.saturating_add(1);
        if remote.ip() != std::net::IpAddr::V4(c.subnet.0) && !remote.ip().is_loopback() {
            c.remote_requests_received = c.remote_requests_received.saturating_add(1);
            c.last_remote_address = Some(remote.ip().to_string());
        }
    }
    let allowed = {
        let c = s.lock();
        let ip = match remote.ip() {
            std::net::IpAddr::V4(ip) => ip,
            _ => return StatusCode::FORBIDDEN.into_response(),
        };
        let (local, mask) = c.subnet;
        let same_subnet = (u32::from(ip) & u32::from(mask)) == (u32::from(local) & u32::from(mask));
        let host = req.headers().get(header::HOST);
        let authority = req.uri().authority();
        let expected = c.origin.split_once("://").map(|(_, h)| h).unwrap_or("");
        c.running
            && !c.updating
            && same_subnet
            && (host.is_some() || authority.is_some())
            && host.is_none_or(|val| {
                val.to_str()
                    .is_ok_and(|host| host.eq_ignore_ascii_case(expected))
            })
            && authority.is_none_or(|value| value.as_str().eq_ignore_ascii_case(expected))
            && req
                .headers()
                .get(header::ORIGIN)
                .is_none_or(|h| h.to_str().ok() == Some(c.origin.as_str()))
            && req
                .headers()
                .get("sec-fetch-site")
                .is_none_or(|h| h != "cross-site")
            && (req.method() == axum::http::Method::GET
                || req.headers().get("x-windrop").is_some_and(|h| h == "1"))
    };
    if !allowed {
        DirectTransport::log(
            &mut s.lock(),
            "request_denied",
            &format!("{} {method} {path}: 403 (subred/Host/Origin)", remote.ip()),
        );
        return (
            StatusCode::FORBIDDEN,
            "Petición fuera de la interfaz/origen local permitido",
        )
            .into_response();
    }
    let Ok(_request_permit) = s.0.requests.clone().try_acquire_owned() else {
        return (
            StatusCode::TOO_MANY_REQUESTS,
            "Demasiadas peticiones simultáneas",
        )
            .into_response();
    };
    // Disk re-reading can outlast 90 s for multi-GiB files. Only an already
    // approved session receives the longer, bounded verification deadline.
    let seconds =
        if path == "/api/uploads/{id}/complete" && auth(&s, req.headers(), remote, true).is_ok() {
            600
        } else {
            90
        };
    let mut response = match tokio::time::timeout(Duration::from_secs(seconds), next.run(req)).await
    {
        Ok(r) => r,
        Err(_) => (StatusCode::REQUEST_TIMEOUT, "Tiempo de petición agotado").into_response(),
    };
    let headers = response.headers_mut();
    headers.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    headers.insert(
        header::REFERRER_POLICY,
        HeaderValue::from_static("no-referrer"),
    );
    headers.insert(
        "x-content-type-options",
        HeaderValue::from_static("nosniff"),
    );
    headers.insert(header::CONTENT_SECURITY_POLICY,HeaderValue::from_static("default-src 'self'; script-src 'self'; style-src 'unsafe-inline'; img-src 'self' data:; media-src 'self'; connect-src 'self'; frame-ancestors 'none'; base-uri 'none'; form-action 'self'; object-src 'none'"));
    // Successful polling is counted but does not evict useful diagnostics every second.
    if path != "/api/state" || !response.status().is_success() {
        DirectTransport::log(
            &mut s.lock(),
            "http_request",
            &format!(
                "{} {method} {path}: {}",
                remote.ip(),
                response.status().as_u16()
            ),
        );
    }
    response
}
pub(super) fn auth(
    s: &DirectTransport,
    h: &HeaderMap,
    ip: SocketAddr,
    approved: bool,
) -> Result<String, ApiError> {
    let token = h
        .get(header::COOKIE)
        .and_then(|h| h.to_str().ok())
        .and_then(|h| {
            h.split(';')
                .find_map(|s| s.trim().strip_prefix("wd_session="))
        })
        .ok_or((StatusCode::UNAUTHORIZED, "Escanea un QR vigente"))?;
    if token.len() != 64 {
        return Err((StatusCode::UNAUTHORIZED, "Sesión inválida"));
    }
    let hash = files::digest(token.as_bytes());
    let mut c = s.lock();
    if c.updating {
        return Err((StatusCode::SERVICE_UNAVAILABLE, "Instalación en curso"));
    }
    let d = c
        .devices
        .values()
        .find(|d| d.secret_hash == hash && d.ip == ip.ip().to_string() && d.expires_at > now())
        .ok_or((StatusCode::UNAUTHORIZED, "Sesión caducada o revocada"))?;
    if approved && d.phase != "approved" {
        return Err((StatusCode::FORBIDDEN, "Esperando confirmación en Windows"));
    }
    let id = d.id.clone();
    c.last_activity = now();
    Ok(id)
}
pub(super) fn owned(s: &DirectTransport, id: &str, peer: &str) -> Result<(), ApiError> {
    if s.lock()
        .transfers
        .get(id)
        .is_some_and(|e| e.info.peer_id == peer)
    {
        Ok(())
    } else {
        Err((StatusCode::NOT_FOUND, "Transferencia inexistente"))
    }
}
fn owned_transfer<'a>(c: &'a Core, id: &str, peer: &str) -> Result<&'a Transfer, ApiError> {
    c.transfers
        .get(id)
        .map(|entry| &entry.info)
        .or_else(|| {
            c.history
                .iter()
                .rev()
                .find(|t| t.id == id && terminal(&t.phase))
        })
        .filter(|info| info.peer_id == peer)
        .ok_or((StatusCode::NOT_FOUND, "Transferencia inexistente"))
}
#[derive(Deserialize)]
struct Pair {
    token: String,
    name: String,
}
async fn pair(
    State(s): State<DirectTransport>,
    ConnectInfo(ip): ConnectInfo<SocketAddr>,
    Json(input): Json<Pair>,
) -> Result<Response, ApiError> {
    let secret = files::random_id().map_err(|_| bad("Aleatoriedad no disponible"))?;
    let id = files::random_id().map_err(|_| bad("Aleatoriedad no disponible"))?;
    let mut c = s.lock();
    if c.updating {
        return Err((StatusCode::SERVICE_UNAVAILABLE, "Instalación en curso"));
    }
    if c.attempts.len() >= 64 && !c.attempts.contains_key(&ip.ip().to_string()) {
        return Err((
            StatusCode::TOO_MANY_REQUESTS,
            "Demasiadas solicitudes de emparejamiento",
        ));
    }
    let attempt = c.attempts.entry(ip.ip().to_string()).or_insert((now(), 0));
    if now().saturating_sub(attempt.0) >= 60 {
        *attempt = (now(), 0);
    }
    attempt.1 += 1;
    if attempt.1 > 10 {
        return Err((
            StatusCode::TOO_MANY_REQUESTS,
            "Demasiados intentos; espera un minuto",
        ));
    }
    if c.devices.len() >= 8 {
        return Err((
            StatusCode::TOO_MANY_REQUESTS,
            "Máximo ocho dispositivos; revoca uno",
        ));
    }
    if input.token.len() != 64
        || c.pair_token.is_empty()
        || files::digest(input.token.as_bytes()) != files::digest(c.pair_token.as_bytes())
        || c.pairing_expires_at <= now()
        || !c.tls_invitation_valid(c.pairing_expires_at)
    {
        return Err((
            StatusCode::UNAUTHORIZED,
            "Invitación caducada o ya utilizada",
        ));
    }
    if input.name.trim().is_empty()
        || input.name.len() > 80
        || input.name.chars().any(char::is_control)
    {
        return Err(bad("Nombre de dispositivo inválido"));
    }
    let code = u32::from_str_radix(&id[..6], 16).unwrap_or(0) % 1_000_000;
    let device = Device {
        id: id.clone(),
        name: input.name,
        code: format!("{code:06}"),
        phase: "pending".into(),
        expires_at: now() + PAIR_TTL,
        secret_hash: files::digest(secret.as_bytes()),
        ip: ip.ip().to_string(),
    };
    c.devices.insert(id, device.clone());
    c.pair_token.clear();
    c.last_activity = now();
    DirectTransport::log(
        &mut c,
        "pair_requested",
        "Confirmar código visible en ambos dispositivos",
    );
    let cookie = format!(
        "wd_session={secret}; Path=/; HttpOnly; SameSite=Strict; Max-Age={SESSION_TTL}{}",
        if c.origin.starts_with("https:") {
            "; Secure"
        } else {
            ""
        }
    );
    Ok(([(header::SET_COOKIE, cookie)], Json(device)).into_response())
}
async fn state_view(
    State(s): State<DirectTransport>,
    ConnectInfo(ip): ConnectInfo<SocketAddr>,
    h: HeaderMap,
) -> Result<Json<serde_json::Value>, ApiError> {
    let peer = auth(&s, &h, ip, false)?;
    let c = s.lock();
    let d = c
        .devices
        .get(&peer)
        .ok_or((StatusCode::UNAUTHORIZED, "Sesión revocada"))?;
    let approved = d.phase == "approved";
    Ok(Json(
        serde_json::json!({"device":d,"secure":c.origin.starts_with("https:"),"blockSize":files::BLOCK_SIZE,"concurrency":c.settings.concurrency,
        "files":if approved {c.sources.values().map(|v|v.info.clone()).collect::<Vec<_>>()}else{vec![]},
        "transfers":if approved {
            c.transfers.values().map(|entry| &entry.info)
                .chain(c.history.iter().filter(|t| terminal(&t.phase) && !c.transfers.contains_key(&t.id)))
                .filter(|t| t.peer_id == peer)
                .collect::<Vec<_>>()
        }else{vec![]}}),
    ))
}
#[derive(Deserialize)]
struct Offer {
    name: String,
    size: u64,
}
async fn offer(
    State(s): State<DirectTransport>,
    ConnectInfo(ip): ConnectInfo<SocketAddr>,
    h: HeaderMap,
    Json(input): Json<Offer>,
) -> Result<Json<Transfer>, ApiError> {
    let peer = auth(&s, &h, ip, true)?;
    files::valid_name(&input.name).map_err(|_| bad("Nombre de archivo no permitido"))?;
    if input.size > 9_007_199_254_740_991 {
        return Err(bad("Tamaño no representable por el navegador"));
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
        return Err((
            StatusCode::TOO_MANY_REQUESTS,
            "Demasiadas transferencias pendientes",
        ));
    }
    let reserved: u64 = c
        .transfers
        .values()
        .filter(|e| e.info.direction == "incoming" && !terminal(&e.info.phase))
        .map(|e| e.info.size)
        .sum();
    if c.settings.quota_bytes > 0 && input.size > c.settings.quota_bytes.saturating_sub(reserved) {
        return Err((
            StatusCode::INSUFFICIENT_STORAGE,
            "Cuota de recepción excedida",
        ));
    }
    let id = files::random_id().map_err(|_| bad("Aleatoriedad no disponible"))?;
    let info = Transfer {
        id: id.clone(),
        peer_id: peer,
        name: input.name,
        direction: "incoming".into(),
        size: input.size,
        done: 0,
        phase: "pending".into(),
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
            bundle: vec![],
        },
    );
    DirectTransport::log(
        &mut c,
        "incoming_offer",
        "Archivo entrante pendiente de aceptación en Windows",
    );
    Ok(Json(info))
}
async fn upload_status(
    State(s): State<DirectTransport>,
    ConnectInfo(ip): ConnectInfo<SocketAddr>,
    h: HeaderMap,
    Path(id): Path<String>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let peer = auth(&s, &h, ip, true)?;
    let (info, upload) = {
        let c = s.lock();
        let info = owned_transfer(&c, &id, &peer)?;
        if info.direction != "incoming" {
            return Err((StatusCode::NOT_FOUND, "Recepción inexistente"));
        }
        (info.clone(), c.uploads.get(&id).cloned())
    };
    let (info, prefix) = match upload {
        Some(upload) if info.phase != "verifying" => {
            // Match the block writer's lock order and read the offset and hash
            // together. Verification may already own the file.
            tokio::task::spawn_blocking(move || {
                let upload = upload.try_lock();
                let c = s.lock();
                let info = owned_transfer(&c, &id, &peer)?.clone();
                let prefix = upload
                    .ok()
                    .filter(|_| {
                        matches!(info.phase.as_str(), "ready" | "receiving" | "interrupted")
                    })
                    .map(|u| files::hex(&u.hash.clone().finalize()));
                Ok::<_, ApiError>((info, prefix))
            })
            .await
            .map_err(|_| bad("No se pudo consultar el prefijo"))??
        }
        _ => (info, None),
    };
    Ok(Json(
        serde_json::json!({"transfer":info,"prefixSha256":prefix}),
    ))
}
#[derive(Deserialize)]
struct Offset {
    offset: u64,
}
async fn block(
    State(s): State<DirectTransport>,
    ConnectInfo(ip): ConnectInfo<SocketAddr>,
    h: HeaderMap,
    Path(id): Path<String>,
    Query(q): Query<Offset>,
    body: Bytes,
) -> Result<Json<serde_json::Value>, ApiError> {
    let peer = auth(&s, &h, ip, true)?;
    owned(&s, &id, &peer)?;
    let expected = h
        .get("x-block-sha256")
        .and_then(|h| h.to_str().ok())
        .ok_or(bad("Falta SHA-256 del bloque"))?
        .to_string();
    let permit =
        s.0.streams
            .lock()
            .unwrap()
            .clone()
            .try_acquire_owned()
            .map_err(|_| {
                (
                    StatusCode::TOO_MANY_REQUESTS,
                    "Cuatro flujos ocupados; reintenta",
                )
            })?;
    tokio::task::spawn_blocking(move || {
        let _permit=permit;
        if body.is_empty() || files::digest(&body)!=expected { return Err(bad("Bloque vacío o SHA-256 incorrecto")); }
        let (upload,token,size)={ let c=s.lock(); let e=c.transfers.get(&id).ok_or((StatusCode::NOT_FOUND,"Transferencia caducada"))?;
            if !matches!(e.info.phase.as_str(),"ready"|"receiving"|"interrupted") { return Err((StatusCode::CONFLICT,"Recepción no aceptada o terminada")); }
            (c.uploads.get(&id).cloned().ok_or(bad("Temporal no disponible"))?,e.cancel.clone(),e.info.size)
        };
        let mut u=upload.lock().unwrap();
        if token.is_cancelled() { return Err((StatusCode::GONE,"Cancelada")); }
        if !s.lock().transfers.get(&id).is_some_and(|e| matches!(e.info.phase.as_str(), "ready" | "receiving" | "interrupted")) {
            return Err((StatusCode::CONFLICT, "Recepción no aceptada o terminada"));
        }
        if q.offset!=u.offset { return Err((StatusCode::CONFLICT,"Offset distinto; consulta el prefijo antes de reintentar")); }
        if body.len() as u64>size.saturating_sub(u.offset) { return Err(bad("Bloque supera el tamaño aceptado")); }
        if u.file.as_mut().ok_or(bad("Temporal cerrado"))?.write_all(&body).is_err() {
            drop(u); let mut c=s.lock(); s.fail_locked(&mut c,&id,"Error de escritura; temporal descartado");
            return Err((StatusCode::INSUFFICIENT_STORAGE,"Error de escritura; temporal descartado"));
        }
        u.hash.update(&body); u.offset+=body.len() as u64;
        let offset=u.offset;
        let mut c=s.lock();
        c.last_activity=now();
        if token.is_cancelled() { return Err((StatusCode::GONE,"Cancelada")); }
        if let Some(t)=c.transfers.get_mut(&id) {
            if t.info.phase != "verifying" {
                t.info.phase="receiving".into();
                t.info.progress(offset);
            }
        }
        Ok(Json(serde_json::json!({"offset":offset,"prefixSha256":files::hex(&u.hash.clone().finalize())})))
    }).await.map_err(|_|(StatusCode::INTERNAL_SERVER_ERROR,"Fallo de escritura"))?
}
#[derive(Deserialize)]
struct Hash {
    sha256: String,
}
async fn complete(
    State(s): State<DirectTransport>,
    ConnectInfo(ip): ConnectInfo<SocketAddr>,
    h: HeaderMap,
    Path(id): Path<String>,
    Json(input): Json<Hash>,
) -> Result<Json<Transfer>, ApiError> {
    let peer = auth(&s, &h, ip, true)?;
    {
        let c = s.lock();
        let info = owned_transfer(&c, &id, &peer)?;
        if info.direction == "incoming"
            && info.phase == "completed"
            && info.sha256.as_ref() == Some(&input.sha256)
        {
            return Ok(Json(info.clone()));
        }
    }
    let permit =
        s.0.streams
            .lock()
            .unwrap()
            .clone()
            .try_acquire_owned()
            .map_err(|_| (StatusCode::TOO_MANY_REQUESTS, "Flujos ocupados; reintenta"))?;
    tokio::task::spawn_blocking(move || {
        let _permit = permit;
        let (upload, cancel) = {
            let mut c = s.lock();
            if c.updating {
                return Err((StatusCode::SERVICE_UNAVAILABLE, "Instalación en curso"));
            }
            let info = owned_transfer(&c, &id, &peer)?;
            if info.direction == "incoming"
                && info.phase == "completed"
                && info.sha256.as_ref() == Some(&input.sha256)
            {
                return Ok(Json(info.clone()));
            }
            if info.phase == "verifying" {
                return Err((
                    StatusCode::CONFLICT,
                    "Verificación en curso; consulta el estado",
                ));
            }
            let upload = c
                .uploads
                .get(&id)
                .cloned()
                .ok_or((StatusCode::CONFLICT, "Recepción no activa"))?;
            let entry = c.transfers.get_mut(&id).unwrap();
            let cancel = entry.cancel.clone();
            entry.info.phase = "verifying".into();
            entry.info.updated_at = now();
            entry.info.bytes_per_second = 0;
            entry.info.eta_seconds = None;
            (upload, cancel)
        };
        let mut u = upload.lock().unwrap();
        // Hash actual disk bytes without holding the desktop/global state lock.
        let disk_hash = u.file.as_ref().and_then(|f| {
            f.as_file().sync_all().ok()?;
            let mut hash = Sha256::default();
            let mut offset = 0;
            let mut buffer = vec![0; 128 * 1024];
            loop {
                if cancel.is_cancelled() {
                    return None;
                }
                let n = files::read_at(f.as_file(), &mut buffer, offset).ok()?;
                if n == 0 {
                    break;
                }
                hash.update(&buffer[..n]);
                offset += n as u64;
            }
            Some(files::hex(&hash.finalize()))
        });
        let mut c = s.lock();
        if c.updating {
            return Err((StatusCode::SERVICE_UNAVAILABLE, "Instalación en curso"));
        }
        let e = c
            .transfers
            .get(&id)
            .ok_or(bad("Transferencia inexistente"))?;
        if e.cancel.is_cancelled()
            || !c
                .devices
                .get(&peer)
                .is_some_and(|d| d.phase == "approved" && d.expires_at > now())
        {
            return Err((StatusCode::GONE, "Sesión cancelada"));
        }
        let hash = files::hex(&u.hash.clone().finalize());
        if u.offset != e.info.size || hash != input.sha256 || disk_hash.as_ref() != Some(&hash) {
            drop(u);
            s.fail_locked(
                &mut c,
                &id,
                "El tamaño o SHA-256 final no coincide; archivo descartado",
            );
            return Err(bad(
                "El tamaño o SHA-256 final no coincide; archivo descartado",
            ));
        }
        let target = u.target.clone();
        if files::validate_directory(target.parent().ok_or(bad("Destino inválido"))?).is_err() {
            drop(u);
            s.fail_locked(&mut c, &id, "Destino modificado; recepción descartada");
            return Err(bad("Destino modificado; recepción descartada"));
        }
        let file = u.file.take().ok_or(bad("Archivo ya cerrado"))?;
        match file.persist_noclobber(target) {
            Ok(_) => {}
            Err(_) => {
                drop(u);
                s.fail_locked(
                    &mut c,
                    &id,
                    "No se guardó: destino existente o error de disco",
                );
                return Err((
                    StatusCode::CONFLICT,
                    "No se guardó: destino existente o error de disco",
                ));
            }
        }
        let t = c.transfers.get_mut(&id).unwrap();
        t.info.phase = "completed".into();
        t.info.sha256 = Some(hash);
        t.info.progress(u.offset);
        c.uploads.remove(&id);
        s.archive(&mut c, &id);
        DirectTransport::log(
            &mut c,
            "incoming_completed",
            "Archivo original guardado sin sobrescribir; SHA-256 confirmado",
        );
        Ok(Json(c.transfers[&id].info.clone()))
    })
    .await
    .map_err(|_| {
        (
            StatusCode::INTERNAL_SERVER_ERROR,
            "Fallo al confirmar recepción",
        )
    })?
}
async fn cancel(
    State(s): State<DirectTransport>,
    ConnectInfo(ip): ConnectInfo<SocketAddr>,
    h: HeaderMap,
    Path(id): Path<String>,
) -> Result<StatusCode, ApiError> {
    let peer = auth(&s, &h, ip, true)?;
    let mut c = s.lock();
    if !terminal(&owned_transfer(&c, &id, &peer)?.phase) {
        s.cancel_locked(&mut c, &id, "cancelled");
    }
    Ok(StatusCode::NO_CONTENT)
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Accept {
    file_id: String,
}
async fn accept_download(
    State(s): State<DirectTransport>,
    ConnectInfo(ip): ConnectInfo<SocketAddr>,
    h: HeaderMap,
    Json(input): Json<Accept>,
) -> Result<Json<Transfer>, ApiError> {
    let peer = auth(&s, &h, ip, true)?;
    let id = files::random_id().map_err(|_| bad("Aleatoriedad no disponible"))?;
    let mut c = s.lock();
    if c.updating {
        return Err((StatusCode::SERVICE_UNAVAILABLE, "Instalación en curso"));
    }
    let f = &c
        .sources
        .get(&input.file_id)
        .ok_or((StatusCode::NOT_FOUND, "Archivo no compartido"))?
        .info;
    let info = Transfer {
        id: id.clone(),
        peer_id: peer,
        name: f.name.clone(),
        direction: "outgoing".into(),
        size: f.size,
        done: 0,
        phase: "accepted".into(),
        sha256: Some(f.sha256.clone()),
        started_at: now(),
        updated_at: now(),
        bytes_per_second: 0,
        eta_seconds: None,
        error: None,
    };
    if c.transfers
        .values()
        .filter(|e| !terminal(&e.info.phase))
        .count()
        >= 64
    {
        return Err((
            StatusCode::TOO_MANY_REQUESTS,
            "Demasiadas transferencias activas",
        ));
    }
    c.transfers.insert(
        id,
        Entry {
            info: info.clone(),
            cancel: CancellationToken::new(),
            file_id: Some(input.file_id),
            bundle: vec![],
        },
    );
    Ok(Json(info))
}
#[derive(Deserialize)]
struct DownloadQuery {
    #[serde(default)]
    preview: bool,
}
async fn download(
    State(s): State<DirectTransport>,
    ConnectInfo(ip): ConnectInfo<SocketAddr>,
    h: HeaderMap,
    Path(id): Path<String>,
    Query(q): Query<DownloadQuery>,
) -> Result<Response, ApiError> {
    let peer = auth(&s, &h, ip, true)?;
    owned(&s, &id, &peer)?;
    let (source, info, token) = {
        let c = s.lock();
        let e = c
            .transfers
            .get(&id)
            .ok_or((StatusCode::NOT_FOUND, "Transferencia caducada"))?;
        if e.cancel.is_cancelled() {
            return Err((StatusCode::GONE, "Transferencia cancelada"));
        }
        let source = c
            .sources
            .get(e.file_id.as_deref().unwrap_or(""))
            .ok_or((StatusCode::NOT_FOUND, "Archivo retirado"))?;
        (source.file.clone(), source.info.clone(), e.cancel.clone())
    };
    let (start, end, partial) = range(
        h.get(header::RANGE).and_then(|h| h.to_str().ok()),
        info.size,
    )?;
    let permit =
        s.0.streams
            .lock()
            .unwrap()
            .clone()
            .try_acquire_owned()
            .map_err(|_| (StatusCode::TOO_MANY_REQUESTS, "Cuatro flujos ocupados"))?;
    let (tx, rx) = tokio::sync::mpsc::channel::<Result<Bytes, std::io::Error>>(4);
    let this = s.clone();
    let tid = id.clone();
    let size = info.size;
    tokio::task::spawn_blocking(move || {
        let _permit = permit;
        let mut offset = start;
        let mut failed = false;
        while offset < end {
            if token.is_cancelled() {
                failed = true;
                break;
            }
            let mut buf = vec![0; ((end - offset).min(128 * 1024)) as usize];
            match files::read_at(&source, &mut buf, offset) {
                Ok(0) => {
                    let _ = tx.try_send(Err(std::io::Error::other("Fuente truncada")));
                    failed = true;
                    break;
                }
                Ok(n) => {
                    buf.truncate(n);
                    let sent = tokio::runtime::Handle::current().block_on(async {
                        tokio::select! {
                            _ = token.cancelled() => false,
                            result = tokio::time::timeout(Duration::from_secs(30),tx.send(Ok(Bytes::from(buf)))) => matches!(result,Ok(Ok(())))
                        }
                    });
                    if !sent {
                        failed = true;
                        break;
                    }
                    offset += n as u64;
                }
                Err(e) => {
                    let _ = tx.try_send(Err(e));
                    failed = true;
                    break;
                }
            }
            let mut c = this.lock();
            c.last_activity = now();
            if let Some(t) = c.transfers.get_mut(&tid) {
                if !t.cancel.is_cancelled()
                    && !terminal(&t.info.phase)
                    && t.info.phase != "awaiting_verification"
                {
                    t.info.phase = "sending".into();
                    t.info.progress(t.info.done.max(offset));
                }
            }
        }
        if token.is_cancelled() {
            let _ = tx.try_send(Err(std::io::Error::other("Cancelada")));
        }
        let mut c = this.lock();
        if let Some(t) = c.transfers.get_mut(&tid) {
            if !t.cancel.is_cancelled()
                && !terminal(&t.info.phase)
                && t.info.phase != "awaiting_verification"
            {
                t.info.phase = if failed {
                    "interrupted"
                } else if end == size {
                    "awaiting_verification"
                } else {
                    "partial"
                }
                .into();
                t.info.updated_at = now();
                t.info.bytes_per_second = 0;
                t.info.eta_seconds = None;
            }
        }
    });
    let mut response = Response::new(Body::from_stream(ReceiverStream::new(rx)));
    *response.status_mut() = if partial {
        StatusCode::PARTIAL_CONTENT
    } else {
        StatusCode::OK
    };
    let headers = response.headers_mut();
    headers.insert(
        header::CONTENT_LENGTH,
        HeaderValue::from_str(&(end - start).to_string()).unwrap(),
    );
    headers.insert(header::ACCEPT_RANGES, HeaderValue::from_static("bytes"));
    headers.insert(
        "x-content-sha256",
        HeaderValue::from_str(&info.sha256).unwrap(),
    );
    headers.insert(
        header::ETAG,
        HeaderValue::from_str(&format!("\"{}\"", info.sha256)).unwrap(),
    );
    if partial {
        headers.insert(
            header::CONTENT_RANGE,
            HeaderValue::from_str(&format!("bytes {start}-{}/{}", end - 1, info.size)).unwrap(),
        );
    }
    let encoded: String = info
        .name
        .as_bytes()
        .iter()
        .map(|b| format!("%{b:02X}"))
        .collect();
    let inline = q.preview && info.media_type.starts_with("audio/");
    headers.insert(
        header::CONTENT_DISPOSITION,
        HeaderValue::from_str(&format!(
            "{}; filename*=UTF-8''{encoded}",
            if inline { "inline" } else { "attachment" }
        ))
        .unwrap(),
    );
    headers.insert(
        header::CONTENT_TYPE,
        HeaderValue::from_str(if inline {
            &info.media_type
        } else {
            "application/octet-stream"
        })
        .unwrap(),
    );
    Ok(response)
}
fn range(header: Option<&str>, size: u64) -> Result<(u64, u64, bool), ApiError> {
    let Some(header) = header else {
        return Ok((0, size, false));
    };
    let (a, b) = header
        .strip_prefix("bytes=")
        .and_then(|s| s.split_once('-'))
        .ok_or((StatusCode::RANGE_NOT_SATISFIABLE, "Rango inválido"))?;
    if size == 0 || b.contains(',') {
        return Err((StatusCode::RANGE_NOT_SATISFIABLE, "Rango inválido"));
    }
    let (start, end) = if a.is_empty() {
        let suffix = b.parse::<u64>().map_err(|_| bad("Rango inválido"))?;
        (size.saturating_sub(suffix), size)
    } else {
        let start = a.parse::<u64>().map_err(|_| bad("Rango inválido"))?;
        let end = if b.is_empty() {
            size
        } else {
            b.parse::<u64>()
                .map_err(|_| bad("Rango inválido"))?
                .saturating_add(1)
                .min(size)
        };
        (start, end)
    };
    if start >= end || start >= size {
        return Err((StatusCode::RANGE_NOT_SATISFIABLE, "Rango fuera del archivo"));
    }
    Ok((start, end, true))
}
async fn verify_download(
    State(s): State<DirectTransport>,
    ConnectInfo(ip): ConnectInfo<SocketAddr>,
    h: HeaderMap,
    Path(id): Path<String>,
    Json(input): Json<Hash>,
) -> Result<Json<Transfer>, ApiError> {
    let peer = auth(&s, &h, ip, true)?;
    {
        let c = s.lock();
        let info = owned_transfer(&c, &id, &peer)?;
        if info.direction == "outgoing"
            && info.phase == "completed"
            && info.sha256.as_ref() == Some(&input.sha256)
        {
            return Ok(Json(info.clone()));
        }
    }
    // Receiving Content-Length bytes (especially zero) can beat the blocking
    // stream worker's final state publication. Wait without holding the core
    // lock; never interpret a scheduling race as a bad checksum or manufacture
    // a completed transfer. Admission and the deadline bound pending receipts.
    let deadline = std::time::Instant::now() + Duration::from_secs(5);
    loop {
        let publishing = {
            let c = s.lock();
            c.transfers.get(&id).is_some_and(|t| {
                t.info.direction == "outgoing"
                    && !t.cancel.is_cancelled()
                    && matches!(t.info.phase.as_str(), "accepted" | "sending")
                    && t.info
                        .sha256
                        .as_ref()
                        .is_none_or(|hash| hash == &input.sha256)
            })
        };
        if !publishing {
            break;
        }
        if std::time::Instant::now() >= deadline {
            return Err((
                StatusCode::CONFLICT,
                "Flujo aún no finalizado; reintenta la verificación",
            ));
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    let mut c = s.lock();
    if c.updating {
        return Err((StatusCode::SERVICE_UNAVAILABLE, "Instalación en curso"));
    }
    let info = owned_transfer(&c, &id, &peer)?;
    if info.direction != "outgoing" || info.sha256.as_ref() != Some(&input.sha256) {
        return Err(bad("SHA-256 no coincide o transferencia cancelada"));
    }
    if info.phase == "completed" {
        return Ok(Json(info.clone()));
    }
    if info.phase != "awaiting_verification" {
        return Err((
            StatusCode::CONFLICT,
            "Descarga pendiente, interrumpida o cancelada",
        ));
    }
    let t = c.transfers.get_mut(&id).unwrap();
    t.info.phase = "completed".into();
    t.info.progress(t.info.size);
    s.archive(&mut c, &id);
    DirectTransport::log(
        &mut c,
        "outgoing_verified",
        "El navegador ha confirmado SHA-256 del archivo seleccionado",
    );
    Ok(Json(c.transfers[&id].info.clone()))
}
