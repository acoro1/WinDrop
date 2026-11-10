//! Npcap inspection and bounded capture. Monitor RX is opt-in from the CLI;
//! the application's existing capture path never changes WLAN modes.
fn require_monitor_link(link: i32) -> Result<(), String> {
    if matches!(link, 105 | 127) {
        Ok(())
    } else {
        Err(format!(
            "Monitor solicitado pero Npcap devolvió DLT {link}; no hay RX 802.11 utilizable"
        ))
    }
}
#[cfg(windows)]
mod windows {
    use crate::{
        awdl::MAX_FRAME,
        radio::{self, CaptureReport, Packet, RadioCapture},
    };
    use libloading::{Library, Symbol};
    use serde::Serialize;
    use std::{
        ffi::{c_char, c_int, c_uchar, c_void, CStr, CString},
        ptr,
        sync::atomic::AtomicBool,
        time::Duration,
    };

    #[repr(C)]
    struct PcapAddr {
        next: *mut PcapAddr,
        addr: *mut c_void,
        netmask: *mut c_void,
        broadaddr: *mut c_void,
        dstaddr: *mut c_void,
    }
    #[repr(C)]
    struct PcapIf {
        next: *mut PcapIf,
        name: *const c_char,
        description: *const c_char,
        addresses: *mut PcapAddr,
        flags: u32,
    }
    #[repr(C)]
    struct Timeval {
        sec: i32,
        usec: i32,
    }
    #[repr(C)]
    struct PcapPkthdr {
        ts: Timeval,
        caplen: u32,
        len: u32,
    }
    type FindAll = unsafe extern "C" fn(*mut *mut PcapIf, *mut c_char) -> c_int;
    type FreeAll = unsafe extern "C" fn(*mut PcapIf);
    type Create = unsafe extern "C" fn(*const c_char, *mut c_char) -> *mut c_void;
    type CanRfmon = unsafe extern "C" fn(*mut c_void) -> c_int;
    type Activate = unsafe extern "C" fn(*mut c_void) -> c_int;
    type Datalink = unsafe extern "C" fn(*mut c_void) -> c_int;
    type SetTimeout = unsafe extern "C" fn(*mut c_void, c_int) -> c_int;
    type SetSnaplen = unsafe extern "C" fn(*mut c_void, c_int) -> c_int;
    type SetPromisc = unsafe extern "C" fn(*mut c_void, c_int) -> c_int;
    type NextEx =
        unsafe extern "C" fn(*mut c_void, *mut *const PcapPkthdr, *mut *const c_uchar) -> c_int;
    type Close = unsafe extern "C" fn(*mut c_void);
    type Nonblock = unsafe extern "C" fn(*mut c_void, c_int, *mut c_char) -> c_int;
    type GetErr = unsafe extern "C" fn(*mut c_void) -> *const c_char;

    #[derive(Serialize)]
    #[serde(rename_all = "camelCase")]
    pub struct Interface {
        name: String,
        description: String,
        rfmon_capability: String,
        packet_injection_api_present: bool,
        awdl_tx_implementation: &'static str,
    }

