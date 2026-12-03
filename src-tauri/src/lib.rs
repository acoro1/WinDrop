pub mod airdrop;
pub mod awdl;
pub mod awdl_runtime;
pub mod direct;
pub mod discovery;
pub mod files;
pub mod npcap;
pub mod radio;
pub mod transport;
pub mod updates;
pub mod wlan;
use serde::Serialize;
use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc, Mutex,
};
use std::time::{Duration, Instant};
#[cfg(windows)]
use std::{os::windows::process::CommandExt, process::Command};
use transport::TransferTransport;

#[derive(Default)]
struct AppState {
    discovery: discovery::Discovery,
    capture: Arc<Mutex<Option<Arc<AtomicBool>>>>,
    peers: Mutex<Option<(Instant, Observations)>>,
}

#[derive(Clone, Default, Serialize)]
struct Observations {
    peers: Vec<awdl::ObservedPeer>,
    services: Vec<awdl::ObservedService>,
}

struct CaptureLease {
    active: Arc<Mutex<Option<Arc<AtomicBool>>>>,
    cancel: Arc<AtomicBool>,
}
impl Drop for CaptureLease {
    fn drop(&mut self) {
        if let Ok(mut active) = self.active.lock() {
            if active
                .as_ref()
                .is_some_and(|flag| Arc::ptr_eq(flag, &self.cancel))
            {
                *active = None;
            }
        }
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Adapter {
    name: String,
    description: String,
    status: String,
    driver_version: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RadioStatus {
    backend: String,
    ready: bool,
    explanation: String,
}

#[tauri::command]
fn app_status() -> RadioStatus {
    let native = transport::NativeAwdlTransport.capabilities();
    // Deliberately truthful: a native AWDL TX/RX backend has not been demonstrated.
    RadioStatus {
        backend: "Npcap pasivo + núcleo AWDL Owly 0.4.2".into(),
        ready: native.available,
        explanation: "Núcleos AWDL/AirDrop integrados. El backend actual no implementa TX AWDL ni una interfaz IPv6 AWDL: no hay transporte operativo. La comprobación pasiva permite registrar actividad real sin concluir compatibilidad por ausencia de dispositivos.".into(),
    }
}

#[tauri::command]
fn wifi_adapters() -> Result<Vec<Adapter>, String> {
    #[cfg(target_os = "windows")]
    {
        // Uses a fixed, unprivileged command; user input is never interpreted as a shell command.
        let script = r#"[Console]::OutputEncoding=[System.Text.UTF8Encoding]::new($false); $ErrorActionPreference='Stop'; ConvertTo-Json -InputObject @((Get-NetAdapter -Physical | Where-Object { $_.InterfaceDescription -match 'Wi-Fi|Wireless|802\.11|WLAN|Intel\(R\).*Wi|Realtek.*Wireless|MediaTek.*Wi|Qualcomm.*Wi' } | Select-Object @{N='name';E={$_.Name}},@{N='description';E={$_.InterfaceDescription}},@{N='status';E={[string]$_.Status}},@{N='driverVersion';E={[string]$_.DriverVersion}})) -Compress -Depth 3"#;
        let output = Command::new("powershell.exe")
            .creation_flags(0x08000000) // CREATE_NO_WINDOW
            .args(["-NoProfile", "-NonInteractive", "-Command", script])
            .output()
            .map_err(|e| format!("PowerShell no disponible: {e}"))?;
        if !output.status.success() {
            return Err(String::from_utf8_lossy(&output.stderr).to_string());
        }
        let raw = String::from_utf8_lossy(&output.stdout);
        let value: serde_json::Value = serde_json::from_str(raw.trim())
            .map_err(|e| format!("Error leyendo adaptadores: {e}"))?;
        let values: Vec<serde_json::Value> = match value {
            serde_json::Value::Array(a) => a,
            serde_json::Value::Null => vec![],
            x => vec![x],
        };
        Ok(values
            .into_iter()
            .map(|v| Adapter {
                name: v
                    .get("name")
                    .and_then(|x| x.as_str())
                    .unwrap_or("")
                    .to_owned(),
                description: v
                    .get("description")
                    .and_then(|x| x.as_str())
                    .unwrap_or("")
                    .to_owned(),
                status: v
                    .get("status")
                    .and_then(|x| x.as_str())
                    .unwrap_or("")
                    .to_owned(),
                driver_version: v
                    .get("driverVersion")
                    .and_then(|x| x.as_str())
                    .unwrap_or("")
                    .to_owned(),
            })
            .collect())
    }
    #[cfg(not(target_os = "windows"))]
    {
        Err("Esta detección solo funciona en Windows".into())
    }
}

pub fn diagnostic_report() -> Result<serde_json::Value, String> {
    #[cfg(target_os = "windows")]
    {
        // Script is bundled in the application: no shell input from the UI.
        let script = include_str!("radio_probe.ps1");
        let output = Command::new("powershell.exe")
            .creation_flags(0x08000000) // CREATE_NO_WINDOW
            .args(["-NoProfile", "-NonInteractive", "-Command", script])
            .output()
            .map_err(|e| format!("No se pudo iniciar PowerShell: {e}"))?;
        if !output.status.success() {
            return Err(format!(
                "Diagnóstico fallido: {}",
                String::from_utf8_lossy(&output.stderr)
            ));
        }
        // The bundled script explicitly sets UTF-8 output encoding.
        let raw = String::from_utf8_lossy(&output.stdout);
        let mut value: serde_json::Value =
            serde_json::from_str(raw.trim_start_matches('\u{feff}').trim())
                .map_err(|e| format!("Respuesta de diagnóstico inválida: {e}"))?;
        match wlan::interfaces() {
            Ok(interfaces) => {
                value["nativeWlanInterfaces"] =
                    serde_json::to_value(interfaces).map_err(|e| e.to_string())?
            }
            Err(error) => value["nativeWlanError"] = error.into(),
        }
        Ok(value)
    }
    #[cfg(not(target_os = "windows"))]
    {
        Err("El diagnóstico de radio solamente está disponible en Windows".into())
    }
}

#[tauri::command]
async fn radio_diagnostics(state: tauri::State<'_, AppState>) -> Result<serde_json::Value, String> {
    let report = tauri::async_runtime::spawn_blocking(diagnostic_report)
        .await
        .map_err(|e| e.to_string())??;
    state.discovery.record_diagnostic(report.clone())?;
    Ok(report)
}

#[tauri::command]
fn discover_peers(state: tauri::State<'_, AppState>) -> Result<Observations, String> {
    let mut cache = state
        .peers
        .lock()
        .map_err(|_| "No se pudo leer el estado de peers")?;
    if cache
        .as_ref()
        .is_some_and(|(seen, _)| seen.elapsed() > Duration::from_secs(30))
    {
        *cache = None;
    }
    Ok(cache
        .as_ref()
        .map(|(_, peers)| peers.clone())
        .unwrap_or_default())
}

#[tauri::command]
fn send_files(
    paths: Vec<String>,
    peer_id: String,
    state: tauri::State<'_, AppState>,
) -> Result<(), String> {
    if paths.is_empty() || peer_id.is_empty() {
        return Err("Selecciona archivos y un destinatario AirDrop verificado".into());
    }
    state.discovery.require_transport()
}

#[tauri::command]
fn discovery_status(state: tauri::State<'_, AppState>) -> Result<discovery::Snapshot, String> {
    state.discovery.snapshot()
}

#[tauri::command]
fn start_discovery(
    interface: String,
    seconds: u16,
    apple_prepared: bool,
    state: tauri::State<'_, AppState>,
) -> Result<discovery::Snapshot, String> {
    let cancel = Arc::new(AtomicBool::new(false));
    {
        let mut active = state
            .capture
            .lock()
            .map_err(|_| "Estado de captura no disponible")?;
        if active.is_some() {
            return Err("Ya hay una captura o descubrimiento en curso".into());
        }
        *active = Some(cancel.clone());
    }
    let lease = CaptureLease {
        active: state.capture.clone(),
        cancel: cancel.clone(),
    };
    let name = interface.clone();
    let discovery = state.discovery.clone();
    state.discovery.start(
        interface,
        seconds,
        apple_prepared,
        cancel,
        move |duration, flag, update| {
            let _lease = lease;
            let evidence = serde_json::json!({
                "nativeWlan": wlan::interfaces().map_err(|e|e.to_string()),
                "npcap": npcap::interfaces().map_err(|e|e.to_string()),
                "txMeaning":"API de envío PCAP presente no demuestra TX 802.11 ni AWDL"
            });
            discovery.record_preflight(evidence)?;
            npcap::capture_live(name, duration, flag, update)
        },
    )
}

#[tauri::command]
fn stop_discovery(state: tauri::State<'_, AppState>) -> Result<discovery::Snapshot, String> {
    state.discovery.stop()
}

#[tauri::command]
async fn export_discovery_log(
    app: tauri::AppHandle,
    state: tauri::State<'_, AppState>,
) -> Result<Option<String>, String> {
    use tauri_plugin_dialog::DialogExt;
    let json = state.discovery.export_json()?;
    // No arbitrary output path is accepted over IPC: only a native Save dialog.
    tauri::async_runtime::spawn_blocking(move || {
        let Some(file) = app
            .dialog()
            .file()
            .add_filter("Registro técnico JSON", &["json"])
            .set_file_name("windrop-awdl-session.json")
            .blocking_save_file()
        else {
            return Ok(None);
        };
        let path = file.into_path().map_err(|e| e.to_string())?;
        std::fs::write(&path, json).map_err(|e| format!("No se pudo guardar el registro: {e}"))?;
        Ok(Some(path.display().to_string()))
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn prepare_files(paths: Vec<String>) -> Result<Vec<airdrop::SelectedFile>, String> {
    tauri::async_runtime::spawn_blocking(move || airdrop::inspect_files(&paths))
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn npcap_interfaces() -> Result<serde_json::Value, String> {
    tauri::async_runtime::spawn_blocking(|| {
        serde_json::to_value(npcap::interfaces()?).map_err(|e| e.to_string())
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn npcap_capture(
    interface: String,
    state: tauri::State<'_, AppState>,
) -> Result<radio::CaptureReport, String> {
    let cancel = Arc::new(AtomicBool::new(false));
    {
        let mut active = state
            .capture
            .lock()
            .map_err(|_| "Estado de captura no disponible")?;
        if active.is_some() {
            return Err("Ya hay una captura en curso".into());
        }
        *active = Some(cancel.clone());
    }
    let lease = CaptureLease {
        active: state.capture.clone(),
        cancel,
    };
    *state
        .peers
        .lock()
        .map_err(|_| "Estado de peers no disponible")? = None;
    let (_lease, report) = tauri::async_runtime::spawn_blocking(move || {
        let report = npcap::capture_passive(interface, &lease.cancel);
        (lease, report)
    })
    .await
    .map_err(|e| e.to_string())?;
    let report = report?;
    *state
        .peers
        .lock()
        .map_err(|_| "Estado de peers no disponible")? = Some((
        Instant::now(),
        Observations {
            peers: report.peers.clone(),
            services: report.services.clone(),
        },
    ));
    Ok(report)
}

#[tauri::command]
fn cancel_capture(state: tauri::State<'_, AppState>) -> Result<bool, String> {
    let active = state
        .capture
        .lock()
        .map_err(|_| "Estado de captura no disponible")?;
    if let Some(flag) = active.as_ref() {
        flag.store(true, Ordering::Relaxed);
        return Ok(true);
    }
    Ok(false)
}

pub fn run() {
    if std::env::args().any(|arg| arg == "--remove-network-permission") {
        let _ = direct::firewall::uninstall_prompt();
        return;
    }
    tauri::Builder::default()
        .manage(AppState::default())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .manage(updates::Updates::default())
        .setup(|app| {
            use tauri::Manager;
            let data = app.path().app_data_dir()?;
            let destination = app.path().download_dir()?.join("WinDrop");
            // Explicit diagnostic launches use a fresh profile, never personal settings/history.
            // Same Release binary and security checks; no test IPC or authentication bypass.
            let (data, destination) = if std::env::args().any(|arg| arg == "--isolated-validation")
            {
                let profile = tempfile::Builder::new()
                    .prefix("windrop-validation-")
                    .tempdir()?;
                let data = profile.path().join("data");
                let destination = profile.path().join("received");
                app.manage(profile);
                (data, destination)
            } else {
                (data, destination)
            };
            let mut arguments = std::env::args_os().skip(1);
            if let Some(action) = arguments.next() {
                let result = if action == "--enroll-https" {
                    let source = arguments.next().ok_or("Falta el archivo de alta HTTPS")?;
                    Some(direct::managed_tls::enroll(
                        &data,
                        std::path::Path::new(&source),
                    ))
                } else if action == "--forget-https" {
                    Some(direct::managed_tls::forget(&data))
                } else {
                    None
                };
                if let Some(result) = result {
                    result?;
                    std::process::exit(0);
                }
            }
            app.manage(direct::DirectTransport::new(data, destination));
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            updates::updates_check,
            updates::updates_install,
            direct::commands::direct_status,
            direct::commands::direct_probe,
            direct::commands::direct_interfaces,
            direct::commands::direct_firewall_status,
            direct::commands::direct_network_permission,
            direct::commands::direct_start,
            direct::commands::direct_stop,
            direct::commands::direct_rotate,
            direct::commands::direct_decide_pair,
            direct::commands::direct_revoke,
            direct::commands::direct_share,
            direct::commands::direct_receive,
            direct::commands::direct_cancel,
            direct::commands::direct_configure,
            direct::commands::direct_destination,
            direct::commands::direct_open_folder,
            app_status,
            wifi_adapters,
            radio_diagnostics,
            discover_peers,
            send_files,
            prepare_files,
            npcap_interfaces,
            npcap_capture,
            cancel_capture,
            discovery_status,
            start_discovery,
            stop_discovery,
            export_discovery_log
        ])
        .on_window_event(|window, event| {
            if matches!(event, tauri::WindowEvent::CloseRequested { .. }) {
                use tauri::Manager;
                let state = window.state::<AppState>();
                window.state::<direct::DirectTransport>().stop();
                let _ = state.discovery.stop();
                if let Ok(active) = state.capture.lock() {
                    if let Some(flag) = active.as_ref() {
                        flag.store(true, Ordering::Relaxed);
                    }
                };
            }
        })
        .run(tauri::generate_context!())
        .expect("No se pudo iniciar WinDrop");
}
