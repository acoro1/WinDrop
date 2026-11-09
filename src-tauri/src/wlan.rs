//! Direct Native Wi-Fi API queries. No mode or channel changes.
use serde::Serialize;

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NativeInterface {
    pub guid: String,
    pub description: String,
    pub state: i32,
    pub current_operation_mode: Option<u32>,
    pub current_channel: Option<u32>,
    pub query_errors: Vec<String>,
}

#[cfg(windows)]
pub fn interfaces() -> Result<Vec<NativeInterface>, String> {
    use std::{ffi::c_void, ptr};
    use windows_sys::Win32::{Foundation::HANDLE, NetworkManagement::WiFi::*};
    struct Client(HANDLE);
    impl Drop for Client {
        fn drop(&mut self) {
            unsafe {
                WlanCloseHandle(self.0, ptr::null());
            }
        }
    }
    struct Allocation(*mut c_void);
    impl Drop for Allocation {
        fn drop(&mut self) {
            if !self.0.is_null() {
                unsafe {
                    WlanFreeMemory(self.0);
                }
            }
        }
    }
    unsafe fn query(
        client: HANDLE,
        guid: &windows_sys::core::GUID,
        opcode: WLAN_INTF_OPCODE,
    ) -> Result<u32, String> {
        let mut size = 0;
        let mut raw = ptr::null_mut();
        let rc = unsafe {
            WlanQueryInterface(
                client,
                guid,
                opcode,
                ptr::null(),
                &mut size,
                &mut raw,
                ptr::null_mut(),
            )
        };
        let allocation = Allocation(raw);
        if rc != 0 {
            return Err(format!("WlanQueryInterface({opcode}): Win32 {rc}"));
        }
        if allocation.0.is_null() || size < 4 {
            return Err("Native Wi-Fi devolvió un valor truncado".into());
        }
        Ok(unsafe { ptr::read_unaligned(allocation.0.cast::<u32>()) })
    }
    // Native Wi-Fi owns the variable-sized arrays. Scoped guards free them and
    // close the client on every exit; the array starts at InterfaceInfo's address.
    unsafe {
        let mut version = 0;
        let mut handle = ptr::null_mut();
        let rc = WlanOpenHandle(2, ptr::null(), &mut version, &mut handle);
        if rc != 0 {
            return Err(format!("WlanOpenHandle: Win32 {rc}"));
        }
        let client = Client(handle);
        let mut list = ptr::null_mut();
        let rc = WlanEnumInterfaces(client.0, ptr::null(), &mut list);
        let allocation = Allocation(list.cast());
        if rc != 0 {
            return Err(format!("WlanEnumInterfaces: Win32 {rc}"));
        }
        if allocation.0.is_null() {
            return Err("Native Wi-Fi no devolvió una lista".into());
        }
        let count = (*list).dwNumberOfItems as usize;
        if count > 128 {
            return Err("Demasiadas interfaces WLAN".into());
        }
        let entries = std::slice::from_raw_parts(
            ptr::addr_of!((*list).InterfaceInfo).cast::<WLAN_INTERFACE_INFO>(),
            count,
        );
        let mut out = Vec::new();
        for entry in entries {
            let g = entry.InterfaceGuid;
            let d = g.data4;
            let guid = format!(
                "{:08x}-{:04x}-{:04x}-{:02x}{:02x}-{:02x}{:02x}{:02x}{:02x}{:02x}{:02x}",
                g.data1, g.data2, g.data3, d[0], d[1], d[2], d[3], d[4], d[5], d[6], d[7]
            );
            let end = entry
                .strInterfaceDescription
                .iter()
                .position(|c| *c == 0)
                .unwrap_or(256);
            let mut errors = Vec::new();
            let mut read = |opcode| match query(client.0, &g, opcode) {
                Ok(n) => Some(n),
                Err(e) => {
                    errors.push(e);
                    None
                }
            };
            let mode = read(wlan_intf_opcode_current_operation_mode);
            let channel = read(wlan_intf_opcode_channel_number);
            out.push(NativeInterface {
                guid,
                description: String::from_utf16_lossy(&entry.strInterfaceDescription[..end]),
                state: entry.isState,
                current_operation_mode: mode,
                current_channel: channel,
                query_errors: errors,
            });
        }
        Ok(out)
    }
}
#[cfg(not(windows))]
pub fn interfaces() -> Result<Vec<NativeInterface>, String> {
    Err("Native Wi-Fi requiere Windows".into())
}
