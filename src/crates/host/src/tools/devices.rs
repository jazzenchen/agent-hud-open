//! Optional product transport. Incoming calls end at local owners and cannot forward again.
use super::*;
use crate::extension::Query;

pub(super) fn catalog(snapshot: &Value, installed: bool) -> Value {
    let mut result = AgentMessages::tools(snapshot);
    if !installed {
        return result;
    }
    let Some(tools) = result["tools"].as_array_mut().filter(|t| !t.is_empty()) else {
        return result;
    };
    for tool in &mut *tools {
        let name = tool["name"].as_str().unwrap_or_default();
        if !matches!(
            name,
            "list_sessions"
                | "list_models"
                | "start_session"
                | "send_message"
                | "list_messages"
                | "get_message"
        ) {
            continue;
        }
        let sending = matches!(name, "start_session" | "send_message");
        if name == "start_session" {
            tool["inputSchema"]["properties"]["permission"]["description"] = json!(
                "Local only. Remote starts always use the target client’s default permission."
            );
        }
        if tool["name"] == "send_message" {
            tool["description"] = json!(tool["description"]
                .as_str()
                .unwrap_or_default()
                .replace("on this computer", "on the chosen device"));
        }
        let fields = &mut tool["inputSchema"]["properties"];
        fields["device"] = json!({"type":"string","minLength":1,"description":"Exact id from list_devices. Omit for this computer. Use the same device for message queries."});
        if sending {
            fields["requestId"] = json!({"type":"string","minLength":1,"description":"Required for remote sends. Unique per task, reuse unchanged on retry. Collect replies with get_message on that device."});
        }
    }
    tools.push(json!({"name":"list_devices","description":"List registered Agent HUD computers. LAN and Tailscale do not require a seat. Use list_sessions on the selected device before sending user-authorized work.","readOnly":true,"inputSchema":{"type":"object","properties":{},"required":[],"additionalProperties":false}}));
    result
}

pub(super) fn local_target(mut params: Value) -> Value {
    if params["arguments"]["device"] == "local" {
        params["arguments"]
            .as_object_mut()
            .unwrap()
            .remove("device");
    }
    params
}

pub(super) fn dispatch(
    route: Option<&Query>,
    params: &Value,
    snapshot: &Value,
) -> Option<Result<Value, String>> {
    let args = &params["arguments"];
    let name = params["name"].as_str()?;
    if name != "list_devices" && args.get("device").is_none() {
        return args
            .get("requestId")
            .map(|_| Err("Remote requestId requires a device".into()));
    }
    Some((|| {
        if !super::channel_wanted(&snapshot["settings"]) {
            return Err("Local tools are disabled".into());
        }

        if matches!(name, "send_message" | "start_session") {
            let caller = &params["caller"];
            if let (Some(client), Some(id)) =
                (caller["client"].as_str(), caller["sessionId"].as_str())
            {
                if agent_hud_messaging::find_in(snapshot, client, id)
                    .is_some_and(|s| !s["parentId"].is_null())
                {
                    return Err("Only a main session can send remote messages".into());
                }
            }
        }
        route.ok_or("Device transport unavailable")?(name, params.clone())
    })())
}

use agent_hud_messaging::{Flight, Fly};
use std::collections::VecDeque;

impl ToolsChannel {
    pub(crate) fn flight_publisher(&self) -> Fly {
        let app = self.app.clone();
        let devices = Arc::downgrade(&self.devices);
        Arc::new(move |mut flight| {
            for end in [&mut flight.from, &mut flight.to] {
                if let Some(id) = end.strip_prefix("lan:") {
                    let rows = devices
                        .upgrade()
                        .and_then(|routes| routes.get()?("list_devices", Value::Null).ok());
                    let platform = rows
                        .as_ref()
                        .and_then(|r| r["devices"].as_array())
                        .and_then(|rows| rows.iter().find(|r| r["id"] == id))
                        .and_then(|r| r["platform"].as_str())
                        .unwrap_or("computer");
                    *end = format!("device:{platform}");
                }
            }
            crate::activity::publish(&app, "hud:flight", &flight);
        })
    }

