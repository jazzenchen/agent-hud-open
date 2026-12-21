//! Each connection owns its outstanding JSON-RPC requests. Poll the same
//! held tickets as ACP without blocking the turn's command/notification loop.
use agent_hud_core::requests::{Requests, Ticket};
use serde_json::{json, Value};
use std::sync::mpsc::TryRecvError;

const COMMAND: &str = "item/commandExecution/requestApproval";
const FILE: &str = "item/fileChange/requestApproval";
const PERMISSIONS: &str = "item/permissions/requestApproval";
const QUESTION: &str = "item/tool/requestUserInput";

struct Pending {
    rpc: Value,
    ticket: Ticket,
}

pub(in crate::delivery) struct Approvals {
    requests: Requests,
    thread: String,
    turn: String,
    pending: Vec<Pending>,
    files: std::collections::HashMap<String, String>,
}

impl Approvals {
    pub fn new(requests: Requests, thread: &str, turn: &str) -> Self {
        Self {
            requests,
            thread: thread.into(),
            turn: turn.into(),
            pending: Vec::new(),
            files: Default::default(),
        }
    }

    pub fn receive(&mut self, rpc: &Value) -> bool {
        let p = &rpc["params"];
        if p["threadId"] != self.thread {
            return false;
        }
        if rpc["method"] == "serverRequest/resolved" {
            self.pending.retain(|item| {
                if item.rpc["id"] != p["requestId"] {
                    return true;
                }
                self.requests.cancel(&item.ticket.id);
                false
            });
            return true;
        }
        if p["turnId"] != self.turn {
            return false;
        }
        // Codex names the affected files on the item, not the approval.
        // Keep paths only; the diff itself need not travel to a phone.
        if rpc.get("id").is_none() {
            let (id, changes) = match rpc["method"].as_str() {
                Some("item/started") => (&p["item"]["id"], &p["item"]["changes"]),
                Some("item/fileChange/patchUpdated") => (&p["itemId"], &p["changes"]),
                _ => return false,
            };
            if let (Some(id), Some(changes)) = (id.as_str(), changes.as_array()) {
                let paths = changes
                    .iter()
                    .filter_map(|c| c["path"].as_str())
                    .collect::<Vec<_>>()
                    .join(
                        "
",
                    );
                self.files.insert(id.into(), paths);
            }
            return true;
        }
        if !(rpc["id"].is_string() || rpc["id"].is_number()) {
            return false;
        }
        if self.pending.iter().any(|item| item.rpc["id"] == rpc["id"]) {
            return true;
        }
        let now = crate::hooks::now_ms();
        let Some(mut view) = card(rpc, now) else {
            return false;
        };
        if rpc["method"] == FILE {
            if let Some(paths) = p["itemId"]
                .as_str()
                .and_then(|id| self.files.remove(id))
                .filter(|s| !s.is_empty())
            {
                let detail = match p["grantRoot"].as_str() {
                    Some(root) => format!("{root}\n{paths}"),
                    None => paths,
                };
                view["input"] = json!(detail);
                view["detail"] = json!(detail);
            }
        }
        let id = format!("codex:{}:{}", self.thread, uuid::Uuid::new_v4().simple());
        let Some(ticket) = self.requests.register_native_held(id, view, now) else {
            return false;
        };
        self.pending.push(Pending {
            rpc: rpc.clone(),
            ticket,
        });
        true
    }

    pub fn ready(&mut self) -> Option<(String, Value, bool)> {
        for (i, item) in self.pending.iter().enumerate() {
            let decision = match item.ticket.response.try_recv() {
                Ok(value) => value,
                Err(TryRecvError::Empty) => continue,
                Err(TryRecvError::Disconnected) => None,
            };
            let item = self.pending.remove(i);
            let result = response(&item.rpc, decision.as_ref().unwrap_or(&Value::Null));
            return Some((
                item.ticket.id,
                json!({"id":item.rpc["id"],"result":result}),
                decision.is_some(),
            ));
        }
        None
    }

