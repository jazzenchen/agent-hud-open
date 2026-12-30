//! Unified built-in Chrome Native Messaging Host (`app.agenthud.bridge`) for
//! custom browser agent extensions (Muse, ChatGPT, Gemini, and user-allowed
//! third-party extensions).
//!
//! Registers `<Chromium>/NativeMessagingHosts/app.agenthud.bridge.json` pointing
//! to the Agent HUD executable itself, and provides a full-duplex stdio <->
//! `<data_dir>/custom-bridge.sock` NDJSON relay in `cli::entry`.
use serde_json::{json, Value};
use std::{
    collections::BTreeSet,
    fs,
    io::{self, ErrorKind, Write},
    path::{Path, PathBuf},
};

/// Native Messaging host name requested by browser extensions.
pub(crate) const NAME: &str = "app.agenthud.bridge";

/// Deterministic Chrome Extension IDs for the official Agent HUD browser
/// extensions (fixed by their RSA-2048 public keys in `manifest.json`).
pub(crate) const OFFICIAL_EXTENSION_IDS: &[&str] = &[
    // Muse (custom-muse)
    "fhbefaecagbbaejnpobgiclkadmmmcfa",
    // ChatGPT (custom-chatgpt)
    "gmhcfccihngfkpdeacamkohmhlffgjpc",
    // Google Gemini (custom-gemini)
    "ghdejplmhbcoealepahhhciofmoohpna",
];

/// Validates a Chrome Extension ID (32 lowercase ASCII letters in `a..=p`).
pub(crate) fn valid_extension_id(id: &str) -> bool {
    id.len() == 32 && id.bytes().all(|b| (b'a'..=b'p').contains(&b))
}

fn origins_path(data: &Path) -> PathBuf {
    data.join("custom-bridge-origins.json")
}

/// User-added extension IDs persisted in `<data_dir>/custom-bridge-origins.json`.
pub(crate) fn user_extension_ids(data: &Path) -> Vec<String> {
    let Ok(bytes) = fs::read(origins_path(data)) else {
        return Vec::new();
    };
    let Ok(list) = serde_json::from_slice::<Vec<String>>(&bytes) else {
        return Vec::new();
    };
    list.into_iter()
        .map(|s| s.trim().to_ascii_lowercase())
        .filter(|s| valid_extension_id(s) && !OFFICIAL_EXTENSION_IDS.contains(&s.as_str()))
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect()
}

/// All allowed extension IDs: official IDs plus user-added IDs.
pub(crate) fn all_allowed_extension_ids(data: &Path) -> Vec<String> {
    let mut ids: Vec<String> = OFFICIAL_EXTENSION_IDS
        .iter()
        .map(|s| (*s).to_owned())
        .collect();
    for id in user_extension_ids(data) {
        if !ids.contains(&id) {
            ids.push(id);
        }
    }
    ids
}

/// Persists a user-added extension ID and immediately reconciles Chrome's
/// `app.agenthud.bridge.json` manifest across installed Chromium browsers.
pub(crate) fn allow_extension_id(data: &Path, raw: &str) -> Result<Vec<String>, String> {
    let id = raw.trim().to_ascii_lowercase();
    if !valid_extension_id(&id) {
        return Err("Expected a 32-character Chrome extension ID (letters a-p)".into());
    }
    let mut ids: BTreeSet<String> = user_extension_ids(data).into_iter().collect();
    if !OFFICIAL_EXTENSION_IDS.contains(&id.as_str()) {
        ids.insert(id);
    }
    let list: Vec<String> = ids.into_iter().collect();
    agent_hud_runtime::delivery::atomic_json(&origins_path(data), &list)
        .map_err(|e| e.to_string())?;
    reconcile_all(data);
    Ok(list)
}

/// Removes a user-added extension ID and immediately reconciles Chrome's
/// `app.agenthud.bridge.json` manifest.
pub(crate) fn remove_extension_id(data: &Path, raw: &str) -> Result<Vec<String>, String> {
    let id = raw.trim().to_ascii_lowercase();
    if !valid_extension_id(&id) {
        return Err("Invalid Chrome extension ID".into());
    }
    let mut ids: BTreeSet<String> = user_extension_ids(data).into_iter().collect();
    ids.remove(&id);
    let list: Vec<String> = ids.into_iter().collect();
    agent_hud_runtime::delivery::atomic_json(&origins_path(data), &list)
        .map_err(|e| e.to_string())?;
    reconcile_all(data);
    Ok(list)
}

