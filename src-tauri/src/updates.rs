//! Official Tauri updater. No remote configuration or private signing material in clients.
use serde::Serialize;
use std::time::{Duration, Instant};
use tauri::{Emitter, Manager};
use tauri_plugin_updater::{Update, UpdaterExt};
use tokio::sync::Mutex;

fn secure_client(builder: reqwest_updater::ClientBuilder) -> reqwest_updater::ClientBuilder {
    // Applies to manifest AND package clients, including every redirect hop.
    builder.https_only(true)
}

fn configured_client(
    builder: reqwest_updater::ClientBuilder,
    validation: bool,
) -> reqwest_updater::ClientBuilder {
    let builder = secure_client(builder);
    // Only the explicitly built validation binary can pin its loopback test CA.
    // No OS roots are installed and the production feature set contains no override.
    #[cfg(feature = "integration-harness")]
    if validation {
        if let Some(pem) = option_env!("WINDROP_VALIDATION_CA_PEM") {
            if let Ok(cert) = reqwest_updater::Certificate::from_pem(pem.as_bytes()) {
                return builder.add_root_certificate(cert).no_proxy();
            }
        }
    }
    let _ = validation;
    builder
}

fn download_error(error: tauri_plugin_updater::Error) -> String {
    use tauri_plugin_updater::Error;
    let category = match &error {
        Error::Minisign(_)
        | Error::Base64(_)
        | Error::SignatureUtf8(_)
        | Error::SignedVersionMismatch { .. }
        | Error::MissingSignedVersion => "UPDATE_SIGNATURE_REJECTED",
        _ => "UPDATE_DOWNLOAD_FAILED",
    };
    format!("{category}: {error}")
}