    fn dll() -> Result<Library, String> {
        // Fixed trusted system location; never load a DLL from the working directory.
        let mut buffer = [0u16; 32768];
        let len = unsafe {
            windows_sys::Win32::System::SystemInformation::GetSystemDirectoryW(
                buffer.as_mut_ptr(),
                buffer.len() as u32,
            )
        } as usize;
        if len == 0 || len >= buffer.len() {
            return Err("Directorio de sistema no disponible".into());
        }
        let path = std::path::PathBuf::from(String::from_utf16_lossy(&buffer[..len]))
            .join("Npcap")
            .join("wpcap.dll");
        // Restrict dependent DLL lookup to Npcap's directory and System32 too.
        unsafe { libloading::os::windows::Library::load_with_flags(&path, 0x100 | 0x800) }
            .map(Library::from)
            .map_err(|e| format!("Npcap no disponible ({}): {e}", path.display()))
    }
    unsafe fn sym<'a, T>(l: &'a Library, name: &[u8]) -> Result<Symbol<'a, T>, String> {
        l.get(name)
            .map_err(|e| format!("Símbolo de Npcap no disponible: {e}"))
    }
    fn strptr(ptr: *const c_char) -> String {
        if ptr.is_null() {
            return String::new();
        }
        unsafe { CStr::from_ptr(ptr) }
            .to_string_lossy()
            .into_owned()
    }
    pub fn interfaces() -> Result<Vec<Interface>, String> {
        let library = dll()?;
        unsafe {
            let find: Symbol<FindAll> = sym(&library, b"pcap_findalldevs\0")?;
            let free: Symbol<FreeAll> = sym(&library, b"pcap_freealldevs\0")?;
            let create: Symbol<Create> = sym(&library, b"pcap_create\0")?;
            let can: Symbol<CanRfmon> = sym(&library, b"pcap_can_set_rfmon\0")?;
            let close: Symbol<Close> = sym(&library, b"pcap_close\0")?;
            type SendPacket = unsafe extern "C" fn(*mut c_void, *const c_uchar, c_int) -> c_int;
            // Symbol presence is only a library feature, never a radio capability.
            let packet_injection_api_present =
                library.get::<SendPacket>(b"pcap_sendpacket\0").is_ok();
            let mut list: *mut PcapIf = ptr::null_mut();
            let mut err = [0 as c_char; 256];
            if find(&mut list, err.as_mut_ptr()) != 0 {
                return Err(strptr(err.as_ptr()));
            }
            let mut result = Vec::new();
            let mut current = list;
            while !current.is_null() && result.len() < 128 {
                let p = &*current;
                let name = strptr(p.name);
                let mut rfmon = "no comprobado".to_string();
                if let Ok(cname) = CString::new(name.clone()) {
                    let handle = create(cname.as_ptr(), err.as_mut_ptr());
                    if !handle.is_null() {
                        rfmon = match can(handle) {
                            1 => "declarado disponible",
                            0 => "no disponible",
                            _ => "consulta fallida",
                        }
                        .into();
                        close(handle);
                    }
                }
                result.push(Interface {
                    name,
                    description: strptr(p.description),
                    rfmon_capability: rfmon,
                    packet_injection_api_present,
                    awdl_tx_implementation: "not_implemented_or_verified",
                });
                current = p.next;
            }
            free(list);
            Ok(result)
        }
    }
    pub fn capture_passive(name: String, cancel: &AtomicBool) -> Result<CaptureReport, String> {
        capture_live(name, Duration::from_secs(5), cancel, &mut |_| {})
    }
    pub fn capture_live(
        name: String,
        duration: Duration,
        cancel: &AtomicBool,
        update: &mut dyn FnMut(&CaptureReport),
    ) -> Result<CaptureReport, String> {
        capture_mode(name, duration, cancel, update, false)
    }
    /// Explicit monitor request, owned by libpcap until pcap_close. May interrupt
    /// the adapter's association. Does not inject frames or select a channel.
    pub fn capture_monitor(name: String, cancel: &AtomicBool) -> Result<CaptureReport, String> {
        let annotate = |report: &mut CaptureReport| {
            report.observations[0] =
                "RX monitor solicitado; no selecciona canal ni transmite AWDL".into();
        };
        let mut report = capture_mode(name, Duration::from_secs(5), cancel, &mut |_| {}, true)?;
        annotate(&mut report);
        Ok(report)
    }
    fn capture_mode(
        name: String,
        duration: Duration,
        cancel: &AtomicBool,
        update: &mut dyn FnMut(&CaptureReport),
        monitor: bool,
    ) -> Result<CaptureReport, String> {
        if !name.starts_with(r"\Device\NPF_") {
            return Err("Selecciona una interfaz enumerada por Npcap".into());
        }
        if !interfaces()?.iter().any(|i| i.name == name) {
            return Err("La interfaz ya no existe en Npcap".into());
        }
        let library = dll()?;
        unsafe {
            let create: Symbol<Create> = sym(&library, b"pcap_create\0")?;
            let snap: Symbol<SetSnaplen> = sym(&library, b"pcap_set_snaplen\0")?;
            let timeout: Symbol<SetTimeout> = sym(&library, b"pcap_set_timeout\0")?;
            let promisc: Symbol<SetPromisc> = sym(&library, b"pcap_set_promisc\0")?;
            let activate: Symbol<Activate> = sym(&library, b"pcap_activate\0")?;
            let link: Symbol<Datalink> = sym(&library, b"pcap_datalink\0")?;
            let next: Symbol<NextEx> = sym(&library, b"pcap_next_ex\0")?;
            let close: Symbol<Close> = sym(&library, b"pcap_close\0")?;
            let nonblock: Symbol<Nonblock> = sym(&library, b"pcap_setnonblock\0")?;
            let geterr: Symbol<GetErr> = sym(&library, b"pcap_geterr\0")?;
            let mut err = [0 as c_char; 256];
            let n = CString::new(name.clone()).map_err(|e| e.to_string())?;
            let handle = create(n.as_ptr(), err.as_mut_ptr());
            if handle.is_null() {
                return Err(strptr(err.as_ptr()));
            }
            struct Guard(*mut c_void, Close);
            impl Drop for Guard {
                fn drop(&mut self) {
                    unsafe { (self.1)(self.0) }
                }
            }
            let _guard = Guard(handle, *close);
            for rc in [
                snap(handle, MAX_FRAME as i32),
                timeout(handle, 50),
                promisc(handle, 0),
            ] {
                if rc != 0 {
                    return Err(format!(
                        "Configuración Npcap fallida ({rc}): {}",
                        strptr(geterr(handle))
                    ));
                }
            }
            if monitor {
                // Request even when can_set_rfmon reports false: activation's
                // actual error distinguishes rejection from an advertised mode.
                type SetRfmon = unsafe extern "C" fn(*mut c_void, c_int) -> c_int;
                let set: Symbol<SetRfmon> = sym(&library, b"pcap_set_rfmon\0")?;
                let rc = set(handle, 1);
                if rc != 0 {
                    return Err(format!(
                        "pcap_set_rfmon(1) falló ({rc}): {}",
                        strptr(geterr(handle))
                    ));
                }
            }
            let rc = activate(handle);
            if rc < 0 {
                return Err(format!(
                    "Npcap no pudo activar la captura (código {rc}): {}",
                    strptr(geterr(handle))
                ));
            }
            if nonblock(handle, 1, err.as_mut_ptr()) != 0 {
                return Err(format!(
                    "Npcap no admite lectura acotada: {}",
                    strptr(err.as_ptr())
                ));
            }
            let dl = link(handle);
            if dl < 0 {
                return Err(strptr(geterr(handle)));
            }
            if monitor {
                super::require_monitor_link(dl)?;
            }
            struct Session {
                handle: *mut c_void,
                next: NextEx,
                geterr: GetErr,
                link: i32,
            }
            impl RadioCapture for Session {
                fn link_type(&self) -> i32 {
                    self.link
                }
                fn poll(&mut self) -> Result<Option<Packet>, String> {
                    // libpcap memory lasts until the next read. Check bounds before copying.
                    unsafe {
                        let mut hdr = ptr::null();
                        let mut data = ptr::null();
                        match (self.next)(self.handle, &mut hdr, &mut data) {
                            0 => Ok(None),
                            1 => {
                                if hdr.is_null() || data.is_null() {
                                    return Err("Npcap devolvió punteros vacíos".into());
                                }
                                let header = &*hdr;
                                if header.caplen as usize > MAX_FRAME || header.caplen > header.len
                                {
                                    return Err("Longitud Npcap inválida".into());
                                }
                                Ok(Some(Packet {
                                    bytes: std::slice::from_raw_parts(data, header.caplen as usize)
                                        .to_vec(),
                                    wire_len: header.len,
                                }))
                            }
                            -2 => Err("La interfaz finalizó antes del plazo".into()),
                            _ => Err(format!(
                                "Lectura Npcap fallida: {}",
                                strptr((self.geterr)(self.handle))
                            )),
                        }
                    }
                }
            }
            let mut session = Session {
                handle,
                next: *next,
                geterr: *geterr,
                link: dl,
            };
            radio::capture_with_updates(&mut session, name, duration, cancel, update)
        }
    }
}
#[cfg(windows)]
pub use windows::{capture_live, capture_monitor, capture_passive, interfaces};
#[cfg(not(windows))]
pub fn capture_monitor(
    _: String,
    _: &std::sync::atomic::AtomicBool,
) -> Result<crate::radio::CaptureReport, String> {
    Err("Npcap requiere Windows".into())
}
#[cfg(not(windows))]
pub fn interfaces() -> Result<Vec<serde_json::Value>, String> {
    Err("Npcap requiere Windows".into())
}
#[cfg(not(windows))]
pub fn capture_passive(
    _name: String,
    _: &std::sync::atomic::AtomicBool,
) -> Result<crate::radio::CaptureReport, String> {
    Err("Npcap requiere Windows".into())
}
#[cfg(not(windows))]
pub fn capture_live(
    _: String,
    _: std::time::Duration,
    _: &std::sync::atomic::AtomicBool,
    _: &mut dyn FnMut(&crate::radio::CaptureReport),
) -> Result<crate::radio::CaptureReport, String> {
    Err("Npcap requiere Windows".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn monitor_request_must_never_fall_back_to_ethernet_or_unknown_links() {
        for link in [0, 1, 101, 999] {
            assert!(require_monitor_link(link).is_err());
        }
        for link in [105, 127] {
            assert!(require_monitor_link(link).is_ok());
            let caps = crate::awdl_runtime::BackendCapabilities::passive_npcap(link);
            assert!(!caps.raw_80211_tx);
            assert!(!caps.ipv6_port);
            assert!(caps.fixed_channel.is_none());
        }
    }
}