    pub(crate) fn attach_devices(&self, route: Query) {
        let fly = self.flight_publisher();
        let recent = Mutex::new(VecDeque::new());
        let _ = self.devices.set(Arc::new(move |name, params| {
            if !matches!(name, "send_message" | "start_session" | "get_message") {
                return route(name, params);
            }
            let caller = params["caller"].clone();
            let again = params["arguments"]["again"] == true;
            let result = route(name, params)?;
            let flights = remote_flights(
                name,
                &caller,
                &result,
                again,
                &mut recent.lock().unwrap_or_else(PoisonError::into_inner),
            );
            for flight in flights {
                fly(flight);
            }
            Ok(result)
        }));
    }
}

// The target already animates its own delivery and kept reply. On the
// caller's HUD animate the send receipt and each newly collected reply once.
fn remote_flights(
    name: &str,
    caller: &Value,
    result: &Value,
    again: bool,
    recent: &mut VecDeque<(String, String)>,
) -> Vec<Flight> {
    let (Some(client), Some(session), Some(device)) = (
        caller["client"].as_str(),
        caller["sessionId"].as_str(),
        result["device"].as_str(),
    ) else {
        return vec![];
    };
    let incoming = name == "get_message";
    let rows = if incoming {
        if again {
            return vec![];
        }
        result["reply"]["replies"]
            .as_array()
            .map(Vec::as_slice)
            .unwrap_or_default()
    } else {
        std::slice::from_ref(result)
    };
    rows.iter()
        .filter_map(|r| {
            let key = (device.to_owned(), r["id"].as_str()?.to_owned());
            if recent.contains(&key) {
                return None;
            }
            if recent.len() >= 512 {
                recent.pop_front();
            }
            recent.push_back(key);
            let remote = format!("lan:{device}");
            let (from, to) = if incoming {
                (remote, client.to_owned())
            } else {
                (client.to_owned(), remote)
            };
            Some(Flight {
                lane: format!("{client}:{session}|lan:{device}"),
                from,
                to,
                from_left: true,
                falls: r["state"] == "refused",
                ..Default::default()
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn explicit_routes_fail_closed() {
        let snapshot = json!({"settings":{"agentMessages":true}});
        let mut call = json!({"name":"send_message","arguments":{"to":"a"}});
        assert!(dispatch(None, &call, &snapshot).is_none());
        call["arguments"]["device"] = json!("local");
        assert!(dispatch(None, &local_target(call.clone()), &snapshot).is_none());
        for device in [Value::Null, json!(""), json!("missing")] {
            call["arguments"]["device"] = device;
            assert!(dispatch(None, &call, &snapshot).unwrap().is_err());
        }
        assert!(catalog(&snapshot, true)["tools"]
            .as_array()
            .unwrap()
            .iter()
            .any(|t| t["name"] == "list_devices"));
        assert_eq!(catalog(&snapshot, false), AgentMessages::tools(&snapshot));
    }

    #[test]
    fn device_planes_follow_receipts_once() {
        let mut seen = VecDeque::new();
        let caller = json!({"client":"codex","sessionId":"local"});
        let sent = json!({"device":"pc","id":"one","state":"queued"});
        let out = remote_flights("send_message", &caller, &sent, false, &mut seen);
        assert_eq!(out[0].to, "lan:pc");
        assert_eq!(out[0].from, "codex");
        assert!(remote_flights("send_message", &caller, &sent, false, &mut seen).is_empty());
        let reply = json!({"device":"pc","id":"one","reply":{"replies":[{"id":"two"}]}});
        let back = remote_flights("get_message", &caller, &reply, false, &mut seen);
        assert_eq!(back[0].from, "lan:pc");
        assert_eq!(back[0].to, "codex");
        assert_eq!(out[0].lane, back[0].lane);
        assert!(remote_flights("get_message", &caller, &reply, true, &mut seen).is_empty());
        assert!(remote_flights("get_message", &caller, &sent, false, &mut seen).is_empty());
    }
}