fn manifest(executable: &Path, allowed_ids: &[String]) -> Value {
    json!({
        "name": NAME,
        "description": "Agent HUD: bidirectional bridge for custom browser agent extensions",
        "path": executable,
        "type": "stdio",
        "allowed_origins": allowed_ids
            .iter()
            .map(|id| format!("chrome-extension://{id}/"))
            .collect::<Vec<_>>(),
    })
}

/// Reconciles `app.agenthud.bridge.json` in every installed Chromium browser's
/// `NativeMessagingHosts` directory (macOS/Linux) or in `<data_dir>` + HKCU
/// registry keys (Windows). Skipped under `cfg!(test)` so unit tests never
/// touch the user's real browser directories or registry.
pub(crate) fn reconcile_all(data: &Path) {
    if cfg!(test) {
        return;
    }
    let Ok(executable) = agent_hud_runtime::launched_executable() else {
        return;
    };
    let allowed_ids = all_allowed_extension_ids(data);
    #[cfg(target_os = "windows")]
    {
        if let Err(error) = reconcile(data, &executable, &allowed_ids) {
            eprintln!("Agent HUD custom bridge host manifest: {error}");
            return;
        }
        let manifest_path = data.join(format!("{NAME}.json"));
        if let Some(path_str) = manifest_path.to_str() {
            register_windows_registry(path_str);
        }
        return;
    }
    #[cfg(not(target_os = "windows"))]
    {
        let Ok(home) = agent_hud_runtime::home_directory() else {
            return;
        };
        for folder in crate::inspect::host_folders(&home) {
            if let Err(error) = reconcile(&folder, &executable, &allowed_ids) {
                eprintln!("Agent HUD custom bridge host manifest: {error}");
            }
        }
    }
}

#[cfg(target_os = "windows")]
const WINDOWS_BROWSER_HOST_KEYS: &[&str] = &[
    "Software\\Google\\Chrome\\NativeMessagingHosts\\app.agenthud.bridge",
    "Software\\Microsoft\\Edge\\NativeMessagingHosts\\app.agenthud.bridge",
    "Software\\BraveSoftware\\Brave-Browser\\NativeMessagingHosts\\app.agenthud.bridge",
    "Software\\Chromium\\NativeMessagingHosts\\app.agenthud.bridge",
];

#[cfg(target_os = "windows")]
fn register_windows_registry(manifest_path: &str) {
    use windows_registry::CURRENT_USER;
    for subkey in WINDOWS_BROWSER_HOST_KEYS {
        if let Ok(key) = CURRENT_USER.create(subkey) {
            if let Err(error) = key.set_string("", manifest_path) {
                eprintln!("Agent HUD custom bridge registry ({subkey}): {error}");
            }
        }
    }
}

fn reconcile(folder: &Path, executable: &Path, allowed_ids: &[String]) -> io::Result<()> {
    let file = folder.join(format!("{NAME}.json"));
    let desired = serde_json::to_vec_pretty(&manifest(executable, allowed_ids))?;
    match fs::symlink_metadata(&file) {
        Ok(meta) if meta.is_file() => {
            let existing = fs::read(&file)?;
            if existing == desired {
                return Ok(());
            }
            // Only replace manifests that belong to `app.agenthud.bridge`.
            let Ok(parsed) = serde_json::from_slice::<Value>(&existing) else {
                return Ok(());
            };
            if parsed["name"] != NAME {
                return Ok(());
            }
            let temporary = folder.join(format!(".{NAME}.{}.tmp", uuid::Uuid::new_v4()));
            let mut writer = fs::File::create_new(&temporary)?;
            let result = writer
                .write_all(&desired)
                .and_then(|()| fs::rename(&temporary, &file));
            if result.is_err() {
                let _ = fs::remove_file(temporary);
            }
            return result;
        }
        Err(e) if e.kind() == ErrorKind::NotFound => {}
        Err(e) => return Err(e),
        _ => return Ok(()),
    }
    fs::create_dir_all(folder)?;
    fs::File::create_new(file)?.write_all(&desired)
}

