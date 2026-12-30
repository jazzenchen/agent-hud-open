//! Standard input from a registered third-party agent. Registry keys never
//! select a built-in adapter or contribute a path to the filesystem.
use serde_json::{json, Value};
use std::{collections::BTreeMap, fs, path::Path};

pub(super) fn valid_id(id: &str) -> bool {
    id.strip_prefix("custom-").is_some_and(|s| {
        !s.is_empty()
            && s.len() <= 56
            && s.split('-').all(|part| {
                !part.is_empty()
                    && part
                        .bytes()
                        .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit())
            })
    })
}
pub(super) fn valid_name(name: &str) -> bool {
    !name.trim().is_empty() && name.chars().count() <= 80 && !name.chars().any(char::is_control)
}
pub(super) fn valid_icon(icon: &str) -> bool {
    const MAX_ICON_BYTES: usize = 64 * 1024;
    if icon.len() > MAX_ICON_BYTES || icon.chars().any(char::is_control) {
        return false;
    }
    let Some(payload) = icon
        .strip_prefix("data:image/png;base64,")
        .or_else(|| icon.strip_prefix("data:image/webp;base64,"))
    else {
        return false;
    };
    !payload.is_empty()
        && payload
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'+' | b'/' | b'='))
}

/// Reads a local PNG or WebP file (up to 48 KiB raw) and encodes it as a
/// validated `data:image/(png|webp);base64,...` URL.
pub fn load_icon_file(path: &Path) -> Result<String, String> {
    use base64::Engine;
    const MAX_RAW_ICON_BYTES: usize = 48 * 1024;
    let meta = fs::metadata(path).map_err(|e| format!("Icon file is not readable: {e}"))?;
    if !meta.is_file() {
        return Err("Icon path must be a regular file".into());
    }
    if meta.len() == 0 || meta.len() as usize > MAX_RAW_ICON_BYTES {
        return Err("Icon file must be between 1 byte and 48 KiB".into());
    }
    let mime = match path
        .extension()
        .and_then(|e| e.to_str())
        .map(|s| s.to_ascii_lowercase())
        .as_deref()
    {
        Some("png") => "image/png",
        Some("webp") => "image/webp",
        _ => return Err("Icon must be a .png or .webp file".into()),
    };
    let bytes = fs::read(path).map_err(|e| format!("Failed to read icon: {e}"))?;
    if bytes.is_empty() || bytes.len() > MAX_RAW_ICON_BYTES {
        return Err("Icon file must be between 1 byte and 48 KiB".into());
    }
    let data_url = format!(
        "data:{mime};base64,{}",
        base64::engine::general_purpose::STANDARD.encode(&bytes)
    );
    valid_icon(&data_url)
        .then_some(data_url)
        .ok_or_else(|| "Invalid agent icon".into())
}

mod claude;
#[cfg(unix)]
mod unix;
#[cfg(windows)]
mod windows;
#[cfg(unix)]
use unix as command;
#[cfg(windows)]
use windows as command;
mod setup;

#[derive(serde::Serialize, serde::Deserialize)]
struct ManualWithIcon {
    name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    icon: Option<String>,
}

#[derive(serde::Serialize, serde::Deserialize)]
#[serde(untagged)]
enum Agent {
    Manual(String),
    Claude(claude::Claude),
    ManualDetailed(ManualWithIcon),
}
impl Agent {
    fn name(&self) -> &str {
        match self {
            Self::Manual(n) => n,
            Self::Claude(c) => &c.name,
            Self::ManualDetailed(m) => &m.name,
        }
    }
    fn icon(&self) -> Option<&str> {
        match self {
            Self::ManualDetailed(m) => m.icon.as_deref().filter(|s| valid_icon(s)),
            Self::Claude(c) => c.icon.as_deref().filter(|s| valid_icon(s)),
            Self::Manual(_) => None,
        }
    }
}
fn registry(data: &Path) -> Result<BTreeMap<String, Agent>, String> {
    match fs::read(data.join("custom-agents.json")) {
        Ok(bytes) => serde_json::from_slice(&bytes).map_err(|e| format!("custom-agents.json: {e}")),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(BTreeMap::new()),
        Err(e) => Err(e.to_string()),
    }
}

fn registration(data: &Path, id: &str) -> Option<Agent> {
    if !valid_id(id) {
        return None;
    }
    registry(data)
        .ok()?
        .remove(id)
        .filter(|a| valid_name(a.name()))
}

pub(super) fn registered(data: &Path, id: &str) -> Option<String> {
    registration(data, id).map(|a| a.name().to_owned())
}

pub(super) fn registered_icon(data: &Path, id: &str) -> Option<String> {
    registration(data, id).and_then(|a| a.icon().map(str::to_owned))
}