#[derive(Default)]
pub struct Updates(Mutex<Cache>);
#[derive(Default)]
struct Cache {
    checked: Option<Instant>,
    update: Option<Update>,
}
#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Status {
    installed: String,
    configured: bool,
    version: Option<String>,
    notes: Option<String>,
}
fn configured(app: &tauri::AppHandle) -> bool {
    app.config().plugins.0.get("updater").is_some_and(|v| {
        v["pubkey"].as_str().is_some_and(|k| !k.trim().is_empty())
            && v["endpoints"].as_array().is_some_and(|a| {
                !a.is_empty()
                    && a.iter()
                        .all(|u| u.as_str().is_some_and(|u| u.starts_with("https://")))
            })
    })
}
#[tauri::command]
pub async fn updates_check(
    app: tauri::AppHandle,
    state: tauri::State<'_, Updates>,
    check_remote: Option<bool>,
    manual: Option<bool>,
) -> Result<Status, String> {
    let mut cache = state.0.lock().await;
    let enabled = configured(&app);
    if enabled
        && check_remote.unwrap_or(true)
        && cache.checked.is_none_or(|at| {
            at.elapsed() >= Duration::from_secs(if manual.unwrap_or(false) { 2 } else { 900 })
        })
    {
        cache.checked = Some(Instant::now()); // Also throttle network failures.
        let validation = app.config().identifier == "org.windrop.updater-validation";
        cache.update = app
            .updater_builder()
            .configure_client(move |builder| configured_client(builder, validation))
            .version_comparator(|current, release| release.version > current)
            .timeout(Duration::from_secs(20))
            .build()
            .map_err(|e| e.to_string())?
            .check()
            .await
            .map_err(|e| format!("No se pudo consultar GitHub: {e}"))?;
        if cache
            .update
            .as_ref()
            .is_some_and(|u| !u.download_url.as_str().starts_with("https://"))
        {
            cache.update = None;
            return Err("Paquete rechazado: se requiere HTTPS".into());
        }
    }
    Ok(Status {
        installed: app.package_info().version.to_string(),
        configured: enabled,
        version: cache.update.as_ref().map(|u| u.version.clone()),
        notes: cache.update.as_ref().and_then(|u| u.body.clone()),
    })
}
#[tauri::command]
pub async fn updates_install(
    app: tauri::AppHandle,
    state: tauri::State<'_, Updates>,
    consent: bool,
) -> Result<(), String> {
    if !consent {
        return Err("Se necesita consentimiento para instalar".into());
    }
    let cache = state.0.lock().await;
    let update = cache
        .update
        .as_ref()
        .ok_or("Busca una actualización válida antes de instalar")?;
    let direct = app.state::<crate::direct::DirectTransport>();
    direct
        .begin_update()
        .map_err(|e| format!("UPDATE_TRANSFER_BUSY: {e}"))?;
    let result = async {
        let mut done = 0u64;
        let bytes = update
            .download(
                |n, total| {
                    done += n as u64;
                    let _ = app.emit(
                        "update-progress",
                        serde_json::json!({"phase":"downloading","done":done,"total":total}),
                    );
                },
                || {
                    let _ = app.emit("update-progress", serde_json::json!({"phase":"verifying"}));
                },
            )
            .await
            .map_err(download_error)?;
        let _ = app.emit("update-progress", serde_json::json!({"phase":"installing"}));
        direct.stop();
        update
            .install(bytes)
            .map_err(|e| format!("No se pudo instalar: {e}"))
    }
    .await;
    direct.end_update();
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn distinguishes_signature_errors_from_download_errors() {
        assert!(
            download_error(tauri_plugin_updater::Error::MissingSignedVersion)
                .starts_with("UPDATE_SIGNATURE_REJECTED:")
        );
        assert!(
            download_error(tauri_plugin_updater::Error::Network("offline".into()))
                .starts_with("UPDATE_DOWNLOAD_FAILED:")
        );
    }
    use axum::{response::Redirect, routing::get, Router};
    use std::sync::{
        atomic::{AtomicUsize, Ordering},
        Arc,
    };

    #[tokio::test]
    async fn update_transport_rejects_https_to_http_redirects() {
        let hits = Arc::new(AtomicUsize::new(0));
        let counter = hits.clone();
        let http = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let plain_url = format!("http://{}/package", http.local_addr().unwrap());
        let http_task = tokio::spawn(async move {
            axum::serve(
                http,
                Router::new().route(
                    "/package",
                    get(move || {
                        let counter = counter.clone();
                        async move {
                            counter.fetch_add(1, Ordering::SeqCst);
                            "test-only bytes"
                        }
                    }),
                ),
            )
            .await
            .unwrap();
        });
        let cert = rcgen::generate_simple_self_signed(vec!["127.0.0.1".into()]).unwrap();
        let _ = rustls::crypto::ring::default_provider().install_default();
        let config = axum_server::tls_rustls::RustlsConfig::from_pem(
            cert.cert.pem().into_bytes(),
            cert.key_pair.serialize_pem().into_bytes(),
        )
        .await
        .unwrap();
        let tls = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        tls.set_nonblocking(true).unwrap();
        let tls_url = format!("https://{}/update", tls.local_addr().unwrap());
        let handle = axum_server::Handle::new();
        let server_handle = handle.clone();
        let tls_task = tokio::spawn(async move {
            axum_server::from_tcp_rustls(tls, config)
                .handle(server_handle)
                .serve(
                    Router::new()
                        .route(
                            "/update",
                            get(move || {
                                let target = plain_url.clone();
                                async move { Redirect::temporary(&target) }
                            }),
                        )
                        .into_make_service(),
                )
                .await
                .unwrap();
        });
        // Trust only this test certificate in these clients; no OS roots are installed.
        let build = || {
            reqwest_updater::Client::builder()
                .no_proxy()
                .timeout(Duration::from_secs(5))
                .add_root_certificate(
                    reqwest_updater::Certificate::from_pem(cert.cert.pem().as_bytes()).unwrap(),
                )
        };
        // Reproduce the old client behavior on real TLS -> HTTP sockets.
        assert_eq!(
            build()
                .build()
                .unwrap()
                .get(&tls_url)
                .send()
                .await
                .unwrap()
                .text()
                .await
                .unwrap(),
            "test-only bytes"
        );
        assert_eq!(hits.load(Ordering::SeqCst), 1);
        let result = secure_client(build())
            .build()
            .unwrap()
            .get(&tls_url)
            .send()
            .await;
        handle.shutdown();
        http_task.abort();
        tls_task.await.unwrap();
        assert!(
            result.is_err(),
            "Updater must refuse TLS-to-plaintext redirects"
        );
        assert_eq!(
            hits.load(Ordering::SeqCst),
            1,
            "No plaintext request may leave the updater"
        );
    }
}
