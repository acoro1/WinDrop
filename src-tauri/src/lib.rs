mod npcap;
use serde::Serialize;
use std::process::Command;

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
        backend: "Windows Native AWDL (not implemented)".into(),
        ready: false,
        explanation: "No hay backend AWDL de transmisión/recepción verificado para este equipo. La aplicación no inventa dispositivos ni transferencias.".into(),
    }
}

#[tauri::command]
fn wifi_adapters() -> Result<Vec<Adapter>, String> {
    #[cfg(target_os = "windows")]
    {
        // Uses a fixed, unprivileged command; user input is never interpreted as a shell command.
        let script = r#"$ErrorActionPreference='Stop'; ConvertTo-Json -InputObject @((Get-NetAdapter -Physical | Where-Object { $_.InterfaceDescription -match 'Wi-Fi|Wireless|802\.11|WLAN|Intel\(R\).*Wi|Realtek.*Wireless|MediaTek.*Wi|Qualcomm.*Wi' } | Select-Object @{N='name';E={$_.Name}},@{N='description';E={$_.InterfaceDescription}},@{N='status';E={[string]$_.Status}},@{N='driverVersion';E={[string]$_.DriverVersion}})) -Compress -Depth 3"#;
        let output = Command::new("powershell.exe")
            .args(["-NoProfile", "-NonInteractive", "-Command", script])
            .output().map_err(|e| format!("PowerShell no disponible: {e}"))?;
        if !output.status.success() { return Err(String::from_utf8_lossy(&output.stderr).to_string()); }
        let raw = String::from_utf8_lossy(&output.stdout);
        let value: serde_json::Value = serde_json::from_str(raw.trim()).map_err(|e| format!("Error leyendo adaptadores: {e}"))?;
        let values: Vec<serde_json::Value> = match value { serde_json::Value::Array(a) => a, serde_json::Value::Null => vec![], x => vec![x] };
        return Ok(values.into_iter().map(|v| Adapter {
            name: v.get("name").and_then(|x| x.as_str()).unwrap_or("").to_owned(),
            description: v.get("description").and_then(|x| x.as_str()).unwrap_or("").to_owned(),
            status: v.get("status").and_then(|x| x.as_str()).unwrap_or("").to_owned(),
            driver_version: v.get("driverVersion").and_then(|x| x.as_str()).unwrap_or("").to_owned(),
        }).collect());
    }
    #[cfg(not(target_os = "windows"))]
    { Err("Esta detección solo funciona en Windows".into()) }
}

#[tauri::command]
fn radio_diagnostics() -> Result<serde_json::Value, String> {
    #[cfg(target_os = "windows")]
    {
        // Script is bundled in the application: no shell input from the UI.
        let script = include_str!("radio_probe.ps1");
        let output = Command::new("powershell.exe")
            .args(["-NoProfile", "-NonInteractive", "-Command", script])
            .output()
            .map_err(|e| format!("No se pudo iniciar PowerShell: {e}"))?;
        if !output.status.success() {
            return Err(format!("Diagnóstico fallido: {}", String::from_utf8_lossy(&output.stderr)));
        }
        // Windows PowerShell writes JSON in the active ANSI/OEM code page or UTF-16
        // depending on the environment; force lossless JSON for typical UTF-8 setups.
        let raw = String::from_utf8_lossy(&output.stdout);
        serde_json::from_str(raw.trim_start_matches('\u{feff}').trim())
            .map_err(|e| format!("Respuesta de diagnóstico inválida: {e}"))
    }
    #[cfg(not(target_os = "windows"))]
    { Err("El diagnóstico de radio solamente está disponible en Windows".into()) }
}

#[tauri::command]
fn discover_peers() -> Result<Vec<String>, String> {
    Err("Descubrimiento no disponible: todavía no existe un backend AWDL nativo validado".into())
}

#[tauri::command]
fn send_files(_paths: Vec<String>, _peer_id: String) -> Result<(), String> {
    Err("Envío no disponible: falta implementar el enlace de radio AWDL".into())
}

#[tauri::command]
fn npcap_interfaces() -> Result<serde_json::Value, String> {
    serde_json::to_value(npcap::interfaces()?).map_err(|e| e.to_string())
}

#[tauri::command]
fn npcap_capture(interface: String) -> Result<serde_json::Value, String> {
    serde_json::to_value(npcap::capture_passive(interface)?).map_err(|e| e.to_string())
}

pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .invoke_handler(tauri::generate_handler![app_status, wifi_adapters, radio_diagnostics, discover_peers, send_files, npcap_interfaces, npcap_capture])
        .run(tauri::generate_context!())
        .expect("No se pudo iniciar WinDrop");
}