/// Registers (or updates) a manual custom agent entry in `custom-agents.json`.
pub(super) fn register_manual(
    data: &Path,
    id: &str,
    name: &str,
    icon: Option<&str>,
) -> Result<(), String> {
    if !valid_id(id) {
        return Err("Expected custom-<slug>".into());
    }
    let name = name.trim();
    if !valid_name(name) {
        return Err("Invalid agent name".into());
    }
    let icon = match icon.map(str::trim).filter(|s| !s.is_empty()) {
        None => None,
        Some(s) if valid_icon(s) => Some(s.to_owned()),
        Some(_) => {
            return Err("Invalid agent icon (expected PNG or WebP data URL up to 64 KiB)".into())
        }
    };
    let mut agents = registry(data)?;
    let entry = match icon {
        Some(icon) => Agent::ManualDetailed(ManualWithIcon {
            name: name.into(),
            icon: Some(icon),
        }),
        None => Agent::Manual(name.into()),
    };
    agents.insert(id.to_owned(), entry);
    crate::delivery::atomic_json(&data.join("custom-agents.json"), &agents)
        .map_err(|e| e.to_string())
}

/// Removes a manual custom agent entry from `custom-agents.json` if present.
pub(super) fn unregister_manual(data: &Path, id: &str) -> Result<(), String> {
    if !valid_id(id) {
        return Ok(());
    }
    let mut agents = registry(data)?;
    if matches!(
        agents.get(id),
        Some(Agent::Manual(_) | Agent::ManualDetailed(_))
    ) {
        agents.remove(id);
        crate::delivery::atomic_json(&data.join("custom-agents.json"), &agents)
            .map_err(|e| e.to_string())?;
    }
    Ok(())
}

/// Map of registered `custom-*` agent IDs to their validated PNG/WebP data
/// URL icons, for HUD snapshot projection and flight bubbles.
pub fn registered_icons(data: &Path) -> BTreeMap<String, String> {
    let Ok(agents) = registry(data) else {
        return BTreeMap::new();
    };
    agents
        .into_iter()
        .filter_map(|(id, agent)| {
            if !valid_id(&id) || !valid_name(agent.name()) {
                return None;
            }
            let icon = agent.icon()?.to_owned();
            Some((id, icon))
        })
        .collect()
}

impl super::Hooks {
    pub fn custom_agents(&self, params: &Value) -> Result<Value, String> {
        registered_agents(self.data_dir(), params, self.clients.context())
    }
}

// IDs have already passed valid_id. Quote the installed path for sh or PowerShell.
fn example(executable: &str, id: &str) -> String {
    let event =
        json!({"type":"session.created","session_id":"demo","title":"Hello from Agent HUD"});
    format!("echo '{event}' | {}", command::terminal(executable, id))
}

#[cfg(test)]
fn settings(data: &Path, params: &Value) -> Result<Value, String> {
    registered_agents(data, params, None)
}

fn registered_agents(
    data: &Path,
    params: &Value,
    context: Option<&super::InstallContext>,
) -> Result<Value, String> {
    let mut agents = registry(data)?;
    if let Some(change) = params.get("change") {
        let auto = change["format"] == "claude";
        let remove = change["remove"] == true;
        let id = if auto && !remove {
            format!("custom-{}", uuid::Uuid::new_v4().simple())
        } else {
            change["id"]
                .as_str()
                .filter(|id| valid_id(id))
                .ok_or("Expected custom-<slug>")?
                .to_owned()
        };
        let removed = if remove {
            agents.remove(&id)
        } else {
            let name = change["name"]
                .as_str()
                .map(str::trim)
                .filter(|s| valid_name(s))
                .ok_or("Invalid agent name")?;
            if agents.contains_key(&id) {
                return Err("Agent ID already registered".into());
            }
            let agent = if auto {
                Agent::Claude(setup::prepare(
                    context.ok_or_else(super::install::owner_unavailable)?,
                    change,
                    &id,
                    name,
                    &agents,
                )?)
            } else {
                let icon = match change.get("icon") {
                    None | Some(Value::Null) => None,
                    Some(v) => {
                        let s = v.as_str().map(str::trim).unwrap_or("");
                        if s.is_empty() {
                            None
                        } else if valid_icon(s) {
                            Some(s.to_owned())
                        } else {
                            return Err(
                                "Invalid agent icon (expected PNG or WebP data URL up to 64 KiB)"
                                    .into(),
                            );
                        }
                    }
                };
                match icon {
                    Some(icon) => Agent::ManualDetailed(ManualWithIcon {
                        name: name.into(),
                        icon: Some(icon),
                    }),
                    None => Agent::Manual(name.into()),
                }
            };
            agents.insert(id.clone(), agent);
            None
        };
        let managed = match removed.as_ref().or_else(|| agents.get(&id)) {
            Some(Agent::Claude(c)) => Some(c),
            _ => None,
        };
        setup::save(managed, !remove, || {
            crate::delivery::atomic_json(&data.join("custom-agents.json"), &agents)
                .map_err(|e| e.to_string())
        })?;
    }
    let hud = context
        .and_then(|c| c.canonical_executable.as_deref())
        .and_then(Path::to_str)
        .unwrap_or("agent-hud");
    Ok(json!(agents.into_iter().filter(|(id,a)|valid_id(id)&&valid_name(a.name())).map(|(id,agent)|match agent{
        Agent::Manual(name)=>json!({"id":id,"name":name,"example":example(hud,&id)}),
        Agent::ManualDetailed(m)=>{
            let icon = m.icon.as_deref().filter(|s| valid_icon(s));
            json!({"id":id,"name":m.name,"icon":icon,"example":example(hud,&id)})
        }
        Agent::Claude(c)=>{
            let mut row = json!({"id":id,"name":c.name,"format":"claude","executable":c.executable,"directory":c.directory});
            if let Some(icon) = c.icon.as_deref().filter(|s| valid_icon(s)) {
                row["icon"] = json!(icon);
            }
            row
        }
    }).collect::<Vec<_>>()))
}

