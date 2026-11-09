pub mod airdrop;
pub mod awdl;
pub mod npcap;
pub mod radio;
pub mod wlan;
use serde::Serialize;
use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc, Mutex,
};
use std::time::{Duration, Instant};
#[cfg(windows)]
use std::{os::windows::process::CommandExt, process::Command};

#[derive(Default)]
struct AppState {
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
    // Deliberately truthful: a native AWDL TX/RX backend has not been demonstrated.
    RadioStatus {
        backend: "Npcap pasivo + núcleo AWDL Owly 0.4.2".into(),
        ready: false,
        explanation: "Motor AWDL y AirDrop integrado. La radio Windows aún no tiene transmisión AWDL ni enlace IPv6 verificados: no se pueden realizar transferencias con Apple. La captura identifica únicamente peers AWDL observados.".into(),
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
async fn radio_diagnostics() -> Result<serde_json::Value, String> {
    tauri::async_runtime::spawn_blocking(diagnostic_report)
        .await
        .map_err(|e| e.to_string())?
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
fn send_files(paths: Vec<String>, peer_id: String) -> Result<(), String> {
    if paths.is_empty() || peer_id.is_empty() {
        return Err("Selecciona archivos y un destinatario AirDrop verificado".into());
    }
    Err("El motor de transferencia está integrado, pero falta una radio AWDL TX/RX y una ruta IPv6 verificadas. Un peer observado no es un destinatario AirDrop confirmado.".into())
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
    tauri::Builder::default()
        .manage(AppState::default())
        .plugin(tauri_plugin_dialog::init())
        .invoke_handler(tauri::generate_handler![
            app_status,
            wifi_adapters,
            radio_diagnostics,
            discover_peers,
            send_files,
            prepare_files,
            npcap_interfaces,
            npcap_capture,
            cancel_capture
        ])
        .run(tauri::generate_context!())
        .expect("No se pudo iniciar WinDrop");
}
