//! Reviewed scope, consent, UAC, ownership checks and post-mutation policy inspection.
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
fn quote(value: &str) -> String {
    value.replace('\'', "''")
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
    include_str!("firewall.ps1")
        .replace("__CALLER_PID__", &std::process::id().to_string())
        .replace("__EXE__", &quote(executable))
        .replace("__ADDRESS__", &quote(address))
        .replace("__PORT__", &port.to_string())
        .replace("__ACTION__", action)
        .replace("__SUBNET__", &quote(subnet))
        .replace("__INTERFACE__", &quote(interface))
        .replace(
            "__APPROVED__",
            &owned
                .iter()
                .map(|n| format!("'{}'", quote(n)))
                .collect::<Vec<_>>()
                .join(","),
        )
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
    if !remove && before.status == "allowed" {
        return Ok(before);
    }
    if !remove && (before.scope.profile != "Private" || before.scope.port == 0) {
        return Err("Start Direct on a Private network first".into());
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
        let wrapper=format!("$script='{}';$encoded=[Convert]::ToBase64String([Text.Encoding]::Unicode.GetBytes($script));$p=Start-Process -FilePath '{}' -WindowStyle Hidden -Verb RunAs -ArgumentList @('-NoProfile','-NonInteractive','-EncodedCommand',$encoded) -Wait -PassThru;if($p.ExitCode -ne 0){{throw 'Windows did not apply the reviewed network permission'}}",quote(&code),quote(&super::network::powershell_path().display().to_string()));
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
    } else if after.status != "allowed" {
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
        let prompt=format!("Add-Type -AssemblyName System.Windows.Forms;$answer=[Windows.Forms.MessageBox]::Show('Eliminar solo permisos propios de WinDrop / Remove only WinDrop-owned permissions?`n{}','WinDrop',[Windows.Forms.MessageBoxButtons]::YesNo);if($answer -eq 'Yes'){{'approved'}}",quote(&scope));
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
        let result = script(
            "C:\\A'B\\windrop.exe",
            "192.168.1.2",
            29876,
            "inspect",
            "",
            "",
            &[],
        );
        assert!(result.contains("C:\\A''B\\windrop.exe"));
        assert!(!result.contains("__EXE__"));
    }
}