mod request;
pub(super) use request::ask;

pub(super) fn send(
    data: &Path,
    source: &str,
    payload: &Value,
    output: &mut dyn std::io::Write,
    parents: &dyn Fn() -> Vec<crate::os::ProcessAncestor>,
) {
    match registration(data, source) {
        Some(Agent::Claude(agent)) => {
            if agent.matches(&parents()) {
                claude::send(data, source, payload, output);
            }
            return;
        }
        Some(Agent::Manual(_) | Agent::ManualDetailed(_)) => {}
        None => return,
    }
    if payload["type"] == "session.request.opened" {
        if let Ok(Some(answer)) = super::transport::send(data, source, "--permission-hook", payload)
        {
            let mut reply = json!({"request_id":payload["request_id"],"decision":answer["kind"]});
            for (from, to) in [
                ("message", "message"),
                ("answers", "answers"),
                ("acceptEdits", "accept_edits"),
            ] {
                if let Some(v) = answer.get(from) {
                    reply[to] = v.clone();
                }
            }
            let _ = writeln!(output, "{reply}");
        }
        return;
    }
    let _ = super::transport::send(data, source, "hook", payload);
}

pub(super) fn receive(
    data: &Path,
    source: &str,
    payload: &Value,
    callbacks: &super::reminders::Reminders,
) -> bool {
    let Some(name) = registered(data, source) else {
        return false;
    };
    let Some(event) =
        agent_hud_core::StandardEvent::custom_report(source, &name, payload, super::now_ms())
    else {
        return false;
    };
    let mut reports = callbacks
        .reports
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    if reports.len() >= 256 {
        return false;
    }
    reports.push(event);
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_explicit_registrations_in_the_custom_namespace_are_accepted() {
        let dir = tempfile::tempdir().unwrap();
        let data = &dir.path().join("data");
        for id in [
            "codex",
            "custom-",
            "custom-../agent",
            "custom--bad",
            "custom-A",
        ] {
            assert!(settings(data, &json!({"change":{"id":id,"name":"Demo"}})).is_err());
        }
        let id = "custom-team-2";
        assert!(registered(data, id).is_none());
        settings(data, &json!({"change":{"id":id,"name":"  Demo  "}})).unwrap();
        assert_eq!(registered(data, id).as_deref(), Some("Demo"));
        let sample = example("/Agent HUD/Test's App", id);
        assert!(sample.contains("session.created"));
        assert!(sample.ends_with(" hook custom-team-2"));
        settings(data, &json!({"change":{"id":id,"remove":true}})).unwrap();
        assert!(registered(data, id).is_none());
        fs::write(data.join("custom-agents.json"), "broken").unwrap();
        assert!(settings(data, &json!({"change":{"id":id,"name":"Demo"}})).is_err());
        assert!(registered(data, id).is_none());
    }

    #[test]
    fn custom_agent_icon_is_validated_and_stored_backward_compatibly() {
        let dir = tempfile::tempdir().unwrap();
        let data = &dir.path().join("data");
        let valid_png = "data:image/png;base64,iVBORw0KGgo=";
        // Reject SVG / script / non-base64 URLs
        for bad in [
            "data:image/svg+xml;base64,PHN2Zz4=",
            "javascript:alert(1)",
            "https://example.com/icon.png",
            "data:image/png;base64,not valid!",
        ] {
            assert!(
                settings(
                    data,
                    &json!({"change":{"id":"custom-bad","name":"Bad","icon":bad}})
                )
                .is_err(),
                "should reject icon: {bad}"
            );
        }
        // Register one agent with icon and one legacy plain-string agent
        let list = settings(
            data,
            &json!({"change":{"id":"custom-muse","name":"Muse","icon":valid_png}}),
        )
        .unwrap();
        assert_eq!(list[0]["id"], "custom-muse");
        assert_eq!(list[0]["name"], "Muse");
        assert_eq!(list[0]["icon"], valid_png);
        assert_eq!(registered(data, "custom-muse").as_deref(), Some("Muse"));
        assert_eq!(
            registered_icon(data, "custom-muse").as_deref(),
            Some(valid_png)
        );
        let icons = registered_icons(data);
        assert_eq!(icons.len(), 1);
        assert_eq!(
            icons.get("custom-muse").map(String::as_str),
            Some(valid_png)
        );

        let list = settings(
            data,
            &json!({"change":{"id":"custom-plain","name":"Plain"}}),
        )
        .unwrap();
        let plain = list
            .as_array()
            .unwrap()
            .iter()
            .find(|a| a["id"] == "custom-plain")
            .unwrap();
        assert_eq!(plain["name"], "Plain");
        assert!(plain.get("icon").is_none());
    }
}

