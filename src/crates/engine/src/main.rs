//! JSON-lines development transport; the desktop embeds the same Runtime directly.
use agent_hud_runtime::Runtime;
use serde_json::{json, Value};
use std::io::{self, BufRead, Write};

mod relay;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    if let Some(status) = agent_hud_runtime::hooks::entry(&std::env::args().collect::<Vec<_>>()) {
        std::process::exit(status);
    }
    // App-channel mode is a transport only. No Runtime, watcher, database or
    // provider job is created, even when the application is absent or tools off.
    if std::env::args().any(|arg| arg == "--app-channel") {
        return Ok(relay::run(&agent_hud_runtime::local_tools_directory()?)?);
    }
    let executable = std::env::current_exe().ok();
    let _ownership = agent_hud_runtime::claim_collector(false, executable.as_deref())?;
    let mut runtime = Runtime::new(None)?;
    let collection = runtime.collection_gate();
    let mut output = io::BufWriter::new(io::stdout().lock());
    for line in io::stdin().lock().lines() {
        let response = match serde_json::from_str::<Value>(&line?) {
            Ok(request) => {
                let id = request.get("id").cloned().unwrap_or(Value::Null);
                match request["method"].as_str() {
                    Some(method) => {
                        let params = request.get("params").cloned().unwrap_or(json!({}));
                        let _turn = Runtime::collection_turn(&collection, method, &params);
                        match runtime.request(method, params) {
                            Ok(result) => json!({"id":id,"result":result}),
                            Err(error) => {
                                json!({"id":id,"error":{"code":"operation_failed","message":error}})
                            }
                        }
                    }
                    None => {
                        json!({"id":id,"error":{"code":"invalid_request","message":"method must be a string"}})
                    }
                }
            }
            Err(_) => {
                json!({"id":null,"error":{"code":"parse_error","message":"Expected one JSON request per line"}})
            }
        };
        serde_json::to_writer(&mut output, &response)?;
        output.write_all(b"\n")?;
        output.flush()?;
    }
    Ok(())
}
