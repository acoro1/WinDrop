//! Explicitly feature-gated loopback integration fixture; never part of distribution.
use std::io::{self, BufRead, Write};
use windrop_lib::{direct::DirectTransport, transport::TransferTransport};
fn main() {
    let runtime = tokio::runtime::Runtime::new().unwrap();
    let _entered = runtime.enter();
    let folder = tempfile::tempdir().unwrap();
    let s = DirectTransport::new(folder.path().join("data"), folder.path().join("received"));
    if let Some(directory) = std::env::args_os().nth(1) {
        let directory = std::path::PathBuf::from(directory);
        let read = |file| std::fs::read(directory.join(file)).unwrap();
        let key = zeroize::Zeroizing::new(read("key.pem"));
        runtime
            .block_on(s.start_fixture_tls(&read("chain.pem"), &key, &read("ca.pem")))
            .unwrap();
    } else {
        runtime
            .block_on(s.start("127.0.0.1".into(), 0, true))
            .unwrap();
    }
    println!("{}", serde_json::to_string(&s.snapshot().unwrap()).unwrap());
    for line in io::stdin().lock().lines() {
        let input: serde_json::Value = serde_json::from_str(&line.unwrap()).unwrap();
        let result: Result<serde_json::Value, String> = (|| {
            match input["command"].as_str().unwrap_or("") {
                "pair" => s.pair(input["id"].as_str().unwrap(), true)?,
                "receive" => s.receive(
                    input["id"].as_str().unwrap(),
                    input["accept"].as_bool().unwrap_or(true),
                )?,
                "cancel" => s.cancel(input["id"].as_str().unwrap())?,
                "share" => s.share(
                    serde_json::from_value(input["paths"].clone()).map_err(|e| e.to_string())?,
                )?,
                "stop" => s.stop(),
                "status" => {}
                _ => return Err("Unknown fixture command".into()),
            }
            serde_json::to_value(s.snapshot()?).map_err(|e| e.to_string())
        })();
        println!("{}", serde_json::to_string(&result).unwrap());
        io::stdout().flush().unwrap();
        if input["command"] == "stop" {
            break;
        }
    }
    s.stop();
}
