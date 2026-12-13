//! The JSON MCP settings files Agent HUD edits itself, for the clients that
//! have no command that adds a server: Cursor's `~/.cursor/mcp.json` and
//! Antigravity's `~/.gemini/config/mcp_config.json`. Both keep servers under
//! `mcpServers`. Agent HUD sets its own entry and leaves the rest of the
//! file as it was.
use super::SERVER_NAME;
use serde_json::{json, Map, Value};
use std::path::Path;

fn not_plain(client: &str) -> String {
    format!("{client}'s MCP settings file is not plain JSON (it may hold comments), so Agent HUD left it alone. Add the agent-hud server there by hand.")
}

/// Whether the file lists Agent HUD's server. One the person turned off in
/// the client (Antigravity's `disabled`) still counts, so Settings offers to
/// remove it; Cursor ignores that key.
pub(super) fn listed(text: Option<&str>) -> bool {
    text.and_then(|text| serde_json::from_str::<Value>(text).ok())
        .is_some_and(|value| value["mcpServers"][SERVER_NAME].is_object())
}

/// Whether the person turned Agent HUD's server off in the client:
/// Antigravity's `disabled`, OpenCode's `enabled: false`.
pub(super) fn turned_off(text: Option<&str>) -> bool {
    let Some(value) = text.and_then(|text| serde_json::from_str::<Value>(text).ok()) else {
        return false;
    };
    value["mcpServers"][SERVER_NAME]["disabled"] == true
        || value["mcp"][SERVER_NAME]["enabled"] == false
}

/// The file's new text with Agent HUD's server added (`Some` executable and
/// its arguments) or removed; the original when nothing changes.
pub(super) fn edit(
    client: &str,
    original: Option<&str>,
    server: Option<(&Path, &[String])>,
) -> Result<Option<String>, String> {
    edit_command(
        client,
        original,
        server.map(|(path, args)| (path.to_string_lossy().into_owned(), args)),
    )
}

/// [`edit`] for TRAE, which splits a `command` at its spaces unless the
/// whole of it is in double quotes (its extension host's command parser), so
/// `/Applications/Agent HUD.app/…` would start `/Applications/Agent`.
pub(super) fn edit_quoted(
    client: &str,
    original: Option<&str>,
    server: Option<(&Path, &[String])>,
) -> Result<Option<String>, String> {
    edit_command(
        client,
        original,
        server.map(|(path, args)| (format!("\"{}\"", path.to_string_lossy()), args)),
    )
}

fn edit_command(
    client: &str,
    original: Option<&str>,
    server: Option<(String, &[String])>,
) -> Result<Option<String>, String> {
    let unchanged = Ok(original.map(str::to_owned));
    let mut value = match original.filter(|text| !text.trim().is_empty()) {
        None if server.is_none() => return unchanged,
        None => Value::Object(Map::new()),
        Some(text) => serde_json::from_str(text).map_err(|_| not_plain(client))?,
    };
    let root = value.as_object_mut().ok_or_else(|| not_plain(client))?;
    match server {
        Some((command, args)) => {
            let servers = root
                .entry("mcpServers")
                .or_insert_with(|| json!({}))
                .as_object_mut()
                .ok_or_else(|| not_plain(client))?;
            let command = json!(command);
            let args = json!(args);
            match servers.get_mut(SERVER_NAME).and_then(Value::as_object_mut) {
                // Keep whatever else the person set on it, such as env; adding
                // it again turns it back on.
                Some(entry) => {
                    if entry.get("command") == Some(&command)
                        && entry.get("args") == Some(&args)
                        && entry.get("disabled") != Some(&Value::Bool(true))
                    {
                        return unchanged;
                    }
                    entry.insert("command".into(), command);
                    entry.insert("args".into(), args);
                    entry.remove("disabled");
                }
                None => {
                    servers.insert(
                        SERVER_NAME.into(),
                        json!({"command": command, "args": args}),
                    );
                }
            }
        }
        None => {
            let Some(servers) = root.get_mut("mcpServers").and_then(Value::as_object_mut) else {
                return unchanged;
            };
            if servers.remove(SERVER_NAME).is_none() {
                return unchanged;
            }
        }
    }
    let bytes = crate::json_text::rewrite(original.map(str::as_bytes), &value).unwrap();
    Ok(Some(String::from_utf8(bytes).unwrap()))
}

