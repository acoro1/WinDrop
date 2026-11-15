//! Real AirDrop TLS/HTTP transport and archive handling, independent of radio.
//! Only Everyone mode: TLS encryption does not authenticate an Apple identity.
//! This module is not reachable from the UI until a verified AWDL IP path exists.
#[cfg(feature = "native-experimental")]
use owly_airdrop::{
    driver::{receiver, sender, tls},
    proto::{
        messages::Offer,
        receiver::Config as ReceiverConfig,
        sender::{Config, Outcome},
    },
};
use serde::Serialize;
use std::collections::HashSet;
#[cfg(feature = "native-experimental")]
use std::{net::SocketAddrV6, path::PathBuf};
#[cfg(feature = "native-experimental")]
use tokio::sync::{mpsc, watch};

#[cfg(feature = "native-experimental")]
pub use receiver::{Receiver, ReceiverEvent, Request};
#[cfg(feature = "native-experimental")]
pub use sender::{Event as SendEvent, Payload};

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SelectedFile {
    pub path: String,
    pub name: String,
    pub size: u64,
    pub file_type: String,
}

pub fn inspect_files(paths: &[String]) -> Result<Vec<SelectedFile>, String> {
    use owly_airdrop::proto::archive::extract::RelPath;
    if paths.is_empty() || paths.len() > 4096 {
        return Err("Selecciona entre 1 y 4096 archivos".into());
    }
    let mut names = HashSet::new();
    let mut out = Vec::new();
    let mut total = 0u64;
    for path in paths {
        let p = std::path::Path::new(path);
        if !p.is_absolute() {
            return Err("Las rutas seleccionadas deben ser absolutas".into());
        }
        let metadata =
            std::fs::symlink_metadata(p).map_err(|e| format!("No se puede leer {path}: {e}"))?;
        if !metadata.is_file() || metadata.file_type().is_symlink() {
            return Err(format!("Selecciona un archivo regular: {path}"));
        }
        let name = p
            .file_name()
            .and_then(|s| s.to_str())
            .ok_or("Nombre de archivo no válido")?
            .to_owned();
        RelPath::file_name(&name).map_err(|e| e.to_string())?;
        if !names.insert(name.to_lowercase()) {
            return Err(format!(
                "Dos archivos tienen el mismo nombre de destino: {name}"
            ));
        }
        total = total
            .checked_add(metadata.len())
            .ok_or("Tamaño total fuera de rango")?;
        if total > 16 << 30 {
            return Err("La selección supera el límite de recepción de 16 GiB".into());
        }
        out.push(SelectedFile {
            path: path.clone(),
            file_type: owly_airdrop::proto::sender::uti(&name, false).into(),
            name,
            size: metadata.len(),
        });
    }
    Ok(out)
}

#[cfg(feature = "native-experimental")]
fn crypto() {
    // One process-wide provider. A provider already installed by the host is kept.
    let _ = rustls::crypto::ring::default_provider().install_default();
}

