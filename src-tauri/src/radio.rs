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

#[derive(Debug, Serialize)]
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
}

pub fn capture(
    radio: &mut impl RadioCapture,
    interface: String,
    duration: Duration,
    cancel: &AtomicBool,
) -> Result<CaptureReport, String> {
    let link = radio.link_type();
    let started = Instant::now();
    let mut observer = Observer::default();
    let mut packets = 0;
    let mut bytes = 0;
    let mut malformed = 0;
    while started.elapsed() < duration && packets < 10_000 && !cancel.load(Ordering::Relaxed) {
        match radio.poll()? {
            None => std::thread::sleep(Duration::from_millis(10)),
            Some(packet) => {
                packets += 1;
                bytes += u64::from(packet.wire_len);
                match awdl::decode_capture(link, &packet.bytes) {
                    Ok(Some(frame)) => {
                        if observer
                            .ingest(
                                &frame.bytes,
                                frame.rssi,
                                started.elapsed().as_micros() as u64,
                            )
                            .is_err()
                        {
                            malformed += 1;
                        }
                    }
                    Err(_) => malformed += 1,
                    Ok(None) => (),
                }
            }
        }
    }
    let desc = match link {
        1 => "Ethernet: no expone tramas 802.11",
        105 => "IEEE 802.11",
        127 => "IEEE 802.11 Radiotap",
        _ => "Enlace no compatible con el analizador AWDL",
    };
    observer.expire(started.elapsed().as_micros() as u64);
    Ok(CaptureReport {
        interface, link_type: link, link_description: desc.into(), packets, bytes,
        malformed_frames: malformed, awdl_action_frames: observer.action_frames,
        awdl_ipv6_packets: observer.ipv6_packets, peers: observer.peers(), services: observer.services(), awdl_verified: false,
        elapsed_ms: started.elapsed().as_millis() as u64, cancelled: cancel.load(Ordering::Relaxed),
        observations: vec!["Captura pasiva: no cambia modos ni canales y no transmite".into(),
            "Los peers observados no son destinatarios AirDrop autenticados; su identidad no está verificada".into(),
            "Se conservan metadatos AWDL en memoria, no contenidos de archivos ni paquetes completos".into()],
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    struct Idle;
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
