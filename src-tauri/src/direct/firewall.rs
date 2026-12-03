//! Reviewed scope, consent, UAC, ownership checks and post-mutation policy inspection.
use base64::{engine::general_purpose::STANDARD, Engine};
use serde::{Deserialize, Serialize};
use std::net::SocketAddr;

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Scope {
    pub executable: String,
    pub address: String,
    pub port: u16,
    pub interface_alias: String,
    pub profile: String,
    pub subnet: String,
    pub edge_traversal: String,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Status {
    pub scope: Scope,
    pub status: String,
    pub owned_rules: Vec<serde_json::Value>,
    pub allow_rules: Vec<String>,
    pub blocking_rules: Vec<String>,
    pub candidate_rules: Vec<serde_json::Value>,
    pub other_executable_paths: Vec<String>,
    pub default_inbound: String,
    pub local_rules_allowed: String,
    pub plan_id: String,
}
fn script(
    executable: &str,
    address: &str,
    port: u16,
    action: &str,
    subnet: &str,
    interface: &str,
    owned: &[String],
) -> String {
    let request = serde_json::json!({
        "callerPid": std::process::id(),
        "executable": executable,
        "address": address,
        "port": port,
        "action": action,
        "subnet": subnet,
        "interfaceAlias": interface,
        "approvedNames": owned,
    });
    include_str!("firewall.ps1").replacen("__REQUEST__", &STANDARD.encode(request.to_string()), 1)
}
pub fn inspect(bound: Option<SocketAddr>) -> Result<Status, String> {
    let executable = std::env::current_exe()
        .map_err(|e| e.to_string())?
        .display()
        .to_string();
    inspect_executable(&executable, bound)
}
fn inspect_executable(executable: &str, bound: Option<SocketAddr>) -> Result<Status, String> {
    let address = bound.map(|b| b.ip().to_string()).unwrap_or_default();
    let code = script(
        executable,
        &address,
        bound.map(|b| b.port()).unwrap_or(0),
        "inspect",
        "",
        "",
        &[],
    );
    #[cfg(windows)]
    let output = super::network::powershell(&code)?;
    #[cfg(not(windows))]
    let output = {
        let _ = code;
        return Err("Windows only".into());
    };
    let mut status: Status = serde_json::from_str(&output).map_err(|e| e.to_string())?;
    status.plan_id = crate::files::digest(
        &serde_json::to_vec(&(&status.scope, &status.owned_rules)).map_err(|e| e.to_string())?,
    );
    Ok(status)
}
pub fn mutate(
    bound: Option<SocketAddr>,
    consent: bool,
    plan_id: &str,
    remove: bool,
) -> Result<Status, String> {
    if !consent {
        return Err("Network permission requires explicit consent".into());
    }
    let before = inspect(bound)?;
    if before.plan_id != plan_id {
        return Err("Network scope changed; review again".into());
    }
    if !remove && matches!(before.status.as_str(), "allowed" | "defaultAllow") {
        return Ok(before);
    }
    if !remove && (before.scope.profile != "Private" || before.scope.port == 0) {
        return Err("Start Direct on a Private network first".into());
    }
    if !remove && !matches!(before.status.as_str(), "permissionRequired" | "unknown") {
        return Err("Review existing firewall policy".into());
    }
    let owned = before
        .owned_rules
        .iter()
        .filter_map(|r| r["name"].as_str().map(str::to_string))
        .collect::<Vec<_>>();
    if remove && owned.is_empty() {
        return Ok(before);
    }
    let code = script(
        &before.scope.executable,
        &before.scope.address,
        before.scope.port,
        if remove { "remove" } else { "apply" },
        &before.scope.subnet,
        &before.scope.interface_alias,
        &owned,
    );
    #[cfg(windows)]
    {
        let wrapper = include_str!("firewall-elevate.ps1")
            .replace(
                "__SHELL__",
                &STANDARD.encode(
                    super::network::powershell_path()
                        .to_string_lossy()
                        .as_bytes(),
                ),
            )
            .replace("__SCRIPT__", &STANDARD.encode(code));
        super::network::powershell(&wrapper)?;
    }
    #[cfg(not(windows))]
    {
        let _ = code;
        return Err("Windows only".into());
    }
    let after = inspect(bound)?;
    if remove {
        if !after.owned_rules.is_empty() {
            return Err("Removal not verified".into());
        }
    } else if !matches!(after.status.as_str(), "allowed" | "defaultAllow") {
        return Err("Permission is not effective; inspect Windows policy".into());
    }
    Ok(after)
}
pub fn uninstall_prompt() -> Result<(), String> {
    let status = inspect(None)?;
    if status.owned_rules.is_empty() {
        return Ok(());
    }
    #[cfg(windows)]
    {
        let scope = serde_json::to_string_pretty(&status.owned_rules).map_err(|e| e.to_string())?;
        let scope = STANDARD.encode(scope);
        let prompt=format!("Add-Type -AssemblyName System.Windows.Forms;$scope=[Text.Encoding]::UTF8.GetString([Convert]::FromBase64String('{}'));$answer=[Windows.Forms.MessageBox]::Show(('Eliminar solo permisos propios de WinDrop / Remove only WinDrop-owned permissions?'+[Environment]::NewLine+$scope),'WinDrop',[Windows.Forms.MessageBoxButtons]::YesNo,[Windows.Forms.MessageBoxIcon]::Question,[Windows.Forms.MessageBoxDefaultButton]::Button2);if($answer -eq 'Yes'){{'approved'}}",scope);
        if super::network::powershell(&prompt)?.trim() == "approved" {
            mutate(None, true, &status.plan_id, true)?;
        }
    }
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn no_consent_never_inspects_or_elevates() {
        assert!(mutate(None, false, "", false).is_err());
        assert!(mutate(None, false, "", true).is_err());
    }
    #[test]
    fn literals_cannot_inject_powershell() {
        let path = "C:\\A'’__REQUEST__\\windrop.exe";
        let result = script(path, "192.168.1.2", 29876, "inspect", "", "", &[]);
        let data = result
            .split("FromBase64String('")
            .nth(1)
            .unwrap()
            .split('\'')
            .next()
            .unwrap();
        let request: serde_json::Value =
            serde_json::from_slice(&STANDARD.decode(data).unwrap()).unwrap();
        assert_eq!(request["executable"], path);
        assert!(!result.contains(path));
    }
}
