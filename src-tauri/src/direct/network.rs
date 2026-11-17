//! Read-only adapter inspection; the only mutation is a separate consent-gated UAC helper.
use serde::{Deserialize, Serialize};
use std::net::Ipv4Addr;

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Interface {
    pub address: String,
    pub name: String,
    pub description: String,
    pub physical: bool,
    pub kind: String,
    pub private: bool,
    pub default_route: bool,
    pub network_id: String,
    #[serde(default)]
    pub recommended: bool,
}
fn eligible(i: &Interface) -> bool {
    let description = format!("{} {}", i.name, i.description).to_lowercase();
    i.physical
        && i.private
        && i.address
            .parse::<Ipv4Addr>()
            .is_ok_and(|ip| ip.is_private())
        && ![
            "virtual",
            "vpn",
            "tunnel",
            "tap-",
            "tun-",
            "wireguard",
            "tailscale",
            "zerotier",
            "bluetooth",
            "loopback",
        ]
        .iter()
        .any(|word| description.contains(word))
}
pub fn rank(mut items: Vec<Interface>) -> Vec<Interface> {
    for item in &mut items {
        item.recommended = false;
    }
    items.sort_by_key(|i| {
        (
            !eligible(i),
            !i.default_route,
            i.name.clone(),
            i.address.clone(),
        )
    });
    if let Some(first) = items.first_mut().filter(|i| eligible(i)) {
        first.recommended = true;
    }
    items
}
#[cfg(windows)]
fn powershell(script: &str) -> Result<String, String> {
    use std::os::windows::process::CommandExt;
    let output = std::process::Command::new(powershell_path())
        .creation_flags(0x08000000)
        .args([
            "-NoLogo",
            "-NoProfile",
            "-NonInteractive",
            "-Command",
            script,
        ])
        .output()
        .map_err(|e| e.to_string())?;
    if !output.status.success() {
        return Err(String::from_utf8_lossy(&output.stderr).trim().to_owned());
    }
    Ok(String::from_utf8_lossy(&output.stdout)
        .trim_start_matches('\u{feff}')
        .trim()
        .to_owned())
}
#[cfg(windows)]
fn powershell_path() -> std::path::PathBuf {
    std::path::PathBuf::from(std::env::var_os("SystemRoot").unwrap_or_else(|| "C:\\Windows".into()))
        .join("System32/WindowsPowerShell/v1.0/powershell.exe")
}
pub fn interfaces() -> Result<Vec<Interface>, String> {
    #[cfg(windows)]
    {
        let output = powershell(&format!(
            "[Console]::OutputEncoding=[Text.UTF8Encoding]::new(); {}",
            include_str!("network.ps1")
        ))?;
        let mut items: Vec<Interface> = serde_json::from_str(&output).map_err(|e| e.to_string())?;
        // Preserve manual diagnostic interfaces, including loopback. Never recommend them.
        for iface in if_addrs::get_if_addrs().map_err(|e| e.to_string())? {
            if let if_addrs::IfAddr::V4(v) = iface.addr {
                if (v.ip.is_private() || v.ip.is_loopback() || v.ip.is_link_local())
                    && !items.iter().any(|i| i.address == v.ip.to_string())
                {
                    items.push(Interface {
                        address: v.ip.to_string(),
                        name: iface.name.clone(),
                        description: iface.name,
                        physical: false,
                        kind: "manual".into(),
                        private: false,
                        default_route: false,
                        network_id: String::new(),
                        recommended: false,
                    });
                }
            }
        }
        Ok(rank(items))
    }
    #[cfg(not(windows))]
    {
        Ok(Vec::new())
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FirewallStatus {
    executable: String,
    inspection: String,
}
pub fn firewall_status() -> Result<FirewallStatus, String> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    #[cfg(windows)]
    let inspection = powershell(&format!("$ErrorActionPreference='Stop'; @(Get-NetFirewallApplicationFilter -PolicyStore ActiveStore | Where-Object Program -eq '{}' | Get-NetFirewallRule | Select-Object DisplayName,Enabled,Direction,Action,Profile) | ConvertTo-Json -Compress", exe.display().to_string().replace('\'', "''")))?;
    #[cfg(not(windows))]
    let inspection = String::new();
    Ok(FirewallStatus {
        executable: exe.display().to_string(),
        inspection,
    })
}
pub fn authorize(address: Ipv4Addr, port: u16, consent: bool) -> Result<(), String> {
    if !consent {
        return Err("Network permission requires explicit consent".into());
    }
    #[cfg(windows)]
    {
        let exe = std::env::current_exe().map_err(|e| e.to_string())?;
        // Fixed embedded code: never elevate a script from a user-writable file.
        let script = include_str!("permission.ps1")
            .replace("__EXE__", &exe.display().to_string().replace('\'', "''"))
            .replace("__ADDRESS__", &address.to_string())
            .replace("__PORT__", &port.to_string());
        let wrapper = format!("$script='{}'; $encoded=[Convert]::ToBase64String([Text.Encoding]::Unicode.GetBytes($script)); $p=Start-Process -FilePath '{}' -WindowStyle Hidden -Verb RunAs -ArgumentList @('-NoProfile','-NonInteractive','-EncodedCommand',$encoded) -Wait -PassThru; if($p.ExitCode -ne 0){{throw 'Network permission was not applied. Review the Private network and administrator policy.'}}", script.replace('\'', "''"), powershell_path().display());
        powershell(&wrapper).map(|_| ())
    }
    #[cfg(not(windows))]
    {
        let _ = (address, port);
        Err("Windows only".into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn adapter(name: &str, physical: bool, address: &str) -> Interface {
        Interface {
            name: name.into(),
            description: name.into(),
            physical,
            address: address.into(),
            kind: "ethernet".into(),
            private: true,
            default_route: true,
            network_id: "test".into(),
            recommended: false,
        }
    }
    #[test]
    fn excludes_virtual_vpn_loopback_and_public_profiles() {
        let mut public = adapter("Wi-Fi", true, "192.168.1.2");
        public.private = false;
        let items = rank(vec![
            adapter("VirtualBox Ethernet", false, "192.168.56.1"),
            adapter("VPN", true, "10.0.0.2"),
            adapter("Loopback", true, "127.0.0.1"),
            public,
            adapter("Ethernet", true, "192.168.1.3"),
        ]);
        assert_eq!(
            items.iter().find(|i| i.recommended).unwrap().address,
            "192.168.1.3"
        );
        assert_eq!(items.iter().filter(|i| i.recommended).count(), 1);
    }
    #[test]
    fn changes_from_wifi_to_ethernet_and_handles_no_candidate() {
        assert_eq!(
            rank(vec![adapter("Wi-Fi", true, "192.168.1.2")])[0].name,
            "Wi-Fi"
        );
        assert_eq!(
            rank(vec![adapter("Ethernet", true, "192.168.2.2")])[0].address,
            "192.168.2.2"
        );
        assert!(!rank(vec![adapter("VPN", false, "10.0.0.1")])[0].recommended);
        assert!(authorize(Ipv4Addr::LOCALHOST, 29876, false).is_err());
    }
}