fn extract_chrome_extension_id(arg: &str) -> Option<&str> {
    let rest = arg.strip_prefix("chrome-extension://")?;
    let id = rest.trim_end_matches('/');
    valid_extension_id(id).then_some(id)
}

fn matches_bridge_invocation(arguments: &[String], allowed_ids: &[String]) -> bool {
    arguments.iter().skip(1).any(|arg| {
        arg == "--custom-bridge-relay"
            || extract_chrome_extension_id(arg)
                .is_some_and(|id| allowed_ids.iter().any(|allowed| allowed == id))
    })
}

/// Full-duplex Chrome Native Messaging relay: 4-byte native-endian length-prefixed
/// JSON on stdin/stdout <-> `<data_dir>/custom-bridge.sock` NDJSON.
/// Returns `None` if `arguments` do not match `app.agenthud.bridge` (allowing
/// `inspect::relay` to handle `app.agenthud.inspect`).
pub(crate) fn relay(arguments: &[String]) -> Option<i32> {
    let data = agent_hud_runtime::local_tools_directory().ok()?;
    let allowed_ids = all_allowed_extension_ids(&data);
    if !matches_bridge_invocation(arguments, &allowed_ids) {
        return None;
    }
    Some(run_relay(&data))
}

#[cfg(unix)]
fn run_relay(data: &Path) -> i32 {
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

#[cfg(windows)]
fn run_relay(data: &Path) -> i32 {
    agent_hud_runtime::hooks::custom_bridge::relay_stdio(data)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_and_matches_official_and_user_extension_ids() {
        for id in OFFICIAL_EXTENSION_IDS {
            assert!(valid_extension_id(id), "official id must be valid: {id}");
        }
        assert!(!valid_extension_id("too-short"));
        assert!(!valid_extension_id("zzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzz"));
        assert!(!valid_extension_id("AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA"));

        let dir = tempfile::tempdir().unwrap();
        let data = dir.path().join("data");
        fs::create_dir_all(&data).unwrap();
        let custom_id = "abcdefghijklmnopabcdefghijklmnop";
        assert!(valid_extension_id(custom_id));

        let args_official = vec![
            "Agent HUD".into(),
            format!("chrome-extension://{}/", OFFICIAL_EXTENSION_IDS[0]),
        ];
        let args_inspect = vec![
            "Agent HUD".into(),
            "chrome-extension://iihocfnohlhbepcckimekpoioandkpkl/".into(),
        ];
        let args_custom = vec![
            "Agent HUD".into(),
            format!("chrome-extension://{custom_id}/"),
        ];

        let allowed = all_allowed_extension_ids(&data);
        assert!(matches_bridge_invocation(&args_official, &allowed));
        assert!(!matches_bridge_invocation(&args_inspect, &allowed));
        assert!(!matches_bridge_invocation(&args_custom, &allowed));

        // Persist user-added extension ID
        let list = allow_extension_id(&data, custom_id).unwrap();
        assert_eq!(list, vec![custom_id.to_owned()]);
        let allowed = all_allowed_extension_ids(&data);
        assert!(matches_bridge_invocation(&args_custom, &allowed));

        // Reconcile manifest into a temp NativeMessagingHosts folder
        let hosts_dir = dir.path().join("NativeMessagingHosts");
        let exe = dir.path().join("Agent HUD");
        reconcile(&hosts_dir, &exe, &allowed).unwrap();
        let written: Value =
            serde_json::from_slice(&fs::read(hosts_dir.join(format!("{NAME}.json"))).unwrap())
                .unwrap();
        assert_eq!(written["name"], NAME);
        assert_eq!(written["path"], json!(exe));
        let origins = written["allowed_origins"].as_array().unwrap();
        assert!(origins
            .iter()
            .any(|o| o == &json!(format!("chrome-extension://{custom_id}/"))));

        // Remove user-added extension ID
        let list = remove_extension_id(&data, custom_id).unwrap();
        assert!(list.is_empty());
        assert!(!matches_bridge_invocation(
            &args_custom,
            &all_allowed_extension_ids(&data)
        ));
    }
}
