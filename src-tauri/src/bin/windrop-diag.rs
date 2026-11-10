//! Radio CLI. Only --capture-monitor explicitly requests a WLAN mode change.
fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let result = match args.first().map(String::as_str) {
        None => windrop_lib::diagnostic_report(),
        Some("--npcap") => windrop_lib::npcap::interfaces()
            .and_then(|x| serde_json::to_value(x).map_err(|e| e.to_string())),
        Some("--capture") if args.len() == 2 => windrop_lib::npcap::capture_passive(
            args[1].clone(),
            &std::sync::atomic::AtomicBool::new(false),
        )
        .and_then(|x| serde_json::to_value(x).map_err(|e| e.to_string())),
        Some("--capture-monitor") if args.len() == 2 => windrop_lib::npcap::capture_monitor(
            args[1].clone(),
            &std::sync::atomic::AtomicBool::new(false),
        )
        .and_then(|x| serde_json::to_value(x).map_err(|e| e.to_string())),
        _ => Err("Uso: windrop-diag [--npcap | --capture <interfaz> | --capture-monitor <interfaz> (puede desconectar Wi-Fi)]".into()),
    };
    match result {
        Ok(value) => println!("{}", serde_json::to_string_pretty(&value).unwrap()),
        Err(error) => {
            eprintln!("{error}");
            std::process::exit(1);
        }
    }
}
