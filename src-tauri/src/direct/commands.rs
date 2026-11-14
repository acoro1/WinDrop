use super::*;

#[tauri::command]
pub fn direct_status(state: tauri::State<'_, DirectTransport>) -> Result<Snapshot, String> {
    state.snapshot()
}
#[tauri::command]
pub fn direct_interfaces() -> Result<Vec<Interface>, String> {
    interfaces()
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
