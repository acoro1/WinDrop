use super::*;

#[tauri::command]
pub fn direct_status(state: tauri::State<'_, DirectTransport>) -> Result<Snapshot, String> {
    state.snapshot()
}
#[tauri::command]
pub async fn direct_interfaces() -> Result<Vec<Interface>, String> {
    tauri::async_runtime::spawn_blocking(interfaces)
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn direct_firewall_status(
    state: tauri::State<'_, DirectTransport>,
) -> Result<firewall::Status, String> {
    let snapshot = state.snapshot()?;
    tauri::async_runtime::spawn_blocking(move || {
        firewall::inspect(snapshot.listen_address.filter(|_| snapshot.running))
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn direct_network_permission(
    state: tauri::State<'_, DirectTransport>,
    consent: bool,
    plan_id: Option<String>,
    remove: Option<bool>,
) -> Result<firewall::Status, String> {
    if !consent {
        return Err("Network permission requires explicit consent".into());
    }
    let snapshot = state.snapshot()?;
    let bound = snapshot.listen_address.filter(|_| snapshot.running);
    if remove.unwrap_or(false)
        && snapshot
            .transfers
            .iter()
            .any(|t| !super::terminal(&t.phase))
    {
        return Err("Finish transfers before removing network permission".into());
    }
    let plan_id = plan_id.ok_or("Review network permission scope first")?;
    tauri::async_runtime::spawn_blocking(move || {
        firewall::mutate(bound, consent, &plan_id, remove.unwrap_or(false))
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn direct_probe(state: tauri::State<'_, DirectTransport>) -> Result<String, String> {
    state.probe().await
}
#[tauri::command]
pub async fn direct_start(
    state: tauri::State<'_, DirectTransport>,
    address: String,
    port: u16,
    allow_plaintext: bool,
) -> Result<Snapshot, String> {
    state.start(address, port, allow_plaintext).await
}
#[tauri::command]
pub fn direct_stop(state: tauri::State<'_, DirectTransport>) {
    state.stop();
}
#[tauri::command]
pub fn direct_rotate(state: tauri::State<'_, DirectTransport>) -> Result<(), String> {
    state.rotate()
}
#[tauri::command]
pub fn direct_decide_pair(
    state: tauri::State<'_, DirectTransport>,
    peer: String,
    accept: bool,
) -> Result<(), String> {
    state.pair(&peer, accept)
}
#[tauri::command]
pub fn direct_revoke(state: tauri::State<'_, DirectTransport>, peer: String) -> Result<(), String> {
    state.revoke(&peer)
}
#[tauri::command]
pub async fn direct_share(
    state: tauri::State<'_, DirectTransport>,
    paths: Vec<String>,
) -> Result<(), String> {
    let s = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || s.send(paths))
        .await
        .map_err(|e| e.to_string())?
}
#[tauri::command]
pub fn direct_receive(
    state: tauri::State<'_, DirectTransport>,
    id: String,
    accept: bool,
) -> Result<(), String> {
    state.receive(&id, accept)
}
#[tauri::command]
pub fn direct_cancel(state: tauri::State<'_, DirectTransport>, id: String) -> Result<(), String> {
    state.cancel(&id)
}
#[tauri::command]
pub fn direct_configure(
    state: tauri::State<'_, DirectTransport>,
    settings: Settings,
) -> Result<(), String> {
    state.configure(settings)
}

#[tauri::command]
pub fn direct_destination(
    state: tauri::State<'_, DirectTransport>,
    destination: std::path::PathBuf,
) -> Result<(), String> {
    state.set_destination(destination)
}

#[tauri::command]
pub fn direct_open_folder(
    state: tauri::State<'_, DirectTransport>,
    transfer_id: Option<String>,
) -> Result<(), String> {
    let path = state.folder(transfer_id.as_deref())?;
    if !path.is_dir() {
        return Err("La carpeta ya no está disponible".into());
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        let raw = path.to_string_lossy();
        let folder = if let Some(unc) = raw.strip_prefix(r"\\?\UNC\") {
            format!(r"\\{unc}")
        } else {
            raw.strip_prefix(r"\\?\").unwrap_or(&raw).to_string()
        };
        std::process::Command::new("explorer.exe")
            .creation_flags(0x08000000)
            .arg(folder)
            .spawn()
            .map_err(|e| e.to_string())?;
        Ok(())
    }
    #[cfg(not(windows))]
    Err("Abrir carpeta solo está disponible en Windows".into())
}