/// Whether ZCode's `config.json` lists Agent HUD's server under `mcp.servers`.
pub(super) fn listed_zcode(text: Option<&str>) -> bool {
    text.and_then(|text| serde_json::from_str::<Value>(text).ok())
        .is_some_and(|value| value["mcp"]["servers"][SERVER_NAME].is_object())
}

/// Updates ZCode's `config.json` (`mcp.servers.agent-hud` with `type: "stdio"`).
pub(super) fn edit_zcode(
    client: &str,
    original: Option<&str>,
    server: Option<(&Path, &[String])>,
) -> Result<Option<String>, String> {
    let unchanged = Ok(original.map(str::to_owned));
    let mut value = match original.filter(|text| !text.trim().is_empty()) {
        None if server.is_none() => return unchanged,
        None => Value::Object(Map::new()),
        Some(text) => serde_json::from_str(text).map_err(|_| not_plain(client))?,
    };
    let root = value.as_object_mut().ok_or_else(|| not_plain(client))?;
    match server {
        Some((executable, args)) => {
            let mcp = root
                .entry("mcp")
                .or_insert_with(|| json!({}))
                .as_object_mut()
                .ok_or_else(|| not_plain(client))?;
            let servers = mcp
                .entry("servers")
                .or_insert_with(|| json!({}))
                .as_object_mut()
                .ok_or_else(|| not_plain(client))?;
            let command = json!(executable.to_string_lossy());
            let args = json!(args);
            let kind = json!("stdio");
            match servers.get_mut(SERVER_NAME).and_then(Value::as_object_mut) {
                Some(entry) => {
                    if entry.get("type") == Some(&kind)
                        && entry.get("command") == Some(&command)
                        && entry.get("args") == Some(&args)
                    {
                        return unchanged;
                    }
                    entry.insert("type".into(), kind);
                    entry.insert("command".into(), command);
                    entry.insert("args".into(), args);
                }
                None => {
                    servers.insert(
                        SERVER_NAME.into(),
                        json!({"type": kind, "command": command, "args": args}),
                    );
                }
            }
        }
        None => {
            let Some(servers) = root
                .get_mut("mcp")
                .and_then(Value::as_object_mut)
                .and_then(|mcp| mcp.get_mut("servers"))
                .and_then(Value::as_object_mut)
            else {
                return unchanged;
            };
            if servers.remove(SERVER_NAME).is_none() {
                return unchanged;
            }
        }
    }
    let bytes = crate::json_text::rewrite(original.map(str::as_bytes), &value).unwrap();
    Ok(Some(String::from_utf8(bytes).unwrap()))
}

/// Whether OpenCode's `opencode.json` lists Agent HUD's server under `mcp`.
pub(super) fn listed_opencode(text: Option<&str>) -> bool {
    text.and_then(|text| serde_json::from_str::<Value>(text).ok())
        .is_some_and(|value| value["mcp"][SERVER_NAME].is_object())
}

/// Updates OpenCode's `opencode.json`: `mcp.agent-hud` as a local server whose
/// `command` is the program and its arguments in one array (OpenCode's
/// config schema). What the person set on the entry otherwise stays, and
/// adding it again turns it back on.
pub(super) fn edit_opencode(
    client: &str,
    original: Option<&str>,
    server: Option<(&Path, &[String])>,
) -> Result<Option<String>, String> {
    let unchanged = Ok(original.map(str::to_owned));
    let mut value = match original.filter(|text| !text.trim().is_empty()) {
        None if server.is_none() => return unchanged,
        None => Value::Object(Map::new()),
        Some(text) => serde_json::from_str(text).map_err(|_| not_plain(client))?,
    };
    let root = value.as_object_mut().ok_or_else(|| not_plain(client))?;
    match server {
        Some((executable, args)) => {
            let servers = root
                .entry("mcp")
                .or_insert_with(|| json!({}))
                .as_object_mut()
                .ok_or_else(|| not_plain(client))?;
            let command = json!(std::iter::once(executable.to_string_lossy().into_owned())
                .chain(args.iter().cloned())
                .collect::<Vec<_>>());
            let kind = json!("local");
            match servers.get_mut(SERVER_NAME).and_then(Value::as_object_mut) {
                Some(entry) => {
                    if entry.get("type") == Some(&kind)
                        && entry.get("command") == Some(&command)
                        && entry.get("enabled") != Some(&Value::Bool(false))
                    {
                        return unchanged;
                    }
                    entry.insert("type".into(), kind);
                    entry.insert("command".into(), command);
                    entry.remove("enabled");
                }
                None => {
                    servers.insert(
                        SERVER_NAME.into(),
                        json!({"type": kind, "command": command}),
                    );
                }
            }
        }
        None => {
            let Some(servers) = root.get_mut("mcp").and_then(Value::as_object_mut) else {
                return unchanged;
            };
            if servers.remove(SERVER_NAME).is_none() {
                return unchanged;
            }
        }
    }
    let bytes = crate::json_text::rewrite(original.map(str::as_bytes), &value).unwrap();
    Ok(Some(String::from_utf8(bytes).unwrap()))
}

