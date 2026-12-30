use super::*;
/// Splits `"custom-<slug>:<native_session_id>"` into `(agent_id, native_session_id)`.
pub(crate) fn split_custom_session(id: &str) -> Option<(&str, &str)> {
    let (agent_id, native) = id.split_once(':')?;
    if agent_id.starts_with("custom-") && agent_id.len() > "custom-".len() && !native.is_empty() {
        Some((agent_id, native))
    } else {
        None
    }
}

/// Routes `send_message`, `start_session`, and `get_message` through `BridgeHub`
/// when agent messaging is enabled in `settings` (following `Preferences::read`,
/// which defaults enabled even when the legacy `agentMessages` key is absent).
pub(crate) fn dispatch_custom_bridge_if_enabled(
    settings: &Value,
    bridge: &Arc<BridgeHub>,
    params: &Value,
    default_wait: Duration,
    fly: Arc<dyn Fn(Flight) + Send + Sync>,
) -> Option<Result<Value, String>> {
    if !Preferences::read(settings).enabled {
        return None;
    }
    dispatch_custom_bridge_with_flight(bridge, params, default_wait, fly)
}

fn command_record_to_tool_json(rec: &CommandRecord) -> Value {
    let session_id = rec.session_id.as_deref().filter(|s| !s.is_empty());
    let to = match session_id {
        Some(sid) => json!({
            "client": rec.agent_id,
            "sessionId": format!("{}:{sid}", rec.agent_id),
        }),
        None => json!({
            "client": rec.agent_id,
        }),
    };
    if rec.state == "pending" {
        let mut out = json!({
            "ok": true,
            "id": rec.id,
            "state": "pending",
            "delivered": true,
            "to": to,
            "from": rec.from,
            "createdAt": rec.created_at_ms,
            "updatedAt": rec.updated_at_ms,
            "note": "Call get_message(id, wait: 20) to check for the reply.",
        });
        if let Some(sid) = session_id {
            out["session_id"] = json!(sid);
        }
        return out;
    }
    let ok = rec.state != "failed";
    let mut out = json!({
        "ok": ok,
        "id": rec.id,
        "state": rec.state,
        "delivered": ok,
        "to": to,
        "from": rec.from,
        "createdAt": rec.created_at_ms,
        "updatedAt": rec.updated_at_ms,
    });
    if let Some(sid) = session_id {
        out["session_id"] = json!(sid);
    }
    if let Some(reply) = rec.reply.as_deref().filter(|s| !s.is_empty()) {
        out["reply"] = json!(reply);
    }
    if !rec.files.is_empty() {
        out["files"] = json!(rec.files);
    }
    if let Some(error) = rec.error.as_deref().filter(|s| !s.is_empty()) {
        out["error"] = json!(error);
    }
    if rec.require_reply && matches!(rec.state.as_str(), "delivered" | "started") {
        out["note"] = json!("Call get_message(id, wait: 20) to check for the reply.");
    }
    out
}

/// Merges recent custom-bridge command records into a `list_messages` tool
/// response, sorted newest-first and respecting `limit`.
pub(crate) fn merge_custom_messages(bridge: &BridgeHub, args: &Value, answer: &mut Value) {
    let limit = args["limit"]
        .as_u64()
        .map(|n| n.clamp(1, 100) as usize)
        .unwrap_or(20);
    let since = args["since"].as_i64();
    let custom = bridge.recent_commands(limit);
    if custom.is_empty() {
        return;
    }
    let Some(list) = answer["messages"].as_array_mut() else {
        return;
    };
    for rec in custom {
        if since.is_some_and(|min_ms| rec.created_at_ms < min_ms) {
            continue;
        }
        if list.iter().any(|item| item["id"] == rec.id) {
            continue;
        }
        let mut row = command_record_to_tool_json(&rec);
        row["sentAt"] = json!(rec.created_at_ms);
        if let Some(text) = &rec.text {
            row["text"] = json!(text);
        }
        list.push(row);
    }
    let ts = |item: &Value| {
        item["sentAt"]
            .as_i64()
            .or_else(|| item["createdAt"].as_i64())
            .or_else(|| item["sentAtMs"].as_i64())
            .unwrap_or(0)
    };
    list.sort_by_key(|a| std::cmp::Reverse(ts(a)));
    list.truncate(limit);
}

fn custom_flight(
    caller: &Value,
    to_client: &str,
    to_session: &str,
    arrives: bool,
) -> (Flight, Flight) {
    let from_client = caller["client"]
        .as_str()
        .filter(|s| !s.is_empty())
        .unwrap_or(PERSON);
    let from_session = caller["sessionId"].as_str().unwrap_or_default();
    let mut ends = [
        format!("{from_client}:{from_session}"),
        format!("{to_client}:{to_session}"),
    ];
    ends.sort();
    let lane = ends.join("|");
    let outbound = Flight {
        lane: lane.clone(),
        from: from_client.to_owned(),
        to: to_client.to_owned(),
        from_left: from_client != PERSON,
        arrives,
        falls: false,
        held: None,
    };
    let inbound = Flight {
        lane,
        from: to_client.to_owned(),
        to: from_client.to_owned(),
        from_left: false,
        arrives: false,
        falls: false,
        held: None,
    };
    (outbound, inbound)
}

