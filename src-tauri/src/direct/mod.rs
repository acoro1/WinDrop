//! WinDrop Direct: local browser transport, independent of the AWDL radio gate.
pub mod commands;
pub use crate::transport::Transfer;
mod bundle;
pub mod firewall;
mod http;
pub(crate) mod managed_tls;
pub mod network;
#[cfg(test)]
mod tests;
mod tls;
use crate::{
    files,
    transport::{Capabilities, TransferTransport},
};
use serde::{Deserialize, Serialize};
use sha2::Sha256;
use std::{
    collections::BTreeMap,
    fs::File,
    net::{Ipv4Addr, SocketAddr},
    path::PathBuf,
    sync::{Arc, Mutex},
    time::{Duration, SystemTime, UNIX_EPOCH},
};
use tempfile::NamedTempFile;
use tokio::sync::Semaphore;
use tokio_util::sync::CancellationToken;

pub(super) const PAIR_TTL: u64 = 120;
pub(super) const SESSION_TTL: u64 = 3600;
pub(super) fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}
pub(super) type ApiError = (axum::http::StatusCode, &'static str);
pub(super) fn bad(message: &'static str) -> ApiError {
    (axum::http::StatusCode::BAD_REQUEST, message)
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Settings {
    pub destination: PathBuf,
    /// Zero means use current free space minus the reserved safety margin.
    pub quota_bytes: u64,
    pub tls_cert: Option<PathBuf>,
    pub tls_key: Option<PathBuf>,
    pub hostname: String,
    #[serde(default = "default_concurrency")]
    pub concurrency: usize,
}
fn default_concurrency() -> usize {
    2
}
#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Device {
    pub id: String,
    pub name: String,
    pub code: String,
    pub phase: String,
    pub expires_at: u64,
    #[serde(skip)]
    pub(super) secret_hash: String,
    #[serde(skip)]
    pub(super) ip: String,
}
#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SharedFile {
    pub id: String,
    pub name: String,
    pub size: u64,
    pub sha256: String,
    pub media_type: String,
}
pub(super) struct Source {
    pub info: SharedFile,
    pub file: Arc<File>,
}
pub(super) struct Incoming {
    pub file: Option<NamedTempFile>,
    pub target: PathBuf,
    pub offset: u64,
    pub hash: Sha256,
}
pub(super) struct Entry {
    pub info: Transfer,
    pub cancel: CancellationToken,
    pub file_id: Option<String>,
    pub bundle: Vec<String>,
}
#[derive(Clone, Serialize)]
pub struct Log {
    pub at: u64,
    pub event: String,
    pub detail: String,
}
#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Receipt {
    pub peer_name: String,
    pub directory: Option<PathBuf>,
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Snapshot {
    pub running: bool,
    pub starting: bool,
    pub origin: Option<String>,
    pub listen_address: Option<SocketAddr>,
    pub requests_received: u64,
    pub remote_requests_received: u64,
    pub last_remote_address: Option<String>,
    pub url: Option<String>,
    pub qr_svg: Option<String>,
    pub pairing_expires_at: u64,
    pub secure: bool,
    pub managed_tls: bool,
    pub settings: Settings,
    pub devices: Vec<Device>,
    pub files: Vec<SharedFile>,
    pub transfers: Vec<Transfer>,
    pub history: Vec<Transfer>,
    pub receipts: BTreeMap<String, Receipt>,
    pub logs: Vec<Log>,
    pub capabilities: Capabilities,
}
pub(super) struct Core {
    pub settings: Settings,
    pub running: bool,
    pub origin: String,
    pub listen_address: Option<SocketAddr>,
    pub requests_received: u64,
    pub remote_requests_received: u64,
    pub last_remote_address: Option<String>,
    pub subnet: (Ipv4Addr, Ipv4Addr),
    pub pair_token: String,
    pub pairing_expires_at: u64,
    tls_not_after: Option<u64>,
    tls_dns_ready: bool,
    pub last_activity: u64,
    pub devices: BTreeMap<String, Device>,
    pub sources: BTreeMap<String, Source>,
    pub transfers: BTreeMap<String, Entry>,
    pub uploads: BTreeMap<String, Arc<Mutex<Incoming>>>,
    pub history: Vec<Transfer>,
    pub receipts: BTreeMap<String, Receipt>,
    pub logs: Vec<Log>,
    pub attempts: BTreeMap<String, (u64, u32)>,
    pub updating: bool,
}
impl Core {
    fn tls_invitation_valid(&self, deadline: u64) -> bool {
        self.tls_dns_ready && self.tls_not_after.is_none_or(|expires| expires > deadline)
    }
}
pub(super) struct Inner {
    pub core: Mutex<Core>,
    pub stop: Mutex<CancellationToken>,
    pub handle: Mutex<Option<axum_server::Handle>>,
    pub streams: Mutex<Arc<Semaphore>>,
    pub requests: Arc<Semaphore>,
    pub data_dir: PathBuf,
}
#[derive(Clone)]
pub struct DirectTransport(pub(super) Arc<Inner>);

