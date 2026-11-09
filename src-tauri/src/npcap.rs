//! Read-only Npcap inspection and bounded passive capture. Never changes WLAN modes.
#[cfg(windows)]
mod windows {
    use libloading::{Library, Symbol};
    use serde::Serialize;
    use std::{ffi::{CStr, CString, c_char, c_int, c_uchar, c_void}, ptr, time::{Duration, Instant}};

    #[repr(C)]
    struct PcapAddr { next: *mut PcapAddr, addr: *mut c_void, netmask: *mut c_void, broadaddr: *mut c_void, dstaddr: *mut c_void }
    #[repr(C)]
    struct PcapIf { next: *mut PcapIf, name: *const c_char, description: *const c_char, addresses: *mut PcapAddr, flags: u32 }
    #[repr(C)]
    struct Timeval { sec: i32, usec: i32 }
    #[repr(C)]
    struct PcapPkthdr { ts: Timeval, caplen: u32, len: u32 }
    type FindAll = unsafe extern "C" fn(*mut *mut PcapIf, *mut c_char) -> c_int;
    type FreeAll = unsafe extern "C" fn(*mut PcapIf);
    type Create = unsafe extern "C" fn(*const c_char, *mut c_char) -> *mut c_void;
    type CanRfmon = unsafe extern "C" fn(*mut c_void) -> c_int;
    type Activate = unsafe extern "C" fn(*mut c_void) -> c_int;
    type Datalink = unsafe extern "C" fn(*mut c_void) -> c_int;
    type SetTimeout = unsafe extern "C" fn(*mut c_void, c_int) -> c_int;
    type SetSnaplen = unsafe extern "C" fn(*mut c_void, c_int) -> c_int;
    type SetPromisc = unsafe extern "C" fn(*mut c_void, c_int) -> c_int;
    type NextEx = unsafe extern "C" fn(*mut c_void, *mut *const PcapPkthdr, *mut *const c_uchar) -> c_int;
    type Close = unsafe extern "C" fn(*mut c_void);

    #[derive(Serialize)] #[serde(rename_all="camelCase")]
    pub struct Interface { name: String, description: String, rfmon_capability: String }
    #[derive(Serialize)] #[serde(rename_all="camelCase")]
    pub struct Capture { interface: String, link_type: i32, link_description: String, packets: u32, bytes: u64, awdl_verified: bool, observations: Vec<String> }

    fn dll() -> Result<Library, String> {
        // Fixed trusted system location; never load a DLL from the working directory.
        let path = std::env::var_os("WINDIR").map(std::path::PathBuf::from)
            .ok_or("WINDIR no definido")?.join("System32").join("Npcap").join("wpcap.dll");
        unsafe { Library::new(&path) }.map_err(|e| format!("Npcap no disponible ({}): {e}", path.display()))
    }
    unsafe fn sym<'a, T>(l: &'a Library, name: &[u8]) -> Result<Symbol<'a,T>, String> {
        l.get(name).map_err(|e| format!("Símbolo de Npcap no disponible: {e}"))
    }
    fn strptr(ptr: *const c_char) -> String { if ptr.is_null() { return String::new(); } unsafe { CStr::from_ptr(ptr) }.to_string_lossy().into_owned() }
    pub fn interfaces() -> Result<Vec<Interface>, String> {
        let library = dll()?;
        unsafe {
            let find: Symbol<FindAll> = sym(&library, b"pcap_findalldevs\0")?;
            let free: Symbol<FreeAll> = sym(&library, b"pcap_freealldevs\0")?;
            let create: Symbol<Create> = sym(&library, b"pcap_create\0")?;
            let can: Symbol<CanRfmon> = sym(&library, b"pcap_can_set_rfmon\0")?;
            let close: Symbol<Close> = sym(&library, b"pcap_close\0")?;
            let mut list: *mut PcapIf = ptr::null_mut(); let mut err = [0 as c_char; 256];
            if find(&mut list, err.as_mut_ptr()) != 0 { return Err(strptr(err.as_ptr())); }
            let mut result = Vec::new(); let mut current = list;
            while !current.is_null() && result.len() < 128 {
                let p = &*current;
                let name = strptr(p.name);
                let mut rfmon = "no comprobado".to_string();
                if let Ok(cname) = CString::new(name.clone()) {
                    let handle = create(cname.as_ptr(), err.as_mut_ptr());
                    if !handle.is_null() {
                        rfmon = match can(handle) { 1 => "declarado disponible", 0 => "no disponible", _ => "consulta fallida" }.into();
                        close(handle);
                    }
                }
                result.push(Interface { name, description: strptr(p.description), rfmon_capability: rfmon });
                current = p.next;
            }
            free(list);
            Ok(result)
        }
    }
    pub fn capture_passive(name: String) -> Result<Capture, String> {
        if !name.starts_with(r"\Device\NPF_") { return Err("Selecciona una interfaz enumerada por Npcap".into()); }
        if !interfaces()?.iter().any(|i| i.name == name) { return Err("La interfaz ya no existe en Npcap".into()); }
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
            let mut err = [0 as c_char; 256]; let n = CString::new(name.clone()).map_err(|e| e.to_string())?;
            let handle = create(n.as_ptr(), err.as_mut_ptr());
            if handle.is_null() { return Err(strptr(err.as_ptr())); }
            struct Guard(*mut c_void, Close);
            impl Drop for Guard { fn drop(&mut self) { unsafe { (self.1)(self.0) } } }
            let _guard = Guard(handle, *close);
            snap(handle, 256); timeout(handle, 500); promisc(handle, 0);
            let rc = activate(handle);
            if rc < 0 { return Err(format!("Npcap no pudo activar la captura (código {rc}). Prueba ejecutando WinDrop con los permisos que requiera Npcap.")); }
            let dl = link(handle); let started = Instant::now(); let mut packets = 0; let mut bytes = 0;
            // Read only headers: no packet payloads or addresses are stored or exported.
            while started.elapsed() < Duration::from_secs(5) && packets < 250 {
                let mut hdr = ptr::null(); let mut data = ptr::null();
                match next(handle, &mut hdr, &mut data) {
                    1 if !hdr.is_null() => { packets += 1; bytes += (*hdr).len as u64; },
                    0 => (),
                    -1 | -2 => break,
                    _ => break,
                }
            }
            let desc = match dl { 1 => "Ethernet (sin tramas Wi-Fi completas)", 105 => "IEEE 802.11", 127 => "IEEE 802.11 Radiotap", _ => "Tipo de enlace no identificado" };
            Ok(Capture { interface: name, link_type: dl, link_description: desc.into(), packets, bytes,
                awdl_verified: false, observations: vec!["Captura pasiva sin modificación del modo de radio".into(),
                "No se ha identificado ni validado ningún paquete AWDL; recibir paquetes no demuestra compatibilidad AirDrop".into(),
                "No se transmiten paquetes ni se guardan datos de las comunicaciones".into()] })
        }
    }
}
#[cfg(windows)] pub use windows::{capture_passive, interfaces};
#[cfg(not(windows))]
pub fn interfaces() -> Result<Vec<serde_json::Value>, String> { Err("Npcap requiere Windows".into()) }
#[cfg(not(windows))]
pub fn capture_passive(_name: String) -> Result<serde_json::Value, String> { Err("Npcap requiere Windows".into()) }
