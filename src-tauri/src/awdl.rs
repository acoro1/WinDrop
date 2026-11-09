//! Windows-facing AWDL ingestion. Owly owns the portable protocol; this module
//! validates capture envelopes and keeps observations separate from AirDrop services.
use owly_airdrop::proto::mdns::{BrowseEvent, Browser, Message};
use owly_awdl::{
    frame::{self, Received},
    tlv::Advert,
    MacAddr,
};
use serde::Serialize;
use std::collections::BTreeMap;
use std::time::{Duration, Instant};

pub use owly_awdl::{
    Action, Channel, Config, Input, Ipv6Packet, Node, Presence, RadioConstraints, Time,
};

pub const MAX_FRAME: usize = 65_535;
const MAX_OBSERVED_PEERS: usize = 128;
const PEER_TTL_US: u64 = 30_000_000;

#[derive(Debug)]
pub struct CaptureFrame {
    pub bytes: Vec<u8>,
    pub rssi: Option<i8>,
}

/// DLT 105 is an 802.11 frame without FCS; DLT 127 describes FCS via Radiotap.
/// Ethernet is deliberately never interpreted as an over-the-air AWDL frame.
pub fn decode_capture(link: i32, packet: &[u8]) -> Result<Option<CaptureFrame>, String> {
    if packet.len() > MAX_FRAME {
        return Err("Trama mayor que el límite de captura".into());
    }
    if link == 105 {
        return Ok(Some(CaptureFrame {
            bytes: packet.to_vec(),
            rssi: None,
        }));
    }
    if link != 127 {
        return Ok(None);
    }
    if packet.len() < 8 || packet[0] != 0 {
        return Err("Cabecera Radiotap inválida".into());
    }
    let header_len = u16::from_le_bytes([packet[2], packet[3]]) as usize;
    if header_len < 8 || header_len > packet.len() {
        return Err("Longitud Radiotap inválida".into());
    }
    let present = u32::from_le_bytes(packet[4..8].try_into().unwrap());
    let mut bitmap = present;
    let mut fields = 8;
    let mut words = 1;
    while bitmap & 0x8000_0000 != 0 {
        if fields + 4 > header_len || words >= 64 {
            return Err("Bitmap Radiotap truncado".into());
        }
        bitmap = u32::from_le_bytes(packet[fields..fields + 4].try_into().unwrap());
        fields += 4;
        words += 1;
    }
    let mut flags = 0;
    let mut rssi = None;
    // Only the first six standard fields are needed: TSFT, flags, rate,
    // channel, FHSS and signal. Their alignment is relative to the header start.
    for (bit, (alignment, size)) in [(8, 8), (1, 1), (1, 1), (2, 4), (2, 2), (1, 1)]
        .into_iter()
        .enumerate()
    {
        if present & (1 << bit) == 0 {
            continue;
        }
        fields = (fields + alignment - 1) & !(alignment - 1);
        if fields + size > header_len {
            return Err("Campos Radiotap truncados".into());
        }
        if bit == 1 {
            flags = packet[fields];
        }
        if bit == 5 {
            rssi = Some(packet[fields] as i8);
        }
        fields += size;
    }
    if flags & 0x40 != 0 {
        return Err("Radiotap indica FCS incorrecto".into());
    }
    let mut bytes = &packet[header_len..];
    if flags & 0x10 != 0 {
        if bytes.len() < 4 {
            return Err("FCS truncado".into());
        }
        let end = bytes.len() - 4;
        let fcs = u32::from_le_bytes(bytes[end..].try_into().unwrap());
        // With DATAPAD the CRC excludes capture-only padding; validated below.
        if flags & 0x20 == 0 && crc32fast::hash(&bytes[..end]) != fcs {
            return Err("FCS incorrecto".into());
        }
        bytes = &bytes[..end];
    }
    let mut bytes = bytes.to_vec();
    if flags & 0x20 != 0 {
        let fc = bytes.get(..2).ok_or("Control 802.11 truncado")?;
        let fc = u16::from_le_bytes([fc[0], fc[1]]);
        // Three-address QoS headers have two capture-only pad bytes.
        if fc & 0x00fc == 0x0088 && fc & 0x0300 == 0 {
            if bytes.len() < 28 {
                return Err("Padding QoS truncado".into());
            }
            bytes.drain(26..28);
        }
        if flags & 0x10 != 0 {
            let end = packet.len() - 4;
            let fcs = u32::from_le_bytes(packet[end..].try_into().unwrap());
            if crc32fast::hash(&bytes) != fcs {
                return Err("FCS incorrecto tras retirar padding".into());
            }
        }
    }
    Ok(Some(CaptureFrame { bytes, rssi }))
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ObservedPeer {
    pub mac: String,
    pub name: Option<String>,
    /// Derived from the MAC. No Windows route or neighbour entry is implied.
    pub link_local_address: String,
    pub version: Option<u8>,
    pub device_class: Option<u8>,
    pub channels: Option<[u8; 16]>,
    pub sync_master: Option<String>,
    pub aw_counter: Option<u16>,
    pub rssi: Option<i8>,
    pub action_frames: u64,
    pub last_seen_us: u64,
    pub air_drop_service_verified: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ObservedService {
    pub instance: String,
    pub host: String,
    pub address: String,
    pub port: u16,
    pub flags: u32,
    pub identity_verified: bool,
}

pub struct Observer {
    peers: BTreeMap<MacAddr, ObservedPeer>,
    browser: Browser,
    services: BTreeMap<String, ObservedService>,
    epoch: Instant,
    pub action_frames: u64,
    pub ipv6_packets: u64,
}

impl Default for Observer {
    fn default() -> Self {
        let epoch = Instant::now();
        Self {
            peers: BTreeMap::new(),
            browser: Browser::new(epoch),
            services: BTreeMap::new(),
            epoch,
            action_frames: 0,
            ipv6_packets: 0,
        }
    }
}

fn checksum_sum(data: &[u8]) -> u64 {
    data.chunks(2)
        .map(|c| u64::from(u16::from_be_bytes([c[0], *c.get(1).unwrap_or(&0)])))
        .sum()
}
fn udp_checksum(packet: &[u8]) -> u16 {
    let len = (packet.len() - 40) as u32;
    let mut sum = checksum_sum(&packet[8..40])
        + checksum_sum(&len.to_be_bytes())
        + 17
        + checksum_sum(&packet[40..]);
    while sum > 0xffff {
        sum = (sum & 0xffff) + (sum >> 16);
    }
    !(sum as u16)
}

fn mdns_message(packet: &[u8]) -> Result<Option<Message>, String> {
    // Extension headers and fragments are not reassembled by the passive browser.
    if packet[6] != 17 || packet[7] != 255 || packet.len() < 48 {
        return Ok(None);
    }
    let udp = &packet[40..];
    if udp[..4] != [0x14, 0xe9, 0x14, 0xe9] {
        return Ok(None);
    }
    if u16::from_be_bytes([udp[4], udp[5]]) as usize != udp.len()
        || udp[6..8] == [0, 0]
        || udp_checksum(packet) != 0
    {
        return Err("Datagrama mDNS con longitud o checksum UDP incorrectos".into());
    }
    let source = std::net::Ipv6Addr::from(<[u8; 16]>::try_from(&packet[8..24]).unwrap());
    if !source.is_unicast_link_local() {
        return Ok(None);
    }
    Message::decode(&udp[8..])
        .map(Some)
        .map_err(|e| e.to_string())
}

impl Observer {
    /// Returns false for unrelated traffic. A match requires AWDL's BSSID,
    /// unfragmented/unprotected three-address framing and a valid payload.
    pub fn ingest(&mut self, bytes: &[u8], rssi: Option<i8>, now_us: u64) -> Result<bool, String> {
        if bytes.len() > MAX_FRAME {
            return Err("Trama demasiado grande".into());
        }
        let Some(header) = frame::parse_header(bytes) else {
            return Ok(false);
        };
        if header.bssid != owly_awdl::BSSID
            || header.fc & 0xc303 != 0
            || header.src.is_multicast()
            || header.src.0 == [0; 6]
        {
            return Ok(false);
        }
        match frame::parse(bytes).map_err(|e| e.to_string())? {
            Received::Action { header, tlvs, .. } => {
                let advert = Advert::parse(tlvs).map_err(|e| e.to_string())?;
                self.expire(now_us);
                if !self.peers.contains_key(&header.src) && self.peers.len() >= MAX_OBSERVED_PEERS {
                    if let Some(oldest) = self
                        .peers
                        .iter()
                        .min_by_key(|(_, p)| p.last_seen_us)
                        .map(|(m, _)| *m)
                    {
                        self.peers.remove(&oldest);
                    }
                }
                let peer = self
                    .peers
                    .entry(header.src)
                    .or_insert_with(|| ObservedPeer {
                        mac: header.src.to_string(),
                        name: None,
                        link_local_address: header.src.link_local().to_string(),
                        version: None,
                        device_class: None,
                        channels: None,
                        sync_master: None,
                        aw_counter: None,
                        rssi: None,
                        action_frames: 0,
                        last_seen_us: now_us,
                        air_drop_service_verified: false,
                    });
                if let Some(name) = advert.name {
                    peer.name = Some(name.chars().filter(|c| !c.is_control() && !matches!(*c, '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}')).collect());
                }
                if let Some((v, c)) = advert.version {
                    peer.version = Some(v);
                    peer.device_class = Some(c);
                }
                if let Some(sequence) = advert.sequence {
                    peer.channels = Some(sequence.channels());
                }
                if let Some(sync) = advert.sync {
                    peer.sync_master = Some(sync.master.to_string());
                    peer.aw_counter = Some(sync.aw_counter);
                }
                peer.rssi = rssi;
                peer.action_frames += 1;
                peer.last_seen_us = now_us;
                self.action_frames += 1;
                Ok(true)
            }
            Received::Data {
                header,
                amsdu,
                body,
            } => {
                let packets = frame::msdus(&header, amsdu, body).map_err(|e| e.to_string())?;
                let mut ipv6 = 0;
                let mut messages = Vec::new();
                for p in packets {
                    if p.ethertype != 0x86dd {
                        continue;
                    }
                    if p.payload.len() < 40 || p.payload[0] >> 4 != 6 {
                        return Err("Cabecera IPv6 inválida".into());
                    }
                    let len = u16::from_be_bytes([p.payload[4], p.payload[5]]) as usize;
                    if p.payload.len() != 40 + len {
                        return Err("Longitud IPv6 inválida".into());
                    }
                    if let Some(message) = mdns_message(p.payload)? {
                        messages.push(message);
                    }
                    ipv6 += 1;
                }
                let now = self
                    .epoch
                    .checked_add(Duration::from_micros(now_us))
                    .ok_or("Instante de captura fuera de rango")?;
                for message in messages {
                    self.browser.handle(&message, now);
                }
                self.drain_services();
                self.ipv6_packets += ipv6;
                Ok(ipv6 > 0)
            }
            _ => Ok(false),
        }
    }

    pub fn expire(&mut self, now_us: u64) {
        self.peers
            .retain(|_, p| now_us.saturating_sub(p.last_seen_us) <= PEER_TTL_US);
        // on_timer also builds a query; a passive observer intentionally discards it.
        if let Some(now) = self.epoch.checked_add(Duration::from_micros(now_us)) {
            let _ = self.browser.on_timer(now);
        }
        self.drain_services();
    }

    pub fn peers(&self) -> Vec<ObservedPeer> {
        self.peers.values().cloned().collect()
    }
    pub fn services(&self) -> Vec<ObservedService> {
        self.services.values().cloned().collect()
    }
    fn drain_services(&mut self) {
        while let Some(event) = self.browser.poll_event() {
            match event {
                BrowseEvent::Found(f) if f.port != 0 => {
                    self.services.insert(
                        f.instance.clone(),
                        ObservedService {
                            instance: f.instance,
                            host: f.host,
                            address: f.addr.to_string(),
                            port: f.port,
                            flags: f.flags,
                            identity_verified: false,
                        },
                    );
                }
                BrowseEvent::Lost(name) => {
                    self.services.remove(&name);
                }
                _ => (),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use owly_awdl::tlv;
    fn action() -> Vec<u8> {
        frame::action_frame(
            MacAddr([2, 1, 2, 3, 4, 5]),
            3,
            frame::subtype::MIF,
            100,
            |out| {
                tlv::put_arpa(out, "test-device");
                tlv::put_version(out, 2);
            },
        )
    }
    fn radiotap(frame: &[u8], flags: u8) -> Vec<u8> {
        let mut out = vec![0, 0, 9, 0, 2, 0, 0, 0, flags];
        out.extend(frame);
        out
    }
    #[test]
    fn observes_valid_frames_without_claiming_airdrop() {
        let mut observer = Observer::default();
        assert!(observer.ingest(&action(), Some(-42), 100).unwrap());
        let p = &observer.peers()[0];
        assert_eq!(p.name.as_deref(), Some("test-device"));
        assert_eq!(p.device_class, Some(2));
        assert!(!p.air_drop_service_verified);
        observer.expire(PEER_TTL_US + 101);
        assert!(observer.peers().is_empty());
    }
    #[test]
    fn rejects_malformed_tlvs_and_unrelated_or_protected_frames() {
        let mut observer = Observer::default();
        let mut bad = action();
        bad.extend([21, 255, 255]);
        assert!(observer.ingest(&bad, None, 0).is_err());
        assert!(observer.peers().is_empty());
        for offset in [1, 16, 25] {
            let mut other = action();
            other[offset] ^= 0x40;
            assert!(!observer.ingest(&other, None, 0).unwrap());
        }
        assert!(decode_capture(1, &action()).unwrap().is_none());
    }
    #[test]
    fn handles_radiotap_extended_alignment_rssi_and_fcs() {
        let frame = action();
        let mut packet = radiotap(&frame, 0x10);
        packet.extend(crc32fast::hash(&frame).to_le_bytes());
        assert_eq!(decode_capture(127, &packet).unwrap().unwrap().bytes, frame);
        *packet.last_mut().unwrap() ^= 1;
        assert!(decode_capture(127, &packet).is_err());
        assert!(decode_capture(127, &radiotap(&frame, 0x40)).is_err());
        // Two present words, TSFT at offset 16, flags at 24, RSSI at 25.
        let mut packet = vec![0, 0, 26, 0, 0x23, 0, 0, 0x80, 0, 0, 0, 0, 0, 0, 0, 0];
        packet.extend([0; 8]);
        packet.extend([0, 214]);
        packet.extend(&frame);
        let decoded = decode_capture(127, &packet).unwrap().unwrap();
        assert_eq!(decoded.rssi, Some(-42));
        assert_eq!(decoded.bytes, frame);
    }
    #[test]
    fn arbitrary_truncations_never_panic() {
        let packet = radiotap(&action(), 0);
        for len in 0..packet.len() {
            if let Ok(Some(frame)) = decode_capture(127, &packet[..len]) {
                let _ = Observer::default().ingest(&frame.bytes, frame.rssi, 0);
            }
        }
    }
    #[test]
    fn portable_node_builds_frames_and_plans_without_touching_radio() {
        let mut node = Node::new(
            Config::new(
                MacAddr([2, 0, 0, 0, 0, 1]),
                "WinDrop",
                RadioConstraints {
                    channel: Channel(6),
                    presence: Presence::Fixed,
                },
            ),
            Time(0),
        );
        let actions: Vec<_> = node.handle(Input::Timer(Time(200_000))).collect();
        assert!(actions.iter().any(|a| matches!(a, Action::ArmTimer(_))));
        assert!(actions
            .iter()
            .any(|a| matches!(a, Action::Transmit { frame, .. } if frame.is_action())));
        for a in actions {
            if let Action::Transmit { frame, .. } = a {
                assert!(Observer::default()
                    .ingest(&frame.bytes, None, 200_000)
                    .unwrap());
            }
        }
    }
    #[test]
    fn discovers_mdns_only_inside_valid_awdl_ipv6_udp() {
        use owly_airdrop::proto::mdns::{Service, MDNS_GROUP};
        let src = MacAddr([2, 1, 2, 3, 4, 5]);
        let service = Service {
            instance: "012345abcdef".into(),
            host: "test-host".into(),
            port: 8770,
            addr: src.link_local(),
            flags: 0x89,
        };
        let dns = service.announcement();
        let mut packet = vec![0u8; 48];
        packet[0] = 0x60;
        packet[6] = 17;
        packet[7] = 255;
        packet[4..6].copy_from_slice(&((8 + dns.len()) as u16).to_be_bytes());
        packet[8..24].copy_from_slice(&src.link_local().octets());
        packet[24..40].copy_from_slice(&MDNS_GROUP.octets());
        packet[40..44].copy_from_slice(&[0x14, 0xe9, 0x14, 0xe9]);
        packet[44..46].copy_from_slice(&((8 + dns.len()) as u16).to_be_bytes());
        packet.extend(dns);
        let checksum = udp_checksum(&packet);
        packet[46..48].copy_from_slice(&checksum.to_be_bytes());
        let raw = frame::data_frame(src, MacAddr([0x33, 0x33, 0, 0, 0, 0xfb]), 1, 1, &packet);
        let mut observer = Observer::default();
        assert!(observer.ingest(&raw, None, 0).unwrap());
        let services = observer.services();
        assert_eq!(services.len(), 1);
        assert_eq!(services[0].port, 8770);
        assert!(!services[0].identity_verified);
        observer.expire(121_000_000);
        assert!(observer.services().is_empty());
        packet[46] ^= 1;
        let raw = frame::data_frame(src, MacAddr([0x33, 0x33, 0, 0, 0, 0xfb]), 1, 1, &packet);
        assert!(Observer::default().ingest(&raw, None, 0).is_err());
    }
    #[test]
    fn peer_table_is_bounded_under_address_flood() {
        let mut observer = Observer::default();
        for i in 0..300u16 {
            let m = MacAddr([2, 0, 0, 0, (i >> 8) as u8, i as u8]);
            let raw =
                frame::action_frame(m, 0, frame::subtype::MIF, 0, |out| tlv::put_version(out, 2));
            assert!(observer.ingest(&raw, None, u64::from(i)).unwrap());
        }
        assert_eq!(observer.peers().len(), MAX_OBSERVED_PEERS);
    }
}
