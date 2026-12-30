use super::*;
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct Capabilities {
    #[serde(default)]
    pub send: bool,
    #[serde(default)]
    pub start: bool,
    #[serde(default)]
    pub interrupt: bool,
    #[serde(default)]
    pub focus: bool,
    #[serde(default)]
    pub quota: bool,
    #[serde(default)]
    pub hud_call: bool,
    #[serde(default)]
    pub files: bool,
    #[serde(default)]
    pub downloads: bool,
}

impl Capabilities {
    pub fn supports(&self, action: &str) -> bool {
        match action {
            "send_message" => self.send,
            "start_session" => self.start,
            "interrupt" => self.interrupt,
            "focus" => self.focus,
            "sync_quota" => self.quota,
            _ => false,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct AgentInfo {
    pub agent_id: String,
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub icon: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub browser: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub extension_id: Option<String>,
    pub version: u32,
    pub capabilities: Capabilities,
    pub connected_at_ms: i64,
    pub last_seen_at_ms: i64,
}

/// UI-facing bridge status row returned by `native_request("custom_bridge", {"action":"status"})`.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct BridgeStatus {
    pub agent_id: String,
    pub name: String,
    pub icon: Option<String>,
    pub browser: Option<String>,
    pub extension_id: Option<String>,
    pub version: u32,
    pub capabilities: Capabilities,
    pub connected: bool,
    pub enabled: bool,
    pub last_seen_at: i64,
}

pub const MAX_ATTACHMENTS: usize = 4;
pub const MAX_ATTACHMENT_BYTES: usize = 600 * 1024;

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct BridgeAttachment {
    pub name: String,
    pub mime: String,
    pub base64: String,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct DownloadedFile {
    pub path: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mime: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kind: Option<String>,
}

/// Reads up to 4 local files (max 600 KiB total raw bytes) and base64-encodes
/// them for NDJSON transport over `custom-bridge`.
pub fn load_attachments(paths: &[String]) -> Result<Vec<BridgeAttachment>, String> {
    if paths.len() > MAX_ATTACHMENTS {
        return Err(format!(
            "Too many attachments ({}; maximum is {MAX_ATTACHMENTS})",
            paths.len()
        ));
    }
    let mut attachments = Vec::with_capacity(paths.len());
    let mut total_bytes: usize = 0;
    for raw in paths {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            return Err("Attachment path cannot be empty".into());
        }
        let path = Path::new(trimmed);
        let meta = std::fs::metadata(path)
            .map_err(|e| format!("Attachment '{trimmed}' is not readable: {e}"))?;
        if !meta.is_file() {
            return Err(format!("Attachment '{trimmed}' is not a regular file"));
        }
        let file_len = usize::try_from(meta.len()).unwrap_or(usize::MAX);
        if total_bytes.saturating_add(file_len) > MAX_ATTACHMENT_BYTES {
            return Err(format!(
                "Attachments exceed the {} KiB total size limit",
                MAX_ATTACHMENT_BYTES / 1024
            ));
        }
        let bytes = std::fs::read(path)
            .map_err(|e| format!("Failed to read attachment '{trimmed}': {e}"))?;
        total_bytes = total_bytes.saturating_add(bytes.len());
        if total_bytes > MAX_ATTACHMENT_BYTES {
            return Err(format!(
                "Attachments exceed the {} KiB total size limit",
                MAX_ATTACHMENT_BYTES / 1024
            ));
        }
        let name = path
            .file_name()
            .and_then(|s| s.to_str())
            .filter(|s| !s.is_empty())
            .unwrap_or("attachment")
            .to_owned();
        let mime = infer_mime(path).to_owned();
        let base64 = base64::engine::general_purpose::STANDARD.encode(&bytes);
        attachments.push(BridgeAttachment { name, mime, base64 });
    }
    Ok(attachments)
}

fn infer_mime(path: &Path) -> &'static str {
    match path
        .extension()
        .and_then(|e| e.to_str())
        .map(|s| s.to_ascii_lowercase())
        .as_deref()
    {
        Some("png") => "image/png",
        Some("jpg" | "jpeg") => "image/jpeg",
        Some("webp") => "image/webp",
        Some("gif") => "image/gif",
        Some("pdf") => "application/pdf",
        Some("txt") => "text/plain",
        Some("md") => "text/markdown",
        Some("json") => "application/json",
        Some("csv") => "text/csv",
        Some("html") => "text/html",
        Some("mp4") => "video/mp4",
        Some("webm") => "video/webm",
        _ => "application/octet-stream",
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct BridgeCommand {
    pub action: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub session_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub require_reply: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub timeout_ms: Option<u64>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub attachments: Vec<BridgeAttachment>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct CommandResult {
    pub id: String,
    pub ok: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub session_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reply: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub files: Vec<DownloadedFile>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct CommandRecord {
    pub id: String,
    pub agent_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub session_id: Option<String>,
    pub from: String,
    pub action: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
    pub require_reply: bool,
    pub created_at_ms: i64,
    pub updated_at_ms: i64,
    pub state: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reply: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub files: Vec<DownloadedFile>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct QuotaReport {
    pub agent_id: String,
    pub provider: String,
    pub quota: Value,
    pub received_at: i64,
}

pub(super) enum HelloOutcome {
    Accepted { info: AgentInfo, ack: Value },
    Rejected { ack: Value },
}

/// Shared v1 handshake parser used by both Unix domain socket and Windows
/// Named Pipe transports.
pub(super) fn parse_hello(data: &Path, line: &[u8]) -> HelloOutcome {
    let Ok(hello) = serde_json::from_slice::<Value>(line) else {
        return HelloOutcome::Rejected {
            ack: json!({"type":"hello_ack","ok":false,"error":"Invalid JSON in hello"}),
        };
    };
    if hello["type"] != "hello" {
        return HelloOutcome::Rejected {
            ack: json!({"type":"hello_ack","ok":false,"error":"First message must be hello"}),
        };
    }
    let version = hello["version"].as_u64().unwrap_or(0) as u32;
    if version != PROTOCOL_VERSION {
        return HelloOutcome::Rejected {
            ack: json!({
                "type": "hello_ack",
                "ok": false,
                "error": format!("Unsupported bridge protocol version {version}"),
            }),
        };
    }
    let Some(agent_id) = hello["agent_id"].as_str().filter(|s| custom::valid_id(s)) else {
        return HelloOutcome::Rejected {
            ack: json!({
                "type": "hello_ack",
                "ok": false,
                "error": "Invalid custom agent_id (expected custom-<slug>)",
            }),
        };
    };
    let registered_name = custom::registered(data, agent_id);
    let enabled = registered_name.is_some();
    let capabilities: Capabilities = hello
        .get("capabilities")
        .cloned()
        .and_then(|v| serde_json::from_value(v).ok())
        .unwrap_or_default();
    let display_name = registered_name
        .or_else(|| {
            hello["name"]
                .as_str()
                .map(str::trim)
                .filter(|s| custom::valid_name(s))
                .map(str::to_owned)
        })
        .unwrap_or_else(|| agent_id.to_owned());
    let icon = hello["icon"]
        .as_str()
        .map(str::trim)
        .filter(|s| custom::valid_icon(s))
        .map(str::to_owned);
    let browser = hello["browser"]
        .as_str()
        .map(str::trim)
        .filter(|s| !s.is_empty() && s.chars().count() <= 80 && !s.chars().any(char::is_control))
        .map(str::to_owned);
    let extension_id = hello["extension_id"]
        .as_str()
        .or_else(|| hello["extensionId"].as_str())
        .map(str::trim)
        .filter(|s| !s.is_empty() && s.len() <= 64 && !s.chars().any(char::is_control))
        .map(str::to_owned);

    let now = now_ms();
    let info = AgentInfo {
        agent_id: agent_id.to_owned(),
        name: display_name.clone(),
        icon,
        browser,
        extension_id,
        version,
        capabilities,
        connected_at_ms: now,
        last_seen_at_ms: now,
    };
    let ack = json!({
        "type": "hello_ack",
        "ok": true,
        "agent_id": info.agent_id,
        "name": display_name,
        "version": PROTOCOL_VERSION,
        "enabled": enabled,
    });
    HelloOutcome::Accepted { info, ack }
}

/// Shared upstream NDJSON line handler used by both Unix and Windows transports.
pub(super) fn handle_upstream_message(
    data: &Path,
    hub: &Arc<BridgeHub>,
    conn_id: u64,
    agent_id: &str,
    line: &[u8],
    reminders: &crate::hooks::reminders::Reminders,
    wake: &crate::hooks::Wake,
) {
    if line.iter().all(|b| b.is_ascii_whitespace()) {
        return;
    }
    let Ok(msg) = serde_json::from_slice::<Value>(line) else {
        return;
    };
    hub.touch_seen(agent_id);
    match msg["type"].as_str() {
        Some("event") => {
            if let Some(event) = msg.get("event") {
                let sid = event["session_id"].as_str().unwrap_or_default();
                if !sid.is_empty() {
                    hub.record_session_owner(agent_id, sid, conn_id);
                }
                if custom::receive(data, agent_id, event, reminders) {
                    wake();
                }
                if custom::registered(data, agent_id).is_some()
                    && event["type"] == "session.turn.completed"
                {
                    let message = event["message"].as_str().map(str::to_owned);
                    let files: Vec<DownloadedFile> = event
                        .get("files")
                        .cloned()
                        .and_then(|v| serde_json::from_value(v).ok())
                        .unwrap_or_default();
                    hub.complete_turn_for_session(agent_id, sid, message, files);
                }
            }
        }
        Some("command_result") => {
            if let Some(id) = msg["id"].as_str().filter(|s| !s.is_empty()) {
                let files: Vec<DownloadedFile> = msg
                    .get("files")
                    .cloned()
                    .and_then(|v| serde_json::from_value(v).ok())
                    .unwrap_or_default();
                let session_id = msg["session_id"].as_str().map(str::to_owned);
                if let Some(sid) = session_id.as_deref().filter(|s| !s.is_empty()) {
                    hub.record_session_owner(agent_id, sid, conn_id);
                }
                let result = CommandResult {
                    id: id.to_owned(),
                    ok: msg["ok"].as_bool().unwrap_or(false),
                    session_id,
                    reply: msg["reply"].as_str().map(str::to_owned),
                    files,
                    error: msg["error"].as_str().map(str::to_owned),
                };
                hub.resolve_command(conn_id, result);
            }
        }
        Some("quota") => {
            if custom::registered(data, agent_id).is_some() {
                if let Some(quota) = msg.get("quota").filter(|v| !v.is_null()) {
                    let provider = msg["provider"]
                        .as_str()
                        .filter(|s| !s.trim().is_empty())
                        .unwrap_or(agent_id)
                        .to_owned();
                    hub.record_quota(QuotaReport {
                        agent_id: agent_id.to_owned(),
                        provider,
                        quota: quota.clone(),
                        received_at: now_ms(),
                    });
                }
            }
        }
        Some("hud_call") => {
            let Some(id) = msg["id"].as_str().filter(|s| !s.is_empty()) else {
                return;
            };
            if custom::registered(data, agent_id).is_none() {
                hub.write_to_connection(
                    agent_id,
                    conn_id,
                    &json!({
                        "type": "hud_result",
                        "id": id,
                        "ok": false,
                        "error": "Agent bridge is not enabled",
                    }),
                );
                return;
            }
            let Some(method) = msg["method"].as_str().filter(|s| !s.is_empty()) else {
                hub.write_to_connection(
                    agent_id,
                    conn_id,
                    &json!({
                        "type": "hud_result",
                        "id": id,
                        "ok": false,
                        "error": "hud_call method is required",
                    }),
                );
                return;
            };
            if !HUD_CALL_METHODS.contains(&method) {
                hub.write_to_connection(
                    agent_id,
                    conn_id,
                    &json!({
                        "type": "hud_result",
                        "id": id,
                        "ok": false,
                        "error": format!("Unsupported hud_call method '{method}'"),
                    }),
                );
                return;
            }
            let Some(handler) = hub.hud_call_handler() else {
                hub.write_to_connection(
                    agent_id,
                    conn_id,
                    &json!({
                        "type": "hud_result",
                        "id": id,
                        "ok": false,
                        "error": "Agent HUD messaging is not ready",
                    }),
                );
                return;
            };
            let arguments = msg.get("arguments").cloned().unwrap_or_else(|| json!({}));
            let hub = Arc::clone(hub);
            let agent_id = agent_id.to_owned();
            let id = id.to_owned();
            let method = method.to_owned();
            let _ = std::thread::Builder::new()
                .name("agenthud-bridge-hud-call".into())
                .spawn(move || {
                    let reply = match handler(&agent_id, &method, arguments) {
                        Ok(result) => json!({
                            "type": "hud_result",
                            "id": id,
                            "ok": true,
                            "result": result,
                        }),
                        Err(error) => json!({
                            "type": "hud_result",
                            "id": id,
                            "ok": false,
                            "error": error,
                        }),
                    };
                    hub.write_to_connection(&agent_id, conn_id, &reply);
                });
        }
        _ => {}
    }
}

#[cfg(test)]
mod attachment_tests {
    use super::*;

    #[test]
    fn load_attachments_validates_mime_size_count_and_missing_files() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::create_dir(dir.path().join("folder")).unwrap(); // plain directory
        let png_path = dir.path().join("shot.png");
        let md_path = dir.path().join("notes.MD");
        let bin_path = dir.path().join("blob.unknownext");
        std::fs::write(&png_path, b"\x89PNG\r\n\x1a\nhello").unwrap();
        std::fs::write(&md_path, b"# Title").unwrap();
        std::fs::write(&bin_path, b"raw").unwrap();

        let loaded = load_attachments(&[
            png_path.to_string_lossy().into_owned(),
            md_path.to_string_lossy().into_owned(),
            bin_path.to_string_lossy().into_owned(),
        ])
        .unwrap();
        assert_eq!(loaded.len(), 3);
        assert_eq!(loaded[0].name, "shot.png");
        assert_eq!(loaded[0].mime, "image/png");
        assert_eq!(
            base64::engine::general_purpose::STANDARD
                .decode(&loaded[0].base64)
                .unwrap(),
            b"\x89PNG\r\n\x1a\nhello"
        );
        assert_eq!(loaded[1].mime, "text/markdown");
        assert_eq!(loaded[2].mime, "application/octet-stream");

        // Reject missing file & directory
        assert!(load_attachments(&[dir
            .path()
            .join("missing.png")
            .to_string_lossy()
            .into_owned()])
        .is_err());
        assert!(
            load_attachments(&[dir.path().join("folder").to_string_lossy().into_owned()]).is_err()
        );

        // Reject >4 files
        let p = png_path.to_string_lossy().into_owned();
        assert!(load_attachments(&[p.clone(), p.clone(), p.clone(), p.clone(), p]).is_err());

        // Reject oversized file (>600 KiB)
        let big = dir.path().join("big.bin");
        std::fs::write(&big, vec![0u8; MAX_ATTACHMENT_BYTES + 1]).unwrap();
        assert!(load_attachments(&[big.to_string_lossy().into_owned()]).is_err());
    }
}
