//! Outbound, read-only subscriptions. Only the desktop host starts workers.
//! A manifest requests permissions. Only the separate user file grants them.
use agent_hud_core::{AgentHudCore, StandardEvent};
use serde::Deserialize;
use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
    sync::{mpsc, Arc},
    time::Duration,
};

#[derive(Deserialize)]
struct Manifest {
    name: String,
    #[serde(default)]
    permissions: Vec<String>,
    hooks: BTreeMap<String, Vec<Hook>>,
}

#[derive(Deserialize)]
struct Hook {
    #[serde(flatten)]
    target: Target,
    timeout: Option<u64>,
}

#[derive(Deserialize)]
#[serde(tag = "type", rename_all = "lowercase")]
enum Target {
    Command { command: PathBuf },
    Http { url: String },
}

fn matches_event(pattern: &str, event: &str) -> bool {
    match pattern.strip_suffix('*') {
        Some(prefix) => event.starts_with(prefix),
        None => pattern == event,
    }
}

fn endpoint(url: &str) -> Option<reqwest::Url> {
    let url = reqwest::Url::parse(url).ok()?;
    let host = url.host_str()?;
    let local = host == "localhost"
        || host
            .trim_matches(['[', ']'])
            .parse::<std::net::IpAddr>()
            .is_ok_and(|i| i.is_loopback());
    (url.scheme() == "https" || url.scheme() == "http" && local).then_some(url)
}

impl Hook {
    fn send(&self, folder: &Path, body: &[u8]) -> bool {
        let timeout = Duration::from_secs(self.timeout.unwrap_or(5).clamp(1, 60));
        match &self.target {
            Target::Command { command } => {
                if command.is_absolute() {
                    return false;
                }
                let Ok(path) = folder.join(command).canonicalize() else {
                    return false;
                };
                if !path.starts_with(folder) || !path.is_file() {
                    return false;
                }
                crate::delivery::process::notify_plugin(&path, folder, body.to_vec(), timeout)
                    .unwrap_or(false)
            }
            Target::Http { url } => {
                let Some(url) = endpoint(url) else {
                    return false;
                };
                let Ok(client) = reqwest::blocking::Client::builder()
                    .redirect(reqwest::redirect::Policy::none())
                    .timeout(timeout)
                    .build()
                else {
                    return false;
                };
                client
                    .post(url)
                    .header("content-type", "application/json")
                    .body(body.to_vec())
                    .send()
                    .is_ok_and(|r| r.status().is_success())
            }
        }
    }
}

fn subscribe(
    root: &Path,
    name: &str,
    granted: &[String],
) -> Option<mpsc::SyncSender<Arc<StandardEvent>>> {
    if name.is_empty()
        || !name
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'-' | b'_'))
    {
        return None;
    }
    let folder = root.join(name).canonicalize().ok()?;
    if folder.parent() != Some(root) {
        return None;
    }
    let manifest: Manifest =
        serde_json::from_slice(&fs::read(folder.join("plugin.json")).ok()?).ok()?;
    if manifest.name != name
        || manifest
            .permissions
            .iter()
            .any(|p| p != "content" || !granted.contains(p))
    {
        return None;
    }
    let content = manifest.permissions.iter().any(|p| p == "content");
    let (tx, rx) = mpsc::sync_channel::<Arc<StandardEvent>>(256);
    std::thread::Builder::new()
        .name(format!("hook-{name}"))
        .spawn(move || {
            for event in rx {
                let Some(kind) = event.metadata()["type"].as_str() else {
                    continue;
                };
                let mut body = Vec::new();
                for (pattern, hooks) in &manifest.hooks {
                    if !matches_event(pattern, kind) {
                        continue;
                    }
                    if body.is_empty() {
                        body = if content {
                            event.with_content().to_string()
                        } else {
                            event.metadata().to_string()
                        }
                        .into_bytes();
                        body.push(b'\n');
                    }
                    for hook in hooks {
                        if !hook.send(&folder, &body) {
                            eprintln!("Agent HUD plugin {} failed for {kind}", manifest.name);
                        }
                    }
                }
            }
        })
        .ok()?;
    Some(tx)
}

/// Static integration capabilities. Whether a particular client is
/// installed, signed in or ready is a separate, live question.
fn capabilities() -> serde_json::Value {
    use serde_json::json;
    let agents = agent_hud_core::ALL
        .iter()
        .map(|agent| {
            let permission = agent.hooks.and_then(|hooks| hooks.permission.as_ref());
            json!({
                "id":agent.id,"name":agent.name,
                "sessions":agent.sessions.is_some(),
                "observer":agent.observer.is_some(),
                "completion_hook":agent.hooks.is_some_and(|h|h.completion.is_some()),
                "attention_hook":agent.hooks.is_some_and(|h|h.attention),
                "permission_hook":permission.is_some(),
                "plan_hook":permission.is_some_and(|p|p.plans),
                "reply":agent.replies.is_some(),
                "receive_messages":crate::delivery::Provider::parse(agent.id).is_some()
            })
        })
        .collect::<Vec<_>>();
    json!({"version":1,"events":StandardEvent::types().collect::<Vec<_>>(),"agents":agents})
}

