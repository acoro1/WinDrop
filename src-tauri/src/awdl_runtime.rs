//! The real portable Owly executor, between a backend's raw radio and IPv6 port.
//! Npcap's passive backend does NOT satisfy this contract. No virtual adapter or
//! kernel driver is installed here, and no TCP/IP interface is invented.
use owly_awdl::{
    driver::{self, Air, Netif, Running},
    Config, PeerInfo,
};
use std::io;
use tokio::sync::watch;

#[derive(Debug, Clone)]
pub struct BackendCapabilities {
    pub raw_80211_rx: bool,
    /// Implementation must accept 802.11 frames with rate/no-ACK semantics.
    /// Presence of pcap_sendpacket alone does not satisfy this field.
    pub raw_80211_tx: bool,
    pub fixed_channel: Option<u8>,
    /// Real host IPv6 packet input/output, not just a derived link-local address.
    pub ipv6_port: bool,
}

impl BackendCapabilities {
    pub fn passive_npcap(link: i32) -> Self {
        Self {
            raw_80211_rx: matches!(link, 105 | 127),
            raw_80211_tx: false,
            fixed_channel: None,
            ipv6_port: false,
        }
    }
    pub fn validate(&self, config: &Config) -> io::Result<()> {
        let mut missing = Vec::new();
        if !self.raw_80211_rx {
            missing.push("RX 802.11");
        }
        if !self.raw_80211_tx {
            missing.push("backend TX AWDL con rate/ACK");
        }
        if self.fixed_channel != Some(config.radio.channel.0) {
            missing.push("canal fijo controlado");
        }
        if !self.ipv6_port {
            missing.push("puerto IPv6 operativo");
        }
        if !missing.is_empty() {
            return Err(io::Error::new(
                io::ErrorKind::Unsupported,
                format!(
                    "No se puede iniciar el nodo AWDL: falta {}",
                    missing.join(", ")
                ),
            ));
        }
        if config.addr.is_multicast()
            || config.addr.0 == [0; 6]
            || config.radio.channel.freq_mhz().is_none()
        {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "MAC o canal AWDL inválidos",
            ));
        }
        Ok(())
    }
}