    pub fn delivered(&self, id: &str, ok: bool) {
        self.requests.note_native_delivery(
            id,
            "codex",
            &self.thread,
            if ok { "confirmed" } else { "failed" },
            None,
            crate::hooks::now_ms(),
        );
    }
}

impl Drop for Approvals {
    fn drop(&mut self) {
        for item in self.pending.drain(..) {
            self.requests.cancel(&item.ticket.id);
        }
    }
}

fn card(rpc: &Value, now: i64) -> Option<Value> {
    let p = &rpc["params"];
    let mut questions = Vec::new();
    let (tool, detail) = match rpc["method"].as_str()? {
        COMMAND => {
            if let Some(options) = p["availableDecisions"].as_array() {
                if !options.contains(&json!("accept"))
                    || !(options.contains(&json!("decline")) || options.contains(&json!("cancel")))
                {
                    return None;
                }
            }
            (
                "Shell",
                ["command", "networkApprovalContext", "additionalPermissions"],
            )
        }
        FILE => ("FileChange", ["grantRoot", "itemId", "cwd"]),
        PERMISSIONS if p["permissions"].is_object() => {
            ("Permissions", ["permissions", "cwd", "environmentId"])
        }
        QUESTION => {
            for q in p["questions"].as_array()? {
                if q["isSecret"] == true {
                    return None;
                }
                let id = q["id"].as_str()?;
                questions.push(json!({"id":id,"answerKey":id,"question":q["question"].as_str()?,"header":q["header"],"options":q["options"].as_array().cloned().unwrap_or_default(),"multiSelect":false}));
            }
            if questions.is_empty() {
                return None;
            }
            ("AskUserQuestion", ["questions", "cwd", "itemId"])
        }
        _ => return None,
    };
    let summary = questions
        .first()
        .and_then(|q| q["question"].as_str())
        .or_else(|| p["reason"].as_str())
        .filter(|s| !s.is_empty())
        .unwrap_or(tool);
    let input = detail
        .iter()
        .filter_map(|key| p.get(key).filter(|v| !v.is_null()))
        .map(|v| {
            v.as_str()
                .map(str::to_owned)
                .unwrap_or_else(|| v.to_string())
        })
        .collect::<Vec<_>>()
        .join("\n");
    let question = !questions.is_empty();
    Some(
        json!({"source":"codex","client":"codex","vendor":"Codex","sessionId":p["threadId"],
        "title":summary,"summary":summary,"toolName":tool,"kind":if question {"question"} else {"permission"},
        "hudOnly":true,"input":input,"detail":input,"cwd":p["cwd"],"createdAt":agent_hud_agents::iso(now),
        "allowsAlways":false,"questions":questions,"answersQuestion":question,"answersPlan":false,"plan":null,"suggestions":[]}),
    )
}

fn response(rpc: &Value, decision: &Value) -> Value {
    let allow = decision["kind"] == "allow";
    match rpc["method"].as_str() {
        Some(PERMISSIONS) => {
            json!({"permissions":if allow {rpc["params"]["permissions"].clone()} else {json!({})},"scope":"turn"})
        }
        Some(QUESTION) => {
            let mut answers = json!({});
            if decision["kind"] == "answer" {
                for q in rpc["params"]["questions"].as_array().into_iter().flatten() {
                    let Some(key) = q["id"].as_str() else {
                        continue;
                    };
                    let given = &decision["answers"][key];
                    let mut values = given["selected"].as_array().cloned().unwrap_or_default();
                    if let Some(text) = given["custom"].as_str().filter(|s| !s.is_empty()) {
                        values.push(json!(text));
                    }
                    answers[key] = json!({"answers":values});
                }
            }
            json!({"answers":answers})
        }
        Some(COMMAND)
            if !allow
                && rpc["params"]["availableDecisions"]
                    .as_array()
                    .is_some_and(|options| !options.contains(&json!("decline"))) =>
        {
            json!({"decision":"cancel"})
        }
        _ => json!({"decision": if allow {"accept"} else {"decline"}}),
    }
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod live;
