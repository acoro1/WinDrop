//! Official Tauri updater. No remote configuration or private signing material in clients.
use serde::Serialize;
use std::time::{Duration, Instant};
use tauri::{Emitter, Manager};
use tauri_plugin_updater::{Update, UpdaterExt};
use tokio::sync::Mutex;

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
) -> Result<Status, String> {
    let mut cache = state.0.lock().await;
    let enabled = configured(&app);
    if enabled
        && cache
            .checked
            .is_none_or(|at| at.elapsed() >= Duration::from_secs(900))
    {
        cache.checked = Some(Instant::now()); // Also throttle network failures.
        cache.update = app
            .updater_builder()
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
    direct.begin_update()?;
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
            .map_err(|e| format!("Descarga o firma rechazada: {e}"))?;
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