pub(crate) fn parse_attachment_paths(args: &Value) -> Result<Vec<String>, String> {
    match args.get("files") {
        None | Some(Value::Null) => Ok(Vec::new()),
        Some(Value::Array(items)) => items
            .iter()
            .map(|item| {
                item.as_str()
                    .map(str::to_owned)
                    .ok_or_else(|| "files entries must be file path strings".to_owned())
            })
            .collect(),
        Some(_) => Err("files must be an array of local file paths".into()),
    }
}

/// Routes `send_message`, `start_session`, and `get_message` tool calls
/// targeting a `custom-<slug>` agent with an active bridge connection (or a
/// tracked custom-bridge command ID) through `BridgeHub`. Returns `None` if
/// the call does not target a custom bridge.
#[cfg(test)]
pub(crate) fn dispatch_custom_bridge(
    bridge: &Arc<BridgeHub>,
    params: &Value,
    timeout: Duration,
) -> Option<Result<Value, String>> {
    dispatch_custom_bridge_with_flight(bridge, params, timeout, Arc::new(|_| {}))
}

pub(crate) fn dispatch_custom_bridge_with_flight(
    bridge: &Arc<BridgeHub>,
    params: &Value,
    default_wait: Duration,
    fly: Arc<dyn Fn(Flight) + Send + Sync>,
) -> Option<Result<Value, String>> {
    let name = params["name"].as_str()?;
    let args = &params["arguments"];
    let caller = &params["caller"];
    match name {
        "get_message" => {
            let id = args["id"].as_str().filter(|s| !s.is_empty())?;
            let wait_secs = args["wait"].as_u64().unwrap_or(0).min(20);
            let rec = bridge.wait_for_reply(id, Duration::from_secs(wait_secs))?;
            Some(Ok(command_record_to_tool_json(&rec)))
        }
        "send_message" => {
            let to = args["to"].as_str()?;
            let (agent_id, native_session_id) = split_custom_session(to)?;
            if !bridge.is_connected(agent_id) {
                return None;
            }
            let text = match args["text"].as_str().filter(|s| !s.is_empty()) {
                Some(t) => t.to_owned(),
                None => return Some(Err("text is required".into())),
            };
            let attachments = match parse_attachment_paths(args).and_then(|p| load_attachments(&p))
            {
                Ok(list) => list,
                Err(error) => return Some(Err(error)),
            };
            let want_reply = args["require_reply"].as_bool().unwrap_or(false);
            let (outbound, inbound) = custom_flight(caller, agent_id, native_session_id, false);
            let from_label = outbound.from.clone();
            fly(outbound);
            let fly_done = Arc::clone(&fly);
            let on_reply: Arc<dyn Fn(&CommandRecord) + Send + Sync> = Arc::new(move |rec| {
                if rec.state == "replied" {
                    fly_done(inbound.clone());
                }
            });
            let started = match bridge.start_command_async(
                agent_id,
                BridgeCommand {
                    action: "send_message".into(),
                    session_id: Some(native_session_id.to_owned()),
                    text: Some(text),
                    title: None,
                    require_reply: false,
                    timeout_ms: None,
                    attachments,
                },
                &from_label,
                want_reply,
                default_wait,
                Some(on_reply),
            ) {
                Ok(rec) => rec,
                Err(error) => return Some(Err(error)),
            };
            let current = bridge
                .wait_command(&started.id, default_wait)
                .unwrap_or(started);
            Some(Ok(command_record_to_tool_json(&current)))
        }
        "start_session" => {
            let client = args["client"].as_str()?;
            if !client.starts_with("custom-") || !bridge.is_connected(client) {
                return None;
            }
            let text = match args["text"].as_str().filter(|s| !s.is_empty()) {
                Some(t) => t.to_owned(),
                None => return Some(Err("text is required".into())),
            };
            let title = args["title"]
                .as_str()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(str::to_owned);
            let attachments = match parse_attachment_paths(args).and_then(|p| load_attachments(&p))
            {
                Ok(list) => list,
                Err(error) => return Some(Err(error)),
            };
            let want_reply = args["require_reply"].as_bool().unwrap_or(false);
            let (outbound, inbound) = custom_flight(caller, client, "", true);
            let from_label = outbound.from.clone();
            fly(outbound);
            let fly_done = Arc::clone(&fly);
            let on_reply: Arc<dyn Fn(&CommandRecord) + Send + Sync> = Arc::new(move |rec| {
                if rec.state == "replied" {
                    fly_done(inbound.clone());
                }
            });
            let started = match bridge.start_command_async(
                client,
                BridgeCommand {
                    action: "start_session".into(),
                    session_id: None,
                    text: Some(text),
                    title,
                    require_reply: false,
                    timeout_ms: None,
                    attachments,
                },
                &from_label,
                want_reply,
                default_wait,
                Some(on_reply),
            ) {
                Ok(rec) => rec,
                Err(error) => return Some(Err(error)),
            };
            let current = bridge
                .wait_command(&started.id, default_wait)
                .unwrap_or(started);
            Some(Ok(command_record_to_tool_json(&current)))
        }
        _ => None,
    }
}