pub use network::Interface;
pub fn interfaces() -> Result<Vec<Interface>, String> {
    network::interfaces()
}

fn local_address_available((ip, mask): (Ipv4Addr, Ipv4Addr)) -> bool {
    if_addrs::get_if_addrs().is_ok_and(|interfaces| {
        interfaces
            .iter()
            .any(|i| matches!(&i.addr, if_addrs::IfAddr::V4(v) if v.ip == ip && v.netmask == mask))
    })
}

impl DirectTransport {
    pub fn new(data_dir: PathBuf, destination: PathBuf) -> Self {
        let settings = std::fs::read(data_dir.join("direct-settings.json"))
            .ok()
            .and_then(|b| serde_json::from_slice::<Settings>(&b).ok())
            .unwrap_or(Settings {
                destination,
                quota_bytes: 0,
                tls_cert: None,
                tls_key: None,
                hostname: String::new(),
                concurrency: default_concurrency(),
            });
        let history = std::fs::read(data_dir.join("direct-history.json"))
            .ok()
            .and_then(|b| serde_json::from_slice::<Vec<Transfer>>(&b).ok())
            .unwrap_or_default();
        let receipts = std::fs::read(data_dir.join("direct-receipts.json"))
            .ok()
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or_default();
        let concurrency = settings.concurrency.clamp(1, 4);
        Self(Arc::new(Inner {
            core: Mutex::new(Core {
                settings,
                running: false,
                origin: String::new(),
                listen_address: None,
                requests_received: 0,
                remote_requests_received: 0,
                last_remote_address: None,
                subnet: (Ipv4Addr::LOCALHOST, Ipv4Addr::new(255, 0, 0, 0)),
                pair_token: String::new(),
                pairing_expires_at: 0,
                tls_not_after: None,
                tls_dns_ready: true,
                last_activity: now(),
                devices: BTreeMap::new(),
                sources: BTreeMap::new(),
                transfers: BTreeMap::new(),
                uploads: BTreeMap::new(),
                history,
                receipts,
                logs: vec![],
                attempts: BTreeMap::new(),
                updating: false,
            }),
            stop: Mutex::new(CancellationToken::new()),
            handle: Mutex::new(None),
            streams: Mutex::new(Arc::new(Semaphore::new(concurrency))),
            requests: Arc::new(Semaphore::new(32)),
            data_dir,
        }))
    }
    pub(super) fn lock(&self) -> std::sync::MutexGuard<'_, Core> {
        self.0.core.lock().unwrap_or_else(|e| e.into_inner())
    }
    pub fn begin_update(&self) -> Result<(), String> {
        let mut c = self.lock();
        if c.updating || c.transfers.values().any(|e| !terminal(&e.info.phase)) {
            return Err(
                "Espera a que terminen las transferencias o cancélalas antes de instalar".into(),
            );
        }
        c.updating = true;
        Ok(())
    }
    pub fn end_update(&self) {
        self.lock().updating = false;
    }
    pub(super) fn log(core: &mut Core, event: &str, detail: &str) {
        core.logs.push(Log {
            at: now(),
            event: event.into(),
            detail: detail.into(),
        });
        if core.logs.len() > 128 {
            core.logs.remove(0);
        }
    }
    pub(super) fn save(&self, core: &Core) -> Result<(), String> {
        std::fs::create_dir_all(&self.0.data_dir).map_err(|e| e.to_string())?;
        for (name, bytes) in [
            (
                "direct-settings.json",
                serde_json::to_vec_pretty(&core.settings),
            ),
            (
                "direct-history.json",
                serde_json::to_vec_pretty(&core.history),
            ),
            (
                "direct-receipts.json",
                serde_json::to_vec_pretty(&core.receipts),
            ),
        ] {
            let mut temp = NamedTempFile::new_in(&self.0.data_dir).map_err(|e| e.to_string())?;
            use std::io::Write;
            temp.write_all(&bytes.map_err(|e| e.to_string())?)
                .map_err(|e| e.to_string())?;
            temp.persist(self.0.data_dir.join(name))
                .map_err(|e| e.to_string())?;
        }
        Ok(())
    }
    pub(super) fn archive(&self, core: &mut Core, id: &str) {
        if let Some(t) = core.transfers.get_mut(id) {
            if terminal(&t.info.phase) {
                t.info.bytes_per_second = 0;
                t.info.eta_seconds = None;
            }
            let name = core
                .devices
                .get(&t.info.peer_id)
                .map(|d| d.name.clone())
                .unwrap_or_else(|| "Dispositivo anterior".into());
            core.receipts.entry(id.into()).or_insert(Receipt {
                peer_name: name,
                directory: None,
            });
        }
        if let Some(t) = core.transfers.get(id) {
            core.history.retain(|h| h.id != id);
            core.history.push(t.info.clone());
            if core.history.len() > 200 {
                core.history.remove(0);
            }
            let keep: std::collections::BTreeSet<_> = core
                .history
                .iter()
                .map(|t| t.id.clone())
                .chain(
                    core.transfers
                        .iter()
                        .filter(|(_, e)| !terminal(&e.info.phase))
                        .map(|(id, _)| id.clone()),
                )
                .collect();
            core.receipts.retain(|id, _| keep.contains(id));
            if self.save(core).is_err() {
                Self::log(
                    core,
                    "history_error",
                    "No se pudo guardar el historial local",
                );
            }
        }
    }
    pub fn snapshot(&self) -> Result<Snapshot, String> {
        let c = self.lock();
        let listening = c.running && self.0.handle.lock().unwrap().is_some();
        let url = (listening
            && c.pairing_expires_at > now()
            && !c.pair_token.is_empty()
            && c.tls_invitation_valid(c.pairing_expires_at))
        .then(|| format!("{}/#{}", c.origin, c.pair_token));
        let qr_svg = url
            .as_ref()
            .and_then(|url| qrcode::QrCode::new(url.as_bytes()).ok())
            .map(|qr| {
                qr.render::<qrcode::render::svg::Color>()
                    .min_dimensions(240, 240)
                    .build()
            });
        Ok(Snapshot {
            running: listening,
            starting: c.running && !listening,
            origin: listening.then(|| c.origin.clone()),
            listen_address: listening.then_some(c.listen_address).flatten(),
            requests_received: c.requests_received,
            remote_requests_received: c.remote_requests_received,
            last_remote_address: c.last_remote_address.clone(),
            secure: listening && c.origin.starts_with("https:"),
            managed_tls: managed_tls::enrolled(&self.0.data_dir),
            url,
            qr_svg,
            pairing_expires_at: c.pairing_expires_at,
            settings: c.settings.clone(),
            devices: c.devices.values().cloned().collect(),
            files: c.sources.values().map(|s| s.info.clone()).collect(),
            transfers: c.transfers.values().map(|e| e.info.clone()).collect(),
            history: c.history.clone(),
            receipts: c.receipts.clone(),
            logs: c.logs.clone(),
            capabilities: self.capabilities(),
        })
    }
    pub fn rotate(&self) -> Result<(), String> {
        let token = files::random_id()?;
        let mut c = self.lock();
        if !c.tls_invitation_valid(now() + PAIR_TTL) {
            return Err(
                "HTTPS aún no cumple los requisitos de DNS o vigencia para un QR nuevo".into(),
            );
        }
        c.pair_token = token;
        c.pairing_expires_at = now() + PAIR_TTL;
        Self::log(&mut c, "qr_rotated", "Invitación temporal renovada");
        Ok(())
    }
    /// A request from this PC only. This never establishes reachability from iOS.
    pub async fn probe(&self) -> Result<String, String> {
        let origin = {
            let c = self.lock();
            if !c.running {
                return Err("Direct está detenido".into());
            }
            c.origin.clone()
        };
        let client = reqwest::Client::builder()
            .no_proxy()
            .redirect(reqwest::redirect::Policy::none())
            .timeout(Duration::from_secs(5))
            .build()
            .map_err(|e| e.to_string())?;
        for (path, content_type) in [("/", "text/html"), ("/client.js", "text/javascript")] {
            let response = client.get(format!("{origin}{path}")).send().await
                .map_err(|e| format!("Prueba desde Windows {path}: {e}. Revisa DNS/TLS; no se omite la validación de certificados."))?;
            if response.status() != reqwest::StatusCode::OK
                || !response
                    .headers()
                    .get("content-type")
                    .and_then(|h| h.to_str().ok())
                    .is_some_and(|h| h.starts_with(content_type))
            {
                return Err(format!(
                    "Recurso {path}: HTTP {} o tipo incorrecto",
                    response.status()
                ));
            }
            if response
                .bytes()
                .await
                .map_err(|e| e.to_string())?
                .is_empty()
            {
                return Err(format!("Recurso vacío: {path}"));
            }
        }
        Ok(format!("Windows recibe HTML y JavaScript desde {origin}. Acceso desde Safari pendiente de prueba física."))
    }
    pub fn configure(&self, settings: Settings) -> Result<(), String> {
        let mut c = self.lock();
        if c.running {
            return Err("Detén Direct antes de cambiar la configuración".into());
        }
        if !(1..=4).contains(&settings.concurrency) {
            return Err("Concurrencia entre 1 y 4 requerida".into());
        }
        if !settings.destination.is_absolute() {
            return Err("Destino absoluto requerido".into());
        }
        std::fs::create_dir_all(&settings.destination).map_err(|e| e.to_string())?;
        files::validate_directory(&settings.destination).map_err(|e| e.to_string())?;
        // Local desktop chooses the directory, never a browser request.
        let meta = std::fs::symlink_metadata(&settings.destination).map_err(|e| e.to_string())?;
        if !meta.is_dir() || meta.file_type().is_symlink() {
            return Err("Destino no es un directorio regular".into());
        }
        if settings.hostname.len() > 253
            || !settings
                .hostname
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '.')
        {
            return Err("Hostname TLS no válido".into());
        }
        if settings.tls_cert.is_some() != settings.tls_key.is_some() {
            return Err("HTTPS requiere certificado y clave PEM".into());
        }
        let previous = c.settings.clone();
        c.settings = settings;
        if let Err(e) = self.save(&c) {
            c.settings = previous;
            return Err(e);
        }
        *self.0.streams.lock().unwrap() = Arc::new(Semaphore::new(c.settings.concurrency));
        Ok(())
    }
    /// Changes only future accepted uploads; each accepted temporary owns its target.
    pub fn set_destination(&self, destination: PathBuf) -> Result<(), String> {
        if !destination.is_absolute() {
            return Err("Destino absoluto requerido".into());
        }
        std::fs::create_dir_all(&destination).map_err(|e| e.to_string())?;
        files::validate_directory(&destination).map_err(|e| e.to_string())?;
        let meta = std::fs::symlink_metadata(&destination).map_err(|e| e.to_string())?;
        if !meta.is_dir() || meta.file_type().is_symlink() {
            return Err("Destino no es un directorio regular".into());
        }
        let destination = destination.canonicalize().map_err(|e| e.to_string())?;
        let mut c = self.lock();
        let mut settings = c.settings.clone();
        settings.destination = destination;
        // Commit only this settings file before changing memory. A history/receipt
        // write must not leave the persisted destination different from the UI.
        std::fs::create_dir_all(&self.0.data_dir).map_err(|e| e.to_string())?;
        let mut temp = NamedTempFile::new_in(&self.0.data_dir).map_err(|e| e.to_string())?;
        use std::io::Write;
        temp.write_all(&serde_json::to_vec_pretty(&settings).map_err(|e| e.to_string())?)
            .map_err(|e| e.to_string())?;
        temp.persist(self.0.data_dir.join("direct-settings.json"))
            .map_err(|e| e.to_string())?;
        c.settings = settings;
        Self::log(
            &mut c,
            "destination_changed",
            "Carpeta guardada para las siguientes recepciones; destinos activos conservados",
        );
        Ok(())
    }
    pub fn folder(&self, transfer_id: Option<&str>) -> Result<PathBuf, String> {
        let c = self.lock();
        match transfer_id {
            None => Ok(c.settings.destination.clone()),
            Some(id) => {
                let t = c
                    .history
                    .iter()
                    .find(|t| t.id == id && t.direction == "incoming" && t.phase == "completed")
                    .ok_or("Recepción completada no encontrada")?;
                c.receipts
                    .get(&t.id)
                    .and_then(|r| r.directory.clone())
                    .ok_or_else(|| "Carpeta histórica no disponible".into())
            }
        }
    }
    pub async fn start(
        &self,
        address: String,
        port: u16,
        allow_plaintext: bool,
    ) -> Result<Snapshot, String> {
        self.start_inner(address, port, allow_plaintext, None).await
    }

    #[cfg(feature = "integration-harness")]
    pub async fn start_fixture_tls(
        &self,
        cert: &[u8],
        key: &[u8],
        root: &[u8],
    ) -> Result<Snapshot, String> {
        use rustls::pki_types::{pem::PemObject, CertificateDer, UnixTime};
        let mut roots = rustls::RootCertStore::empty();
        roots
            .add(CertificateDer::from_pem_slice(root).map_err(|e| e.to_string())?)
            .map_err(|e| e.to_string())?;
        let identity = tls::configure(cert, key, "127.0.0.1", roots, UnixTime::now())?;
        self.start_inner("127.0.0.1".into(), 0, false, Some(identity))
            .await
    }

    async fn start_inner(
        &self,
        address: String,
        port: u16,
        allow_plaintext: bool,
        fixture: Option<tls::Identity>,
    ) -> Result<Snapshot, String> {
        let ip: Ipv4Addr = address
            .parse()
            .map_err(|_| "Selecciona una interfaz IPv4 local")?;
        let subnet = if_addrs::get_if_addrs()
            .map_err(|e| e.to_string())?
            .into_iter()
            .find_map(|i| match i.addr {
                if_addrs::IfAddr::V4(v)
                    if v.ip == ip
                        && (ip.is_private() || ip.is_loopback() || ip.is_link_local()) =>
                {
                    Some((v.ip, v.netmask))
                }
                _ => None,
            })
            .ok_or("No se permite escuchar en una dirección pública o no local")?;
        let stop = CancellationToken::new();
        let settings = {
            let mut c = self.lock();
            if c.running {
                return Err("Direct ya está iniciado".into());
            }
            if c.updating {
                return Err("Instalación en curso".into());
            }
            if self.0.handle.lock().unwrap().is_some() {
                return Err("El servidor anterior todavía se está cerrando".into());
            }
            if c.settings.tls_cert.is_none()
                && fixture.is_none()
                && !managed_tls::enrolled(&self.0.data_dir)
                && !allow_plaintext
            {
                return Err(
                    "Confirma HTTP sin cifrado en una red de confianza o configura HTTPS".into(),
                );
            }
            c.running = true;
            *self.0.stop.lock().unwrap() = stop.clone();
            c.settings.clone()
        };
        let result = self
            .start_server(subnet, port, settings, stop.clone(), fixture)
            .await;
        if let Err(e) = result {
            // A cancelled start may finish after a newer start has begun.
            let mut c = self.lock();
            if !stop.is_cancelled() {
                c.running = false;
                stop.cancel();
            }
            return Err(e);
        }
        self.snapshot()
    }
    async fn start_server(
        &self,
        subnet: (Ipv4Addr, Ipv4Addr),
        port: u16,
        settings: Settings,
        stop: CancellationToken,
        fixture: Option<tls::Identity>,
    ) -> Result<(), String> {
        let ip = subnet.0;
        std::fs::create_dir_all(&settings.destination).map_err(|e| e.to_string())?;
        files::validate_directory(&settings.destination).map_err(|e| e.to_string())?;
        let managed = managed_tls::enrolled(&self.0.data_dir)
            .then(|| managed_tls::Managed::open(&self.0.data_dir))
            .transpose()?;
        let host = if let Some(managed) = &managed {
            managed.hostname().to_owned()
        } else if settings.tls_cert.is_some() && !settings.hostname.is_empty() {
            settings.hostname.to_ascii_lowercase()
        } else {
            ip.to_string()
        };
        let prepare = async {
            let identity = if let Some(managed) = &managed {
                Some(managed.initial(ip).await?)
            } else if let Some(fixture) = fixture {
                Some(fixture)
            } else if let (Some(cert), Some(key)) = (&settings.tls_cert, &settings.tls_key) {
                Some(tls::load(cert, key, &host).await?)
            } else {
                None
            };
            if let Some(identity) = &identity {
                if identity.not_after <= now() + PAIR_TTL {
                    return Err("El certificado TLS caduca antes que la invitación".into());
                }
                tls::resolves_to(&host, ip).await?;
            }
            Ok::<_, String>(identity)
        };
        let identity = tokio::select! {
            _ = stop.cancelled() => return Err("Inicio de Direct cancelado".into()),
            result = prepare => result?,
        };
        let pair_token = files::random_id()?;
        let handle = axum_server::Handle::new();
        let listener = {
            let mut c = self.lock();
            if stop.is_cancelled() {
                return Err("Inicio de Direct cancelado".into());
            }
            let listener = std::net::TcpListener::bind(SocketAddr::from((ip, port)))
                .map_err(|e| format!("No se puede abrir el puerto local: {e}"))?;
            listener.set_nonblocking(true).map_err(|e| e.to_string())?;
            let bound = listener.local_addr().map_err(|e| e.to_string())?;
            c.origin = format!(
                "{}://{}:{}",
                if identity.is_some() { "https" } else { "http" },
                host,
                bound.port()
            );
            c.subnet = subnet;
            c.listen_address = Some(bound);
            c.requests_received = 0;
            c.remote_requests_received = 0;
            c.last_remote_address = None;
            c.pair_token = pair_token;
            c.pairing_expires_at = now() + PAIR_TTL;
            c.tls_not_after = identity.as_ref().map(|cert| cert.not_after);
            c.tls_dns_ready = true;
            *self.0.handle.lock().unwrap() = Some(handle.clone());
            c.last_activity = now();
            Self::log(
                &mut c,
                "server_started",
                "Servidor limitado a la interfaz local elegida",
            );
            listener
        };
        let service =
            http::router(self.clone()).into_make_service_with_connect_info::<SocketAddr>();
        let this = self.clone();
        let server_stop = stop.clone();
        let tls_config = identity.map(|cert| cert.config);
        if let Some(config) = &tls_config {
            let state = self.clone();
            let config = config.clone();
            let monitor_stop = stop.clone();
            let dns_host = host.clone();
            tokio::spawn(async move {
                loop {
                    tokio::select! {
                        _ = monitor_stop.cancelled() => break,
                        _ = tokio::time::sleep(Duration::from_secs(20)) => {}
                    }
                    let ready = local_address_available(subnet)
                        && tls::resolves_to(&dns_host, ip).await.is_ok();
                    let mut core = state.lock();
                    if monitor_stop.is_cancelled() {
                        break;
                    }
                    if core.tls_dns_ready != ready {
                        core.tls_dns_ready = ready;
                        core.pair_token.clear();
                        core.pairing_expires_at = 0;
                    }
                }
            });
            if let Some(managed) = managed {
                let state = self.clone();
                let renewal_stop = stop.clone();
                tokio::spawn(async move {
                    let mut delay = Duration::from_secs(15);
                    loop {
                        tokio::select! {
                            _ = renewal_stop.cancelled() => break,
                            _ = tokio::time::sleep(delay) => {}
                        }
                        delay = Duration::from_secs(300);
                        if !local_address_available(subnet) {
                            continue;
                        }
                        let update_address = !state.lock().tls_dns_ready;
                        let refresh = tokio::select! {
                            _ = renewal_stop.cancelled() => break,
                            result = managed.refresh(ip, update_address) => result,
                        };
                        let mut core = state.lock();
                        if renewal_stop.is_cancelled() {
                            break;
                        }
                        match refresh {
                            Ok(Some(cert))
                                if core.tls_not_after.is_none_or(|old| cert.not_after > old) =>
                            {
                                config.reload_from_config(cert.config.get_inner());
                                core.tls_not_after = Some(cert.not_after);
                            }
                            Err(error) => Self::log(&mut core, "tls_renewal", &error),
                            _ => (),
                        }
                    }
                });
            }
        }
        tokio::spawn(async move {
            let result = match tls_config {
                Some(tls) => {
                    axum_server::from_tcp_rustls(listener, tls)
                        .handle(handle.clone())
                        .serve(service)
                        .await
                }
                None => {
                    axum_server::from_tcp(listener)
                        .handle(handle.clone())
                        .serve(service)
                        .await
                }
            };
            server_stop.cancel();
            let mut c = this.lock();
            c.running = false;
            if result.is_err() {
                Self::log(
                    &mut c,
                    "server_error",
                    "El listener local ha terminado con error",
                );
            }
            // Unexpected listener failure must revoke sessions and stop active streams too.
            drop(c);
            this.stop();
            *this.0.handle.lock().unwrap() = None;
        });
        let this = self.clone();
        tokio::spawn(async move {
            loop {
                tokio::select! { _ = stop.cancelled() => break, _ = tokio::time::sleep(Duration::from_secs(5)) => {} }
                this.expire();
                if now().saturating_sub(this.lock().last_activity) > 900 {
                    this.stop();
                    break;
                }
            }
        });
        Ok(())
    }
    pub fn stop(&self) {
        let mut c = self.lock();
        c.running = false;
        c.pair_token.clear();
        c.pairing_expires_at = 0;
        c.tls_not_after = None;
        c.tls_dns_ready = true;
        let ids: Vec<_> = c
            .transfers
            .iter()
            .filter(|(_, t)| !terminal(&t.info.phase))
            .map(|(id, _)| id.clone())
            .collect();
        for id in ids {
            self.cancel_locked(&mut c, &id, "cancelled");
        }
        c.uploads.clear();
        c.devices.clear();
        c.sources.clear();
        self.0.stop.lock().unwrap().cancel();
        if let Some(handle) = self.0.handle.lock().unwrap().as_ref() {
            handle.graceful_shutdown(Some(Duration::from_secs(2)));
        }
        Self::log(
            &mut c,
            "server_stopped",
            "Sesiones revocadas y temporales liberados",
        );
    }
    pub fn revoke(&self, peer: &str) -> Result<(), String> {
        let mut c = self.lock();
        let device = c.devices.remove(peer).ok_or("Dispositivo no encontrado")?;
        let ids: Vec<_> = c
            .transfers
            .iter()
            .filter(|(_, e)| e.info.peer_id == peer && !terminal(&e.info.phase))
            .map(|(id, _)| id.clone())
            .collect();
        for id in ids {
            c.receipts.entry(id.clone()).or_default().peer_name = device.name.clone();
            self.cancel_locked(&mut c, &id, "cancelled");
        }
        Self::log(
            &mut c,
            "device_revoked",
            "Autorización y transferencias del dispositivo revocadas",
        );
        Ok(())
    }
    pub(super) fn cancel_locked(&self, c: &mut Core, id: &str, phase: &str) {
        if let Some(t) = c.transfers.get_mut(id) {
            if terminal(&t.info.phase) {
                return;
            }
            t.cancel.cancel();
            t.info.phase = phase.into();
            t.info.updated_at = now();
        }
        c.uploads.remove(id);
        self.archive(c, id);
    }
    pub(super) fn fail_locked(&self, c: &mut Core, id: &str, error: &str) {
        if let Some(t) = c.transfers.get_mut(id) {
            if terminal(&t.info.phase) {
                return;
            }
            t.info.error = Some(error.into());
        }
        self.cancel_locked(c, id, "failed");
    }
    pub fn expire(&self) {
        let peers: Vec<_> = self
            .lock()
            .devices
            .values()
            .filter(|d| d.expires_at <= now())
            .map(|d| d.id.clone())
            .collect();
        for peer in peers {
            let _ = self.revoke(&peer);
        }
        let mut c = self.lock();
        let ids: Vec<_> = c
            .transfers
            .iter()
            .filter(|(_, e)| {
                !terminal(&e.info.phase) && now().saturating_sub(e.info.updated_at) > 900
            })
            .map(|(id, _)| id.clone())
            .collect();
        for id in ids {
            self.cancel_locked(&mut c, &id, "expired");
        }
        c.attempts
            .retain(|_, (at, _)| now().saturating_sub(*at) < 60);
        // Bounded metadata; completed records remain in the persisted history.
        if c.transfers.len() > 128 {
            c.transfers.retain(|_, e| !terminal(&e.info.phase));
        }
    }
    pub fn share(&self, paths: Vec<String>) -> Result<(), String> {
        if paths.len() > 4096 {
            return Err("Máximo 4096 archivos por selección".into());
        }
        let mut sources = BTreeMap::new();
        for p in paths {
            let path = PathBuf::from(p);
            if !path.is_absolute() {
                return Err("Ruta absoluta requerida".into());
            }
            let name = path
                .file_name()
                .and_then(|s| s.to_str())
                .ok_or("Nombre inválido")?
                .to_string();
            files::valid_name(&name)?;
            let file = files::open_shared(&path).map_err(|e| e.to_string())?;
            let info = SharedFile {
                id: files::random_id()?,
                name: name.clone(),
                size: file.metadata().map_err(|e| e.to_string())?.len(),
                sha256: files::hash_file(&file).map_err(|e| e.to_string())?,
                media_type: files::media_type(&name).into(),
            };
            sources.insert(
                info.id.clone(),
                Source {
                    info,
                    file: Arc::new(file),
                },
            );
        }
        let mut c = self.lock();
        c.sources = sources;
        Self::log(
            &mut c,
            "selection_changed",
            "Selección explícita disponible para dispositivos aprobados",
        );
        Ok(())
    }
}
pub(super) fn terminal(phase: &str) -> bool {
    matches!(
        phase,
        "completed" | "rejected" | "cancelled" | "expired" | "failed"
    )
}
impl TransferTransport for DirectTransport {
    fn capabilities(&self) -> Capabilities {
        Capabilities {
            transport: "direct".into(),
            available: true,
            pairing: true,
            send: true,
            receive: true,
            resume: true,
            reason: None,
        }
    }
    fn discover(&self) -> Result<serde_json::Value, String> {
        Ok(
            serde_json::to_value(self.lock().devices.values().cloned().collect::<Vec<_>>())
                .unwrap(),
        )
    }
    fn pair(&self, peer: &str, accept: bool) -> Result<(), String> {
        if !accept {
            return self.revoke(peer);
        }
        let mut c = self.lock();
        let d = c.devices.get_mut(peer).ok_or("Solicitud inexistente")?;
        if d.expires_at <= now() {
            return Err("Solicitud caducada".into());
        }
        d.phase = "approved".into();
        d.expires_at = now() + SESSION_TTL;
        Self::log(
            &mut c,
            "device_approved",
            "Emparejamiento confirmado en Windows",
        );
        Ok(())
    }
    fn establish_session(&self, peer: &str) -> Result<(), String> {
        if self
            .lock()
            .devices
            .get(peer)
            .is_some_and(|d| d.phase == "approved" && d.expires_at > now())
        {
            Ok(())
        } else {
            Err("Dispositivo sin autorización vigente".into())
        }
    }
    fn send(&self, paths: Vec<String>) -> Result<(), String> {
        self.share(paths)
    }
    fn receive(&self, id: &str, accept: bool) -> Result<(), String> {
        let mut c = self.lock();
        let e = c.transfers.get(id).ok_or("Transferencia inexistente")?;
        if e.info.direction != "incoming" || e.info.phase != "pending" {
            return Err("La solicitud ya no está pendiente".into());
        }
        if !accept {
            self.cancel_locked(&mut c, id, "rejected");
            return Ok(());
        }
        let target = c.settings.destination.join(&e.info.name);
        let reserve = || -> Result<NamedTempFile, String> {
            files::validate_directory(&c.settings.destination).map_err(|e| e.to_string())?;
            if target.exists() {
                return Err("Ya existe un archivo con ese nombre; no se sobrescribirá".into());
            }
            let free = fs2::available_space(&c.settings.destination).map_err(|e| e.to_string())?;
            let reserved: u64 = c
                .transfers
                .values()
                .filter(|e| {
                    e.info.direction == "incoming"
                        && matches!(e.info.phase.as_str(), "ready" | "receiving" | "interrupted")
                })
                .map(|e| e.info.size.saturating_sub(e.info.done))
                .sum();
            if e.info.size
                > free
                    .saturating_sub(reserved)
                    .saturating_sub(128 * 1024 * 1024)
            {
                return Err("Espacio libre insuficiente para reservar esta recepción".into());
            }
            NamedTempFile::new_in(&c.settings.destination).map_err(|e| e.to_string())
        };
        let file = match reserve() {
            Ok(file) => file,
            Err(error) => {
                self.fail_locked(&mut c, id, &error);
                return Err(error);
            }
        };
        let receipt = Receipt {
            peer_name: c
                .devices
                .get(&e.info.peer_id)
                .map(|d| d.name.clone())
                .unwrap_or_else(|| "Dispositivo".into()),
            directory: Some(c.settings.destination.clone()),
        };
        c.receipts.insert(id.into(), receipt);
        c.uploads.insert(
            id.into(),
            Arc::new(Mutex::new(Incoming {
                file: Some(file),
                target,
                offset: 0,
                hash: Sha256::default(),
            })),
        );
        let t = c.transfers.get_mut(id).unwrap();
        t.info.phase = "ready".into();
        t.info.updated_at = now();
        Self::log(
            &mut c,
            "receive_approved",
            "Destino local reservado; esperando bloques verificados",
        );
        Ok(())
    }
    fn cancel(&self, id: &str) -> Result<(), String> {
        let mut c = self.lock();
        if !c.transfers.contains_key(id) {
            return Err("Transferencia inexistente".into());
        }
        self.cancel_locked(&mut c, id, "cancelled");
        Ok(())
    }
    fn connection_state(&self) -> Result<serde_json::Value, String> {
        serde_json::to_value(self.snapshot()?).map_err(|e| e.to_string())
    }
}
