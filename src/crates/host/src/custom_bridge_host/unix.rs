use super::*;
pub(super) fn install(_data: &Path, executable: &Path, allowed_ids: &[String]) {
    let Ok(home) = agent_hud_runtime::home_directory() else {
        return;
    };
    for folder in crate::inspect::host_folders(&home) {
        if let Err(error) = reconcile(&folder, executable, allowed_ids) {
            eprintln!("Agent HUD custom bridge host manifest: {error}");
        }
    }
}
pub(super) fn run_relay(data: &Path) -> i32 {
    use agent_hud_runtime::hooks::custom_bridge::{socket_path, LINE_LIMIT};
    use std::{
        io::{BufRead, BufReader, Read},
        net::Shutdown,
        os::unix::net::UnixStream,
        sync::{Arc, Mutex, PoisonError},
    };

    fn write_native_frame(stdout: &Mutex<io::Stdout>, bytes: &[u8]) -> io::Result<()> {
        if bytes.len() > LINE_LIMIT {
            return Ok(());
        }
        let mut out = stdout.lock().unwrap_or_else(PoisonError::into_inner);
        out.write_all(&(bytes.len() as u32).to_ne_bytes())?;
        out.write_all(bytes)?;
        out.flush()
    }

    let stdout = Arc::new(Mutex::new(io::stdout()));
    let sock = match UnixStream::connect(socket_path(data)) {
        Ok(stream) => stream,
        Err(_) => {
            let err = serde_json::to_vec(
                &json!({"type":"hello_ack","ok":false,"error":"Agent HUD is not running"}),
            )
            .unwrap_or_default();
            let _ = write_native_frame(&stdout, &err);
            return 0;
        }
    };
    let Ok(sock_read) = sock.try_clone() else {
        return 0;
    };
    let mut sock_write = sock;

    // Socket -> Chrome stdout thread
    let stdout_reader = Arc::clone(&stdout);
    let reader_handle = std::thread::Builder::new()
        .name("agenthud-nm-reader".into())
        .spawn(move || {
            let mut reader = BufReader::new(sock_read);
            let mut line = String::new();
            loop {
                line.clear();
                match reader.read_line(&mut line) {
                    Ok(0) | Err(_) => break,
                    Ok(_) => {
                        let trimmed = line.trim();
                        if trimmed.is_empty() {
                            continue;
                        }
                        if write_native_frame(&stdout_reader, trimmed.as_bytes()).is_err() {
                            break;
                        }
                    }
                }
            }
        })
        .ok();

    // Chrome stdin -> Socket loop
    let mut stdin = io::stdin().lock();
    loop {
        let mut len_buf = [0u8; 4];
        if stdin.read_exact(&mut len_buf).is_err() {
            break;
        }
        let len = u32::from_ne_bytes(len_buf) as usize;
        if len == 0 || len > LINE_LIMIT {
            break;
        }
        let mut body = vec![0u8; len];
        if stdin.read_exact(&mut body).is_err() {
            break;
        }
        // Normalize to single-line JSON so embedded newlines cannot break NDJSON framing.
        let Ok(value) = serde_json::from_slice::<Value>(&body) else {
            continue;
        };
        let Ok(mut line) = serde_json::to_vec(&value) else {
            continue;
        };
        line.push(b'\n');
        if sock_write.write_all(&line).is_err() || sock_write.flush().is_err() {
            break;
        }
    }

    let _ = sock_write.shutdown(Shutdown::Both);
    if let Some(handle) = reader_handle {
        let _ = handle.join();
    }
    0
}