/// Scope is mandatory for a link-local endpoint. Loopback is allowed for local
/// transport tests, never advertised as an Apple device or a radio transfer.
#[cfg(feature = "native-experimental")]
fn validate_endpoint(addr: SocketAddrV6) -> Result<(), String> {
    if addr.ip().is_loopback() {
        return Ok(());
    }
    if !addr.ip().is_unicast_link_local() || addr.scope_id() == 0 {
        return Err("AirDrop requiere IPv6 link-local con ámbito de interfaz".into());
    }
    Ok(())
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SendOutcome {
    Delivered,
    Declined,
    Cancelled,
    Failed(String),
}

#[cfg(feature = "native-experimental")]
pub struct AirDropEngine {
    sender: sender::Sender,
}
#[cfg(feature = "native-experimental")]
impl AirDropEngine {
    pub fn new(computer_name: &str, service_id: &str) -> Result<Self, String> {
        crypto();
        let mut config = Config::new(computer_name, service_id);
        config.model_name = "Windows".into();
        Ok(Self {
            sender: sender::Sender::new(config).map_err(|e| e.to_string())?,
        })
    }

    pub async fn discover(
        &self,
        addr: SocketAddrV6,
    ) -> Result<Option<owly_airdrop::proto::sender::Receiver>, String> {
        validate_endpoint(addr)?;
        self.sender.discover(addr).await.map_err(|e| e.to_string())
    }

    pub async fn send(
        &self,
        addr: SocketAddrV6,
        paths: Vec<String>,
        flags: u32,
        events: mpsc::UnboundedSender<SendEvent>,
        mut cancel: watch::Receiver<bool>,
    ) -> Result<SendOutcome, String> {
        validate_endpoint(addr)?;
        if *cancel.borrow() {
            return Ok(SendOutcome::Cancelled);
        }
        let selected = tokio::task::spawn_blocking(move || inspect_files(&paths))
            .await
            .map_err(|e| e.to_string())??;
        let payload = Payload::Files(
            selected
                .into_iter()
                .map(|f| PathBuf::from(f.path))
                .collect(),
        );
        tokio::select! {
            biased;
            _ = async {
                loop {
                    if *cancel.borrow() || cancel.changed().await.is_err() { break; }
                }
            } => Ok(SendOutcome::Cancelled),
            result = self.sender.send(addr,&payload,flags,Some(events)) => {
                Ok(match result.map_err(|e|e.to_string())? {
                    Outcome::Delivered => SendOutcome::Delivered,
                    Outcome::Declined => SendOutcome::Declined,
                    Outcome::Failed(e) => SendOutcome::Failed(e),
                })
            }
        }
    }

    /// Returns the listener and its bounded event channel. The caller must run
    /// the listener and answer every Request explicitly; dropping one declines.
    /// No advertisement, firewall changes or listening happen at application startup.
    pub async fn bind_receiver(
        addr: SocketAddrV6,
        destination: PathBuf,
        name: &str,
    ) -> Result<(Receiver, mpsc::Receiver<ReceiverEvent>), String> {
        validate_endpoint(addr)?;
        crypto();
        let identity = tls::Identity::generate().map_err(|e| e.to_string())?;
        let mut config = ReceiverConfig::new(name);
        config.model_name = "Windows".into();
        let options = receiver::Options::new(config, destination);
        Receiver::bind(addr, &identity, options)
            .await
            .map_err(|e| e.to_string())
    }
}

#[cfg(feature = "native-experimental")]
pub fn offered_names(offer: &Offer) -> Vec<String> {
    match offer {
        Offer::Files(files) => files.iter().map(|f| f.name.clone()).collect(),
        Offer::Urls(urls) => urls.clone(),
    }
}

#[cfg(all(test, feature = "native-experimental"))]
mod tests {
    use super::*;
    use std::{net::Ipv6Addr, time::Duration};
    use tokio::time::timeout;

    // These are real TLS sockets and on-disk archives, not an AirDrop radio test.
    async fn roundtrip(accept: bool, collision: bool) {
        let source = tempfile::tempdir().unwrap();
        let dest = tempfile::tempdir().unwrap();
        let path = source.path().join("prueba.txt");
        let data = b"WinDrop TLS IPv6 integration\n";
        std::fs::write(&path, data).unwrap();
        if collision {
            std::fs::write(dest.path().join("prueba.txt"), b"existing file").unwrap();
        }
        let (receiver, mut incoming) = AirDropEngine::bind_receiver(
            SocketAddrV6::new(Ipv6Addr::LOCALHOST, 0, 0, 0),
            dest.path().into(),
            "Test receiver",
        )
        .await
        .unwrap();
        let addr = receiver.local_addr().unwrap();
        let task = tokio::spawn(receiver.run());
        let engine = AirDropEngine::new("Test sender", "012345abcdef").unwrap();
        let discovered = engine.discover(addr).await.unwrap().unwrap();
        assert_eq!(discovered.computer_name, "Test receiver");
        let (progress, mut events) = mpsc::unbounded_channel();
        let (_cancel, cancel) = watch::channel(false);
        let send = engine.send(
            addr,
            vec![path.to_string_lossy().into_owned()],
            0,
            progress,
            cancel,
        );
        let receive = async {
            let mut requested = false;
            while let Some(event) = incoming.recv().await {
                match event {
                    ReceiverEvent::Request(request) => {
                        requested = true;
                        assert_eq!(offered_names(&request.ask.offer), vec!["prueba.txt"]);
                        // Nothing may be committed before recipient confirmation.
                        if collision {
                            assert_eq!(
                                std::fs::read(dest.path().join("prueba.txt")).unwrap(),
                                b"existing file"
                            );
                        } else {
                            assert!(!dest.path().join("prueba.txt").exists());
                        }
                        if accept {
                            request.accept();
                        } else {
                            request.decline();
                            break;
                        }
                    }
                    ReceiverEvent::Received { paths, .. } => {
                        assert!(requested);
                        assert_eq!(std::fs::read(&paths[0]).unwrap(), data);
                        break;
                    }
                    ReceiverEvent::Failed { reason, .. } => panic!("{reason}"),
                    _ => (),
                }
            }
            assert!(requested);
        };
        let (sent, ()) = timeout(Duration::from_secs(15), async {
            tokio::join!(send, receive)
        })
        .await
        .expect("TLS transfer timed out");
        assert_eq!(
            sent.unwrap(),
            if accept {
                SendOutcome::Delivered
            } else {
                SendOutcome::Declined
            }
        );
        if accept {
            let name = if collision {
                "prueba (1).txt"
            } else {
                "prueba.txt"
            };
            assert_eq!(std::fs::read(dest.path().join(name)).unwrap(), data);
            if collision {
                assert_eq!(
                    std::fs::read(dest.path().join("prueba.txt")).unwrap(),
                    b"existing file"
                );
            }
            let mut accepted = false;
            let mut completed = false;
            while let Ok(event) = events.try_recv() {
                match event {
                    SendEvent::Accepted => accepted = true,
                    SendEvent::Progress(p) => {
                        assert!(accepted);
                        completed |= p.sent == p.total;
                    }
                }
            }
            assert!(accepted && completed);
        } else {
            assert_eq!(std::fs::read_dir(dest.path()).unwrap().count(), 0);
        }
        drop(incoming);
        task.abort();
        let _ = task.await;
    }
    #[tokio::test]
    async fn tls_ipv6_accepts_and_writes_file() {
        roundtrip(true, false).await;
    }
    #[tokio::test]
    async fn tls_ipv6_decline_writes_nothing() {
        roundtrip(false, false).await;
    }
    #[tokio::test]
    async fn tls_receive_preserves_existing_files() {
        roundtrip(true, true).await;
    }
    #[tokio::test]
    async fn cancel_while_waiting_for_recipient_stops_transport() {
        let source = tempfile::tempdir().unwrap();
        let dest = tempfile::tempdir().unwrap();
        let path = source.path().join("cancel.txt");
        std::fs::write(&path, b"cancel test").unwrap();
        let (receiver, mut incoming) = AirDropEngine::bind_receiver(
            SocketAddrV6::new(Ipv6Addr::LOCALHOST, 0, 0, 0),
            dest.path().into(),
            "Test",
        )
        .await
        .unwrap();
        let addr = receiver.local_addr().unwrap();
        let task = tokio::spawn(receiver.run());
        let engine = AirDropEngine::new("Test", "012345abcdef").unwrap();
        let (events, _) = mpsc::unbounded_channel();
        let (cancel_tx, cancel) = watch::channel(false);
        let send = engine.send(
            addr,
            vec![path.to_string_lossy().into_owned()],
            0,
            events,
            cancel,
        );
        let prompt = async {
            loop {
                if let Some(ReceiverEvent::Request(request)) = incoming.recv().await {
                    cancel_tx.send(true).unwrap();
                    return request;
                }
            }
        };
        let (outcome, request) = timeout(Duration::from_secs(10), async {
            tokio::join!(send, prompt)
        })
        .await
        .unwrap();
        assert_eq!(outcome.unwrap(), SendOutcome::Cancelled);
        drop(request);
        assert_eq!(std::fs::read_dir(dest.path()).unwrap().count(), 0);
        drop(incoming);
        task.abort();
        let _ = task.await;
    }
    #[test]
    fn rejects_unsafe_windows_paths_and_duplicates() {
        use owly_airdrop::proto::archive::extract::RelPath;
        for path in ["../x", "C:/x", "a/../../x", "a\\x", "/absolute"] {
            assert!(RelPath::parse(path).is_err());
        }
        #[cfg(windows)]
        for name in ["CON", "nul.txt", "x:stream", "trailing.", "COM1"] {
            assert!(RelPath::file_name(name).is_err());
        }
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("file.txt");
        std::fs::write(&p, "test").unwrap();
        let path = p.to_string_lossy().into_owned();
        assert!(inspect_files(&[path.clone(), path]).is_err());
        assert!(inspect_files(&["relative.txt".into()]).is_err());
    }
    #[tokio::test]
    async fn cancelled_send_never_connects() {
        let engine = AirDropEngine::new("Test", "012345abcdef").unwrap();
        let (events, _) = mpsc::unbounded_channel();
        let (_tx, cancel) = watch::channel(true);
        assert_eq!(
            engine
                .send(
                    SocketAddrV6::new(Ipv6Addr::LOCALHOST, 9, 0, 0),
                    vec![],
                    0,
                    events,
                    cancel
                )
                .await
                .unwrap(),
            SendOutcome::Cancelled
        );
    }
}