pub fn install(core: &mut AgentHudCore, home: &Path) {
    let base = home.join(".agent-hud");
    let table = capabilities();
    let path = base.join("capabilities.json");
    if fs::read(&path)
        .ok()
        .and_then(|v| serde_json::from_slice::<serde_json::Value>(&v).ok())
        .as_ref()
        != Some(&table)
        && crate::delivery::atomic_json(&path, &table).is_err()
    {
        eprintln!("Agent HUD could not write plugin capabilities");
    }
    let Ok(bytes) = fs::read(base.join("enabled-plugins.json")) else {
        return;
    };
    let Ok(grants) = serde_json::from_slice::<BTreeMap<String, Vec<String>>>(&bytes) else {
        return;
    };
    let Ok(root) = base.join("plugins").canonicalize() else {
        return;
    };
    let workers = grants
        .into_iter()
        .filter_map(|(name, permissions)| subscribe(&root, &name, &permissions))
        .collect::<Vec<_>>();
    if workers.is_empty() {
        return;
    }
    let observer = crate::delivery::events::Observer::install(move |event| {
        let event = Arc::new(event);
        for worker in &workers {
            if worker.try_send(event.clone()).is_err() {
                eprintln!("Agent HUD plugin queue unavailable");
            }
        }
    });
    core.on_standard_event(move |event| observer.publish(event));
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{json, Value};

    #[test]
    fn capability_table_comes_from_the_current_agent_descriptors() {
        let table = capabilities();
        let agents = table["agents"].as_array().unwrap();
        assert_eq!(agents.len(), agent_hud_core::ALL.len());
        let agent = |id: &str| agents.iter().find(|a| a["id"] == id).unwrap();
        assert_eq!(agent("kimi")["permission_hook"], false);
        assert_eq!(agent("claude")["permission_hook"], true);
        assert_eq!(agent("codex")["receive_messages"], true);
        assert!(table["events"]
            .as_array()
            .unwrap()
            .contains(&json!("session.context.compacted")));
    }

    #[test]
    fn webhook_posts_one_json_document() {
        use std::io::{BufRead, BufReader, Read, Write};
        use std::net::TcpListener;
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let hook:Hook=serde_json::from_value(json!({"type":"http","url":format!("http://{}/hook",listener.local_addr().unwrap()),"timeout":3})).unwrap();
        let body = br#"{"type":"quota.low"}"#;
        let server = std::thread::spawn(move || {
            let (mut socket, _) = listener.accept().unwrap();
            socket
                .set_read_timeout(Some(Duration::from_secs(3)))
                .unwrap();
            let mut reader = BufReader::new(&socket);
            let mut headers = String::new();
            while !headers.ends_with("\r\n\r\n") {
                assert!(reader.read_line(&mut headers).unwrap() > 0);
            }
            assert!(headers.starts_with("POST /hook "));
            assert!(headers
                .to_ascii_lowercase()
                .contains("content-type: application/json"));
            let mut received = vec![0; body.len()];
            reader.read_exact(&mut received).unwrap();
            assert_eq!(received, body);
            socket
                .write_all(b"HTTP/1.1 204 No Content\r\nConnection: close\r\n\r\n")
                .unwrap();
        });
        assert!(hook.send(Path::new("."), body));
        server.join().unwrap();
    }

    #[test]
    fn only_loopback_allows_plain_http() {
        assert!(endpoint("https://example.com/events").is_some());
        for url in [
            "http://localhost:9876/",
            "http://127.0.0.1/",
            "http://[::1]/",
        ] {
            assert!(endpoint(url).is_some());
        }
        for url in [
            "file:///tmp/a",
            "http://localhost.example.com",
            "http://localhost@example.com",
            "http://192.168.1.1",
        ] {
            assert!(endpoint(url).is_none());
        }
    }

    #[test]
    fn a_manifest_cannot_grant_itself_content() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().canonicalize().unwrap();
        fs::create_dir(root.join("demo")).unwrap();
        fs::write(
            root.join("demo/plugin.json"),
            json!({"name":"demo","permissions":["content"],"hooks":{}}).to_string(),
        )
        .unwrap();
        assert!(subscribe(&root, "demo", &[]).is_none());
        assert!(subscribe(&root, "demo", &["content".into()]).is_some());
        assert!(subscribe(&root, "../demo", &[]).is_none());
    }

    #[cfg(unix)]
    fn script(folder: &Path, code: &str) -> PathBuf {
        use std::os::unix::fs::PermissionsExt;
        let file = folder.join("hook.sh");
        fs::write(&file, format!("#!/bin/sh\n{code}\n")).unwrap();
        fs::set_permissions(&file, fs::Permissions::from_mode(0o700)).unwrap();
        file
    }

    #[cfg(unix)]
    #[test]
    fn timeout_includes_a_blocked_stdin_writer() {
        let dir = tempfile::tempdir().unwrap();
        let path = script(dir.path(), "exec /bin/sleep 10");
        let start = std::time::Instant::now();
        assert!(!crate::delivery::process::notify_plugin(
            &path,
            dir.path(),
            vec![0; 2_000_000],
            Duration::from_millis(100)
        )
        .unwrap());
        assert!(start.elapsed() < Duration::from_secs(3));
    }

    #[cfg(unix)]
    #[test]
    fn two_turns_in_one_read_reach_commands_in_order_once_with_only_granted_content() {
        let dir = tempfile::tempdir().unwrap();
        let home = dir.path();
        let base = home.join(".agent-hud");
        for (name, permissions) in [("meta", json!([])), ("full", json!(["content"]))] {
            let folder = base.join("plugins").join(name);
            fs::create_dir_all(&folder).unwrap();
            script(&folder, "/bin/cat >> events.jsonl");
            fs::write(
                folder.join("plugin.json"),
                json!({"name":name,"permissions":permissions,
                "hooks":{"session.turn.*":[{"type":"command","command":"./hook.sh"}]}})
                .to_string(),
            )
            .unwrap();
        }
        fs::write(
            base.join("enabled-plugins.json"),
            r#"{"meta":[],"full":["content"]}"#,
        )
        .unwrap();
        let root = home.join(".claude/projects");
        fs::create_dir_all(root.join("p")).unwrap();
        let mut core = AgentHudCore::new(
            vec![agent_hud_core::SourceRoot {
                path: root.clone(),
                provider: "claude",
            }],
            home.join("app"),
        );
        install(&mut core, home);
        std::thread::sleep(Duration::from_millis(10));
        let id = "11111111-2222-3333-4444-cccccccccccc";
        let mut lines = String::new();
        let now = chrono::Utc::now().timestamp_millis();
        for i in 0..2 {
            let time = |n| {
                chrono::DateTime::from_timestamp_millis(now - 6 + i * 2 + n)
                    .unwrap()
                    .to_rfc3339()
            };
            for line in [
                json!({"sessionId":id,"timestamp":time(0),"type":"user","uuid":format!("u{i}"),"promptId":format!("p{i}"),"message":{"role":"user","content":format!("secret {i}")}}),
                json!({"sessionId":id,"timestamp":time(1),"type":"assistant","uuid":format!("a{i}"),"message":{"role":"assistant","id":format!("m{i}"),"model":"claude-opus-4-5","stop_reason":"end_turn","content":[{"type":"text","text":format!("answer {i}")}],"usage":{"input_tokens":10,"output_tokens":20}}}),
            ] {
                lines.push_str(&format!("{line}\n"));
            }
        }
        fs::write(root.join(format!("p/{id}.jsonl")), lines).unwrap();
        for _ in 0..2 {
            core.request("snapshot", json!({})).unwrap();
        }
        drop(core);
        let read = |name: &str| {
            fs::read_to_string(base.join(format!("plugins/{name}/events.jsonl")))
                .unwrap_or_default()
        };
        for _ in 0..200 {
            if read("full").lines().count() >= 4 && read("meta").lines().count() >= 4 {
                break;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        let events = |name: &str| {
            read(name)
                .lines()
                .map(|s| serde_json::from_str::<Value>(s).unwrap())
                .collect::<Vec<_>>()
        };
        let full = events("full");
        let meta = events("meta");
        assert_eq!(full.len(), 4, "{full:#?}");
        assert_eq!(meta.len(), 4);
        for i in 0..2 {
            assert_eq!(full[i * 2]["prompt"], format!("secret {i}"));
            assert_eq!(full[i * 2 + 1]["message"], format!("answer {i}"));
            assert_eq!(full[i * 2 + 1]["usage"]["input_tokens"], 10);
            assert_eq!(full[i * 2 + 1]["usage"]["output_tokens"], 20);
        }
        for (a, b) in full.iter().zip(&meta) {
            assert_eq!(a["event_id"], b["event_id"]);
            assert!(b.get("message").is_none() && b.get("prompt").is_none());
        }
    }
}
