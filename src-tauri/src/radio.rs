//! Bounded capture orchestration, independent from Npcap. No TX claim is inferred
//! from capture success, monitor advertisement or pcap_sendpacket's return code.
use crate::awdl::{self, ObservedPeer, ObservedService, Observer};
use serde::Serialize;
use std::{
    sync::atomic::{AtomicBool, Ordering},
    time::{Duration, Instant},
};

pub struct Packet {
    pub bytes: Vec<u8>,
    pub wire_len: u32,
}

pub trait RadioCapture {
    fn link_type(&self) -> i32;
    /// Must return promptly, even on an idle adapter.
    fn poll(&mut self) -> Result<Option<Packet>, String>;
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CaptureReport {
    pub interface: String,
    pub link_type: i32,
    pub link_description: String,
    pub packets: u32,
    pub bytes: u64,
    pub malformed_frames: u32,
    pub awdl_action_frames: u64,
    pub awdl_ipv6_packets: u64,
    pub peers: Vec<ObservedPeer>,
    pub services: Vec<ObservedService>,
    pub awdl_verified: bool,
    pub elapsed_ms: u64,
    pub cancelled: bool,
    pub observations: Vec<String>,
    pub parse_errors: Vec<String>,
    pub stop_reason: Option<String>,
}

pub fn capture(
    radio: &mut impl RadioCapture,
    interface: String,
    duration: Duration,
    cancel: &AtomicBool,
) -> Result<CaptureReport, String> {
    capture_with_updates(radio, interface, duration, cancel, &mut |_| {})
}

/// Publishes the actual link type immediately, then bounded summaries at 250 ms.
/// Callbacks run on the capture worker, never on Tauri's UI thread.
pub fn capture_with_updates(
    radio: &mut impl RadioCapture,
    interface: String,
    duration: Duration,
    cancel: &AtomicBool,
    update: &mut dyn FnMut(&CaptureReport),
) -> Result<CaptureReport, String> {
    let link = radio.link_type();
    let started = Instant::now();
    let mut observer = Observer::default();
    let desc = match link {
        1 => "Ethernet: no expone tramas 802.11",
        105 => "IEEE 802.11",
        127 => "IEEE 802.11 Radiotap",
        _ => "Enlace no compatible con el analizador AWDL",
    };
    let mut report = CaptureReport {
        interface,
        link_type: link,
        link_description: desc.into(),
        packets: 0,
        bytes: 0,
        malformed_frames: 0,
        awdl_action_frames: 0,
        awdl_ipv6_packets: 0,
        peers: Vec::new(),
        services: Vec::new(),
        awdl_verified: false,
        elapsed_ms: 0,
        cancelled: false,
        parse_errors: Vec::new(),
        stop_reason: None,
        observations: vec![
            "Captura pasiva: no cambia modos ni canales y no transmite".into(),
            "La ausencia de tramas no prueba ausencia de Apple ni incompatibilidad de la tarjeta"
                .into(),
            "Solo se conservan metadatos AWDL; identidades y servicios no están autenticados"
                .into(),
        ],
    };
    update(&report);
    let mut published = Instant::now();
    let limit = if duration > Duration::from_secs(5) {
        100_000
    } else {
        10_000
    };
    let refresh = |report: &mut CaptureReport, observer: &mut Observer| {
        observer.expire(started.elapsed().as_micros() as u64);
        report.elapsed_ms = started.elapsed().as_millis() as u64;
        report.awdl_action_frames = observer.action_frames;
        report.awdl_ipv6_packets = observer.ipv6_packets;
        report.peers = observer.peers();
        report.services = observer.services();
    };
    while started.elapsed() < duration && report.packets < limit && !cancel.load(Ordering::Relaxed)
    {
        let packet = match radio.poll() {
            Ok(packet) => packet,
            Err(error) => {
                // Preserve frames seen since the last periodic update, even if the
                // adapter disappears before 250 ms have elapsed.
                refresh(&mut report, &mut observer);
                report.stop_reason = Some("backend_error".into());
                update(&report);
                return Err(error);
            }
        };
        match packet {
            None => std::thread::sleep(Duration::from_millis(10)),
            Some(packet) => {
                report.packets += 1;
                report.bytes += u64::from(packet.wire_len);
                let parsed = match awdl::decode_capture(link, &packet.bytes) {
                    Ok(Some(frame)) => observer
                        .ingest(
                            &frame.bytes,
                            frame.rssi,
                            started.elapsed().as_micros() as u64,
                        )
                        .map(|_| ()),
                    Err(error) => Err(error),
                    Ok(None) => Ok(()),
                };
                if let Err(error) = parsed {
                    report.malformed_frames += 1;
                    let error: String = error.chars().take(256).collect();
                    if report.parse_errors.len() < 16 && !report.parse_errors.contains(&error) {
                        report.parse_errors.push(error);
                    }
                }
            }
        }
        if published.elapsed() >= Duration::from_millis(250) {
            refresh(&mut report, &mut observer);
            update(&report);
            published = Instant::now();
        }
    }
    refresh(&mut report, &mut observer);
    report.cancelled = cancel.load(Ordering::Relaxed);
    report.stop_reason = Some(
        if report.cancelled {
            "cancelled"
        } else if report.packets >= limit {
            "packet_limit"
        } else {
            "time_limit"
        }
        .into(),
    );
    update(&report);
    Ok(report)
}

#[cfg(test)]
mod tests {
    use super::*;
    struct Idle;
    #[test]
    fn backend_failure_flushes_awdl_evidence_before_returning_error() {
        use owly_awdl::{frame, tlv, MacAddr};
        struct Interrupted(Option<Vec<u8>>);
        impl RadioCapture for Interrupted {
            fn link_type(&self) -> i32 {
                105
            }
            fn poll(&mut self) -> Result<Option<Packet>, String> {
                match self.0.take() {
                    Some(bytes) => Ok(Some(Packet {
                        wire_len: bytes.len() as u32,
                        bytes,
                    })),
                    None => Err("radio unplugged".into()),
                }
            }
        }
        let bytes = frame::action_frame(
            MacAddr([2, 0, 0, 0, 0, 1]),
            0,
            frame::subtype::MIF,
            0,
            |out| tlv::put_version(out, 2),
        );
        let mut last = None;
        let result = capture_with_updates(
            &mut Interrupted(Some(bytes)),
            "fixture".into(),
            Duration::from_secs(1),
            &AtomicBool::new(false),
            &mut |report| last = Some(report.clone()),
        );
        assert_eq!(result.unwrap_err(), "radio unplugged");
        let report = last.unwrap();
        assert_eq!(report.awdl_action_frames, 1);
        assert_eq!(report.peers.len(), 1);
        assert_eq!(report.stop_reason.as_deref(), Some("backend_error"));
        assert!(!report.awdl_verified);
    }
    impl RadioCapture for Idle {
        fn link_type(&self) -> i32 {
            1
        }
        fn poll(&mut self) -> Result<Option<Packet>, String> {
            Ok(None)
        }
    }
    #[test]
    fn idle_radio_is_bounded_and_cancellable() {
        let begin = Instant::now();
        let report = capture(
            &mut Idle,
            "test".into(),
            Duration::from_millis(30),
            &AtomicBool::new(false),
        )
        .unwrap();
        assert!(begin.elapsed() < Duration::from_secs(1));
        assert_eq!(report.packets, 0);
        let report = capture(
            &mut Idle,
            "test".into(),
            Duration::from_secs(5),
            &AtomicBool::new(true),
        )
        .unwrap();
        assert!(report.cancelled);
        assert_eq!(report.packets, 0);
        assert!(!report.awdl_verified);
    }
    #[test]
    fn backend_errors_are_not_successful_empty_captures() {
        struct Failed;
        impl RadioCapture for Failed {
            fn link_type(&self) -> i32 {
                127
            }
            fn poll(&mut self) -> Result<Option<Packet>, String> {
                Err("adapter removed".into())
            }
        }
        assert!(capture(
            &mut Failed,
            "test".into(),
            Duration::from_secs(1),
            &AtomicBool::new(false)
        )
        .is_err());
    }
    #[test]
    fn capture_reports_real_input_frames_and_never_treats_ethernet_as_awdl() {
        use owly_awdl::{frame, tlv, MacAddr};
        struct OneFrame {
            bytes: Option<Vec<u8>>,
            link: i32,
        }
        impl RadioCapture for OneFrame {
            fn link_type(&self) -> i32 {
                self.link
            }
            fn poll(&mut self) -> Result<Option<Packet>, String> {
                Ok(self.bytes.take().map(|bytes| Packet {
                    wire_len: bytes.len() as u32,
                    bytes,
                }))
            }
        }
        let bytes = frame::action_frame(
            MacAddr([2, 1, 2, 3, 4, 5]),
            0,
            frame::subtype::MIF,
            0,
            |out| tlv::put_version(out, 2),
        );
        for link in [1, 105] {
            let mut radio = OneFrame {
                bytes: Some(bytes.clone()),
                link,
            };
            let report = capture(
                &mut radio,
                "fixture".into(),
                Duration::from_millis(20),
                &AtomicBool::new(false),
            )
            .unwrap();
            assert_eq!(report.packets, 1);
            assert_eq!(report.awdl_action_frames, if link == 105 { 1 } else { 0 });
            assert_eq!(report.peers.len(), if link == 105 { 1 } else { 0 });
            assert!(!report.awdl_verified);
        }
    }
}