pub struct AwdlRuntime {
    running: Running,
    peers: watch::Receiver<Vec<PeerInfo>>,
}
impl AwdlRuntime {
    /// Backend extensibility point: a vendor supplies Air and Netif. Timers,
    /// election, synchronization, queueing and IP delivery run in Owly's thread.
    /// Starting this executor is an attempt, never proof of Apple interoperability.
    pub fn start<A, N, F>(
        config: Config,
        capabilities: BackendCapabilities,
        open: F,
    ) -> io::Result<Self>
    where
        A: Air + 'static,
        N: Netif + 'static,
        F: FnOnce() -> io::Result<(A, N)> + Send + 'static,
    {
        capabilities.validate(&config)?;
        let (tx, peers) = watch::channel(Vec::new());
        let running = driver::spawn(config, open, tx)?;
        Ok(Self { running, peers })
    }
    pub fn peers(&self) -> watch::Receiver<Vec<PeerInfo>> {
        self.peers.clone()
    }
    pub fn failed(&self) -> watch::Receiver<Option<String>> {
        self.running.failed()
    }
    pub fn stop(self) {
        self.running.stop();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use owly_awdl::{
        driver::Received, frame::Frame, Channel, Ipv6Packet, MacAddr, Presence, RadioConstraints,
    };
    use tokio::{
        sync::mpsc,
        time::{timeout, Duration},
    };
    struct FixtureAir {
        rx: mpsc::Receiver<Received>,
        tx: mpsc::Sender<Received>,
    }
    impl Air for FixtureAir {
        async fn recv(&mut self) -> io::Result<Received> {
            self.rx
                .recv()
                .await
                .ok_or_else(|| io::Error::from(io::ErrorKind::BrokenPipe))
        }
        fn send(&mut self, frame: Frame) -> Result<(), Frame> {
            self.tx
                .try_send(Received {
                    bytes: frame.bytes.clone(),
                    rssi: Some(-30),
                })
                .map_err(|_| frame)
        }
    }
    struct FixtureIp {
        rx: mpsc::Receiver<Ipv6Packet>,
        tx: mpsc::Sender<Ipv6Packet>,
    }
    impl Netif for FixtureIp {
        async fn recv(&mut self) -> io::Result<Ipv6Packet> {
            self.rx
                .recv()
                .await
                .ok_or_else(|| io::Error::from(io::ErrorKind::BrokenPipe))
        }
        fn deliver(&mut self, packet: Ipv6Packet) {
            let _ = self.tx.try_send(packet);
        }
    }
    fn config(mac: MacAddr) -> Config {
        Config::new(
            mac,
            "protocol-test",
            RadioConstraints {
                channel: Channel(6),
                presence: Presence::Fixed,
            },
        )
    }
    fn capabilities() -> BackendCapabilities {
        BackendCapabilities {
            raw_80211_rx: true,
            raw_80211_tx: true,
            fixed_channel: Some(6),
            ipv6_port: true,
        }
    }
    #[test]
    fn passive_capture_cannot_open_active_radio_or_claim_an_ip_link() {
        let config = config(MacAddr([2, 0, 0, 0, 0, 1]));
        let error = AwdlRuntime::start::<FixtureAir, FixtureIp, _>(
            config,
            BackendCapabilities::passive_npcap(127),
            || panic!("must not open a radio"),
        )
        .err()
        .unwrap();
        assert_eq!(error.kind(), io::ErrorKind::Unsupported);
        assert!(error.to_string().contains("TX AWDL"));
    }
    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn executor_exchanges_awdl_frames_discovers_peers_and_delivers_ipv6() {
        // Entirely in-memory radio/IP test fixtures; never visible in the UI.
        let a = MacAddr([2, 0, 0, 0, 0, 1]);
        let b = MacAddr([2, 0, 0, 0, 0, 2]);
        let (a_air_tx, a_air_rx) = mpsc::channel(512);
        let (b_air_tx, b_air_rx) = mpsc::channel(512);
        let (a_host_tx, a_host_rx) = mpsc::channel(16);
        let (a_deliver_tx, _a_deliver_rx) = mpsc::channel(16);
        let (_b_host_tx, b_host_rx) = mpsc::channel(16);
        let (b_deliver_tx, mut b_deliver_rx) = mpsc::channel(16);
        let left = AwdlRuntime::start(config(a), capabilities(), move || {
            Ok((
                FixtureAir {
                    rx: a_air_rx,
                    tx: b_air_tx,
                },
                FixtureIp {
                    rx: a_host_rx,
                    tx: a_deliver_tx,
                },
            ))
        })
        .unwrap();
        let right = AwdlRuntime::start(config(b), capabilities(), move || {
            Ok((
                FixtureAir {
                    rx: b_air_rx,
                    tx: a_air_tx,
                },
                FixtureIp {
                    rx: b_host_rx,
                    tx: b_deliver_tx,
                },
            ))
        })
        .unwrap();
        let mut lp = left.peers();
        let mut rp = right.peers();
        timeout(Duration::from_secs(4), async {
            while !lp.borrow().iter().any(|p| p.mac == b) {
                lp.changed().await.unwrap();
            }
            while !rp.borrow().iter().any(|p| p.mac == a) {
                rp.changed().await.unwrap();
            }
        })
        .await
        .expect("AWDL peer discovery timed out in executor");
        let packet = Ipv6Packet::echo_request(a, b, 1, 1, b"WinDrop AWDL executor");
        let expected = packet.data.clone();
        a_host_tx.send(packet).await.unwrap();
        timeout(Duration::from_secs(3), async {
            loop {
                if b_deliver_rx.recv().await.unwrap().data == expected {
                    break;
                }
            }
        })
        .await
        .expect("AWDL IPv6 delivery timed out");
        assert!(left.failed().borrow().is_none());
        assert!(right.failed().borrow().is_none());
        left.stop();
        right.stop();
    }
}
