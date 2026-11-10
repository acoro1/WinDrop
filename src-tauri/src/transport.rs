//! Shared control plane. HTTP pairing and Apple's negotiation stay in their transports.
use serde::{Deserialize, Serialize};

/// Common progress/history record. Protocol-specific offers, authentication and
/// completion evidence stay in each engine; no Apple completion is fabricated.
#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Transfer {
    pub id: String,
    pub peer_id: String,
    pub name: String,
    pub direction: String,
    pub size: u64,
    pub done: u64,
    pub phase: String,
    pub sha256: Option<String>,
    pub started_at: u64,
    pub updated_at: u64,
    pub bytes_per_second: u64,
    pub eta_seconds: Option<u64>,
    pub error: Option<String>,
}
impl Transfer {
    pub(crate) fn progress(&mut self, done: u64) {
        use std::time::{SystemTime, UNIX_EPOCH};
        self.done = done;
        self.updated_at = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs();
        self.bytes_per_second = done / (self.updated_at.saturating_sub(self.started_at).max(1));
        self.eta_seconds = (self.bytes_per_second > 0)
            .then(|| self.size.saturating_sub(done) / self.bytes_per_second);
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Capabilities {
    pub transport: String,
    pub available: bool,
    pub pairing: bool,
    pub send: bool,
    pub receive: bool,
    pub resume: bool,
    pub reason: Option<String>,
}

/// Desktop control operations; remote credentials are deliberately not shared
/// between HTTP sessions and Apple's protocol. An offer is transport-specific.
pub trait TransferTransport {
    fn capabilities(&self) -> Capabilities;
    fn discover(&self) -> Result<serde_json::Value, String>;
    fn pair(&self, peer: &str, accept: bool) -> Result<(), String>;
    fn establish_session(&self, peer: &str) -> Result<(), String>;
    fn send(&self, paths: Vec<String>) -> Result<(), String>;
    fn receive(&self, transfer: &str, accept: bool) -> Result<(), String>;
    fn cancel(&self, transfer: &str) -> Result<(), String>;
    fn connection_state(&self) -> Result<serde_json::Value, String>;
}

pub struct NativeAwdlTransport;
const BLOCKED: &str = "Falta backend físico AWDL RX/TX, canal controlado y puerto IPv6 operativo";
impl TransferTransport for NativeAwdlTransport {
    fn capabilities(&self) -> Capabilities {
        Capabilities {
            transport: "native".into(),
            available: false,
            pairing: false,
            send: false,
            receive: false,
            resume: false,
            reason: Some(BLOCKED.into()),
        }
    }
    fn discover(&self) -> Result<serde_json::Value, String> {
        Ok(serde_json::json!([]))
    }
    fn pair(&self, _: &str, _: bool) -> Result<(), String> {
        Err(BLOCKED.into())
    }
    fn establish_session(&self, _: &str) -> Result<(), String> {
        Err(BLOCKED.into())
    }
    fn send(&self, _: Vec<String>) -> Result<(), String> {
        Err(BLOCKED.into())
    }
    fn receive(&self, _: &str, _: bool) -> Result<(), String> {
        Err(BLOCKED.into())
    }
    fn cancel(&self, _: &str) -> Result<(), String> {
        Err(BLOCKED.into())
    }
    fn connection_state(&self) -> Result<serde_json::Value, String> {
        Ok(serde_json::json!({"available": false, "reason": BLOCKED}))
    }
}
