//! A real, bounded passive discovery session. No Apple device or link is invented.
use crate::radio::CaptureReport;
use serde::Serialize;
use serde_json::{json, Value};
use std::{
    collections::VecDeque,
    sync::{
        atomic::{AtomicBool, AtomicU64, Ordering},
        Arc, Mutex,
    },
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

const MAX_LOGS: usize = 512;
static NEXT_ID: AtomicU64 = AtomicU64::new(1);

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Phase {
    Idle,
    Starting,
    Running,
    Stopping,
    Completed,
    Stopped,
    Failed,
}
impl Phase {
    pub fn active(&self) -> bool {
        matches!(self, Self::Starting | Self::Running | Self::Stopping)
    }
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum LinkState {
    NotTested,
    CaptureUnavailable,
    NoDevicesObserved,
    AwdlActivityNoLink,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LogEntry {
    pub sequence: u64,
    pub elapsed_ms: u64,
    pub level: String,
    pub kind: String,
    pub message: String,
    pub data: Value,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Snapshot {
    pub session_id: Option<String>,
    pub phase: Phase,
    pub link_state: LinkState,
    pub interface: Option<String>,
    pub started_at_ms: Option<u64>,
    pub requested_seconds: u16,
    pub apple_prepared_by_user: bool,
    pub capture: Option<CaptureReport>,
    pub tx_implementation: String,
    pub tx_verified: bool,
    pub ip_link_implemented: bool,
    pub sync_state: String,
    pub transport_ready: bool,
    pub transfer_state: String,
    pub last_error: Option<String>,
    pub logs: VecDeque<LogEntry>,
    pub dropped_logs: u64,
    pub diagnostic: Option<Value>,
    pub preflight: Option<Value>,
}
impl Default for Snapshot {
    fn default() -> Self {
        Self {
            session_id: None,
            phase: Phase::Idle,
            link_state: LinkState::NotTested,
            interface: None,
            started_at_ms: None,
            requested_seconds: 0,
            apple_prepared_by_user: false,
            capture: None,
            tx_implementation: "not_implemented".into(),
            tx_verified: false,
            ip_link_implemented: false,
            sync_state: "not_observed".into(),
            transport_ready: false,
            transfer_state: "not_started".into(),
            last_error: None,
            logs: VecDeque::new(),
            dropped_logs: 0,
            diagnostic: None,
            preflight: None,
        }
    }
}
struct Inner {
    snapshot: Snapshot,
    cancel: Option<Arc<AtomicBool>>,
    epoch: Instant,
    sequence: u64,
}
impl Default for Inner {
    fn default() -> Self {
        Self {
            snapshot: Snapshot::default(),
            cancel: None,
            epoch: Instant::now(),
            sequence: 0,
        }
    }
}
impl Inner {
    fn log(&mut self, level: &str, kind: &str, message: &str, data: Value) {
        self.sequence += 1;
        if self.snapshot.logs.len() == MAX_LOGS {
            self.snapshot.logs.pop_front();
            self.snapshot.dropped_logs += 1;
        }
        self.snapshot.logs.push_back(LogEntry {
            sequence: self.sequence,
            elapsed_ms: self.epoch.elapsed().as_millis() as u64,
            level: level.into(),
            kind: kind.into(),
            message: message.chars().take(1024).collect(),
            data,
        });
    }
    fn apply(&mut self, report: CaptureReport) {
        let before = self.snapshot.link_state.clone();
        self.snapshot.link_state = classify(&report);
        self.snapshot.sync_state = if report.peers.iter().any(|p| p.sync_master.is_some()) {
            "parameters_observed_not_synchronized"
        } else {
            "not_observed"
        }
        .into();
        if before != self.snapshot.link_state {
            self.log(
                "info",
                "link_evidence",
                "Nueva evidencia de captura; no demuestra enlace AWDL",
                json!({"state":self.snapshot.link_state,"linkType":report.link_type}),
            );
        }
        let previous = self
            .snapshot
            .capture
            .as_ref()
            .map(|c| c.awdl_action_frames)
            .unwrap_or(0);
        if report.awdl_action_frames > previous {
            self.log(
                "info",
                "awdl_rx",
                "Tramas de acción AWDL identificadas",
                json!({"actionFrames":report.awdl_action_frames,"peerCount":report.peers.len()}),
            );
        }
        self.log("info","capture_sample","Resumen de captura",json!({"packets":report.packets,"bytes":report.bytes,"actionFrames":report.awdl_action_frames,"ipv6Packets":report.awdl_ipv6_packets,"malformed":report.malformed_frames}));
        self.snapshot.capture = Some(report);
    }
}

pub fn classify(report: &CaptureReport) -> LinkState {
    if report.awdl_action_frames > 0 || report.awdl_ipv6_packets > 0 {
        LinkState::AwdlActivityNoLink
    } else if !matches!(report.link_type, 105 | 127) {
        LinkState::CaptureUnavailable
    } else {
        LinkState::NoDevicesObserved
    }
}

#[derive(Clone, Default)]
pub struct Discovery {
    inner: Arc<Mutex<Inner>>,
}
impl Discovery {
    pub fn snapshot(&self) -> Result<Snapshot, String> {
        Ok(self
            .inner
            .lock()
            .map_err(|_| "Estado de descubrimiento no disponible")?
            .snapshot
            .clone())
    }
    pub fn record_diagnostic(&self, diagnostic: Value) -> Result<(), String> {
        let mut inner = self
            .inner
            .lock()
            .map_err(|_| "Estado de descubrimiento no disponible")?;
        inner.snapshot.diagnostic = Some(diagnostic);
        inner.log(
            "info",
            "diagnostic",
            "Diagnóstico Windows actualizado",
            Value::Null,
        );
        Ok(())
    }
    /// Preserve real capability probes alongside packet-derived observations.
    pub fn record_preflight(&self, evidence: Value) -> Result<(), String> {
        let mut inner = self
            .inner
            .lock()
            .map_err(|_| "Estado de descubrimiento no disponible")?;
        inner.snapshot.preflight = Some(evidence);
        inner.log(
            "info",
            "preflight",
            "Capacidades Npcap y estado Native Wi-Fi consultados antes de capturar",
            Value::Null,
        );
        Ok(())
    }
    /// The supplied worker performs actual backend I/O; tests substitute only here.
    pub fn start<F>(
        &self,
        interface: String,
        seconds: u16,
        apple_prepared: bool,
        cancel: Arc<AtomicBool>,
        worker: F,
    ) -> Result<Snapshot, String>
    where
        F: FnOnce(
                Duration,
                &AtomicBool,
                &mut dyn FnMut(&CaptureReport),
            ) -> Result<CaptureReport, String>
            + Send
            + 'static,
    {
        if !(1..=120).contains(&seconds) {
            return Err("Elige una duración de 1 a 120 segundos".into());
        }
        if interface.is_empty() || interface.len() > 512 {
            return Err("Selecciona una interfaz Npcap".into());
        }
        let id;
        {
            let mut inner = self
                .inner
                .lock()
                .map_err(|_| "Estado de descubrimiento no disponible")?;
            if inner.snapshot.phase.active() {
                return Err("Ya hay un descubrimiento en curso".into());
            }
            let millis = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap_or_default()
                .as_millis() as u64;
            id = format!("{millis}-{}", NEXT_ID.fetch_add(1, Ordering::Relaxed));
            let diagnostic = inner.snapshot.diagnostic.take();
            inner.snapshot = Snapshot {
                session_id: Some(id.clone()),
                phase: Phase::Starting,
                interface: Some(interface),
                started_at_ms: Some(millis),
                requested_seconds: seconds,
                apple_prepared_by_user: apple_prepared,
                diagnostic,
                ..Snapshot::default()
            };
            inner.epoch = Instant::now();
            inner.sequence = 0;
            inner.cancel = Some(cancel.clone());
            inner.log(
                "info",
                "session_start",
                "Descubrimiento pasivo iniciado; no cambia modo, canal ni transmite",
                json!({"applePreparedByUser":apple_prepared,"seconds":seconds}),
            );
            inner.log(
                "info",
                "transport_blocked",
                "Backend Npcap: TX AWDL e interfaz IPv6 AWDL todavía no implementados/verificados",
                Value::Null,
            );
        }
        let discovery = self.clone();
        let job_id = id.clone();
        let spawned = std::thread::Builder::new()
            .name("windrop-discovery".into())
            .spawn(move || {
                let mut publish = |report: &CaptureReport| {
                    if let Ok(mut inner) = discovery.inner.lock() {
                        if inner.snapshot.session_id.as_deref() == Some(&job_id) {
                            if inner.snapshot.phase != Phase::Stopping {
                                inner.snapshot.phase = Phase::Running;
                            }
                            inner.apply(report.clone());
                        }
                    }
                };
                let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                    worker(Duration::from_secs(seconds.into()), &cancel, &mut publish)
                }));
                let result = result
                    .unwrap_or_else(|_| Err("El worker de captura terminó inesperadamente".into()));
                discovery.finish(&job_id, result);
            });
        if let Err(error) = spawned {
            self.finish(&id, Err(format!("No se pudo iniciar la captura: {error}")));
            return Err(error.to_string());
        }
        self.snapshot()
    }
    fn finish(&self, id: &str, result: Result<CaptureReport, String>) {
        if let Ok(mut inner) = self.inner.lock() {
            if inner.snapshot.session_id.as_deref() != Some(id) {
                return;
            }
            match result {
                Ok(report) => {
                    let cancelled = report.cancelled;
                    let reason = report.stop_reason.clone();
                    inner.apply(report);
                    inner.snapshot.phase = if cancelled {
                        Phase::Stopped
                    } else {
                        Phase::Completed
                    };
                    inner.log(
                        "info",
                        "session_end",
                        "La sesión ha terminado; consulta las evidencias de RX/TX por separado",
                        json!({"reason":reason}),
                    );
                }
                Err(error) => {
                    inner.snapshot.phase = Phase::Failed;
                    inner.snapshot.last_error = Some(error.clone());
                    inner.log("error", "backend_error", &error, Value::Null);
                }
            }
            inner.cancel = None;
        }
    }
    pub fn stop(&self) -> Result<Snapshot, String> {
        let mut inner = self
            .inner
            .lock()
            .map_err(|_| "Estado de descubrimiento no disponible")?;
        if let Some(cancel) = inner.cancel.clone() {
            cancel.store(true, Ordering::Relaxed);
            inner.snapshot.phase = Phase::Stopping;
            inner.log("info", "stop_requested", "Parada solicitada", Value::Null);
        }
        Ok(inner.snapshot.clone())
    }
    pub fn export_json(&self) -> Result<String, String> {
        let snapshot = self.snapshot()?;
        serde_json::to_string_pretty(&json!({"schemaVersion":1,"appVersion":env!("CARGO_PKG_VERSION"),"mode":"passive_awdl_diagnostic","appleInteropVerified":false,"session":snapshot})).map_err(|e|e.to_string())
    }
    pub fn require_transport(&self) -> Result<(), String> {
        let snapshot = self.snapshot()?;
        // No production backend currently creates a duplex AWDL/IP link. Receiving
        // mDNS or sync parameters, or having a derived address, cannot bypass this.
        Err(format!("Transporte AWDL no operativo: TX {}, enlace IPv6 implementado: {}. Estado de captura: {:?}",snapshot.tx_implementation,snapshot.ip_link_implemented,snapshot.link_state))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::radio::{self, Packet, RadioCapture};
    struct Idle(i32);
    impl RadioCapture for Idle {
        fn link_type(&self) -> i32 {
            self.0
        }
        fn poll(&mut self) -> Result<Option<Packet>, String> {
            Ok(None)
        }
    }
    fn wait(discovery: &Discovery) -> Snapshot {
        let until = Instant::now() + Duration::from_secs(3);
        loop {
            let snapshot = discovery.snapshot().unwrap();
            if !snapshot.phase.active() {
                return snapshot;
            }
            assert!(Instant::now() < until);
            std::thread::sleep(Duration::from_millis(10));
        }
    }
    #[test]
    fn ethernet_is_capture_blocker_not_absence_of_apple() {
        let d = Discovery::default();
        d.start(
            "fixture".into(),
            1,
            false,
            Arc::new(AtomicBool::new(false)),
            |_, cancel, update| {
                radio::capture_with_updates(
                    &mut Idle(1),
                    "fixture".into(),
                    Duration::from_millis(10),
                    cancel,
                    update,
                )
            },
        )
        .unwrap();
        let s = wait(&d);
        assert_eq!(s.link_state, LinkState::CaptureUnavailable);
        assert!(!s.apple_prepared_by_user);
        assert!(!s.transport_ready);
        assert!(d.require_transport().is_err());
        let json: Value = serde_json::from_str(&d.export_json().unwrap()).unwrap();
        assert_eq!(json["appleInteropVerified"], false);
        assert_eq!(json["session"]["capture"]["linkType"], 1);
    }
    #[test]
    fn raw_silence_does_not_claim_card_incompatibility() {
        let d = Discovery::default();
        d.start(
            "fixture".into(),
            1,
            true,
            Arc::new(AtomicBool::new(false)),
            |_, cancel, update| {
                radio::capture_with_updates(
                    &mut Idle(105),
                    "fixture".into(),
                    Duration::from_millis(10),
                    cancel,
                    update,
                )
            },
        )
        .unwrap();
        let s = wait(&d);
        assert_eq!(s.link_state, LinkState::NoDevicesObserved);
        assert!(!s.tx_verified);
    }
    #[test]
    fn rejects_parallel_sessions_and_stop_waits_for_worker() {
        let d = Discovery::default();
        d.start(
            "fixture".into(),
            5,
            false,
            Arc::new(AtomicBool::new(false)),
            |duration, cancel, update| {
                radio::capture_with_updates(
                    &mut Idle(105),
                    "fixture".into(),
                    duration,
                    cancel,
                    update,
                )
            },
        )
        .unwrap();
        assert!(d
            .start(
                "other".into(),
                1,
                false,
                Arc::new(AtomicBool::new(false)),
                |_, _, _| unreachable!()
            )
            .is_err());
        d.stop().unwrap();
        assert_eq!(wait(&d).phase, Phase::Stopped);
    }
    #[test]
    fn retains_partial_evidence_when_backend_fails() {
        let d = Discovery::default();
        d.start(
            "fixture".into(),
            1,
            false,
            Arc::new(AtomicBool::new(false)),
            |_, cancel, update| {
                radio::capture_with_updates(
                    &mut Idle(127),
                    "fixture".into(),
                    Duration::from_millis(1),
                    cancel,
                    update,
                )?;
                Err("device removed: pcap error -1".into())
            },
        )
        .unwrap();
        let s = wait(&d);
        assert_eq!(s.phase, Phase::Failed);
        assert!(s.capture.is_some());
        assert!(s.last_error.unwrap().contains("pcap error -1"));
    }
    #[test]
    fn technical_log_has_hard_memory_limit() {
        let mut inner = Inner::default();
        for _ in 0..1024 {
            inner.log("info", "fixture", "test", Value::Null);
        }
        assert_eq!(inner.snapshot.logs.len(), MAX_LOGS);
        assert_eq!(inner.snapshot.dropped_logs, 512);
        assert_eq!(inner.snapshot.logs.front().unwrap().sequence, 513);
    }
}