/// Whether Muse Code's `settings.json` lists Agent HUD's server, under
/// whichever of its two MCP keys the file uses.
pub(super) fn listed_muse(text: Option<&str>) -> bool {
    let Some(value) = text.and_then(|text| serde_json::from_str::<Value>(text).ok()) else {
        return false;
    };
    ["mcp_servers", "mcpServers"]
        .iter()
        .any(|key| value[*key][SERVER_NAME].is_object())
}

/// Updates Muse Code's `settings.json`. Muse Code reads MCP servers from
/// `mcp_servers` (its own shape: `transport: "stdio"`, `mode: "optional"`)
/// or the Claude-shaped `mcpServers` (`type: "stdio"`), but loads none at
/// all when both keys are present, so the edit keeps whichever key the file
/// already has, writes the official `mcp_servers` into a file with neither,
/// and refuses a file that already holds both rather than make it worse.
pub(super) fn edit_muse(
    client: &str,
    original: Option<&str>,
    server: Option<(&Path, &[String])>,
) -> Result<Option<String>, String> {
    let unchanged = Ok(original.map(str::to_owned));
    let mut value = match original.filter(|text| !text.trim().is_empty()) {
        None if server.is_none() => return unchanged,
        None => Value::Object(Map::new()),
        Some(text) => serde_json::from_str(text).map_err(|_| not_plain(client))?,
    };
    let root = value.as_object_mut().ok_or_else(|| not_plain(client))?;
    let official = root.contains_key("mcp_servers");
    let claude_shaped = root.contains_key("mcpServers");
    if official && claude_shaped {
        return Err(format!(
            "{client}'s settings.json holds both mcp_servers and mcpServers, so it loads no MCP server at all. Agent HUD left it alone; keep one of the two keys, then add the agent-hud server again."
        ));
    }
    let key = if claude_shaped {
        "mcpServers"
    } else {
        "mcp_servers"
    };
    match server {
        Some((executable, args)) => {
            let servers = root
                .entry(key)
                .or_insert_with(|| json!({}))
                .as_object_mut()
                .ok_or_else(|| not_plain(client))?;
            let command = json!(executable.to_string_lossy());
            let args = json!(args);
            let mode = json!("optional");
            let kind_key = if claude_shaped { "type" } else { "transport" };
            let kind = json!("stdio");
            match servers.get_mut(SERVER_NAME).and_then(Value::as_object_mut) {
                Some(entry) => {
                    if entry.get(kind_key) == Some(&kind)
                        && entry.get("command") == Some(&command)
                        && entry.get("args") == Some(&args)
                        && entry.get("mode") == Some(&mode)
                    {
                        return unchanged;
                    }
                    entry.insert(kind_key.into(), kind);
                    entry.insert("command".into(), command);
                    entry.insert("args".into(), args);
                    entry.insert("mode".into(), mode);
                }
                None => {
                    let mut entry = Map::new();
                    entry.insert(kind_key.into(), kind);
                    entry.insert("command".into(), command);
                    entry.insert("args".into(), args);
                    entry.insert("mode".into(), mode);
                    servers.insert(SERVER_NAME.into(), Value::Object(entry));
                }
            }
        }
        None => {
            let Some(servers) = root.get_mut(key).and_then(Value::as_object_mut) else {
                return unchanged;
            };
            if servers.remove(SERVER_NAME).is_none() {
                return unchanged;
            }
        }
    }
    let bytes = crate::json_text::rewrite(original.map(str::as_bytes), &value).unwrap();
    Ok(Some(String::from_utf8(bytes).unwrap()))
}