#[cfg(all(test, unix))]
mod ipc {
    use super::*;
    use crate::hooks::{handle_with_io, reminders::Reminders, transport::Server};
    use agent_hud_core::requests::Requests;
    use std::sync::Arc;

    fn invoke(data: &Path, payload: Value) -> Vec<u8> {
        let mut out = Vec::new();
        let args = ["agent-hud", "hook", "custom-demo"].map(String::from);
        assert_eq!(
            handle_with_io(&args, data, &mut payload.to_string().as_bytes(), &mut out),
            Some(0)
        );
        out
    }

    #[test]
    fn only_live_registered_reports_reach_the_listener() {
        let dir = tempfile::tempdir().unwrap();
        let data = dir.path().join("data");
        let reminders = Reminders::default();
        let _server = Server::start(
            &data,
            Requests::default(),
            Arc::new(|| {}),
            reminders.clone(),
        )
        .unwrap();
        let event = json!({"type":"session.created","session_id":"s"});
        assert!(invoke(&data, event.clone()).is_empty());
        settings(&data, &json!({"change":{"id":"custom-demo","name":"Demo"}})).unwrap();
        assert!(invoke(&data, event.clone()).is_empty());
        invoke(&data, json!({"type":"session.archived","session_id":"s"}));
        settings(&data, &json!({"change":{"id":"custom-demo","remove":true}})).unwrap();
        assert!(!receive(&data, "custom-demo", &event, &reminders));
        let reports = reminders.reports.lock().unwrap();
        assert_eq!(reports.len(), 1);
        assert_eq!(reports[0].session_id, "custom-demo:s");
    }

    #[test]
    fn only_an_explicit_decision_is_returned_to_the_caller() {
        let dir = tempfile::tempdir().unwrap();
        let data = dir.path().join("data");
        let requests = Requests::default();
        let _server = Server::start(
            &data,
            requests.clone(),
            Arc::new(|| {}),
            Reminders::default(),
        )
        .unwrap();
        settings(&data, &json!({"change":{"id":"custom-demo","name":"Demo"}})).unwrap();
        for decision in ["deny", "leave"] {
            let root = data.clone();
            let worker = std::thread::spawn(move || {
                invoke(
                    &root,
                    json!({
                        "type":"session.request.opened","session_id":"s","request_id":"r","kind":"permission",
                        "request":{"title":"Run task","allowsAlways":true,"navigationTarget":"hidden"}
                    }),
                )
            });
            let card = (0..200)
                .find_map(|_| {
                    std::thread::sleep(std::time::Duration::from_millis(10));
                    requests.views(crate::hooks::now_ms()).pop()
                })
                .unwrap();
            assert_eq!(card["sessionId"], "custom-demo:s");
            assert_eq!(card["vendor"], "Demo");
            assert_eq!(card["allowsAlways"], false);
            assert!(card.get("navigationTarget").is_none());
            requests
                .answer(
                    card["id"].as_str().unwrap(),
                    &json!({"kind":decision}),
                    crate::hooks::now_ms(),
                )
                .unwrap();
            let bytes = worker.join().unwrap();
            if decision == "leave" {
                assert!(bytes.is_empty());
            } else {
                assert_eq!(
                    serde_json::from_slice::<Value>(&bytes).unwrap(),
                    json!({"request_id":"r","decision":"deny"})
                );
            }
        }
    }
}
