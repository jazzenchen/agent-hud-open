//! Each connection owns its outstanding JSON-RPC requests. Poll the same
//! held tickets as ACP without blocking the turn's command/notification loop.
use agent_hud_core::requests::{Requests, Ticket};
use serde_json::{json, Value};
use std::sync::mpsc::TryRecvError;

const ELICITATION: &str = "mcpServer/elicitation/request";
const COMMAND: &str = "item/commandExecution/requestApproval";
const FILE: &str = "item/fileChange/requestApproval";
const PERMISSIONS: &str = "item/permissions/requestApproval";
const QUESTION: &str = "item/tool/requestUserInput";

pub(in crate::delivery) struct Reply {
    pub ticket: String,
    pub rpc: Value,
    pub answered: bool,
    pub steer: Option<Value>,
}

struct Pending {
    rpc: Value,
    ticket: Ticket,
}

pub(in crate::delivery) struct Approvals {
    requests: Requests,
    thread: String,
    turn: String,
    // Desktop remains a responder. A passive subscriber must never answer
    // another kind of request or turn an expiring card into a denial.
    desktop: bool,
    pending: Vec<Pending>,
    files: std::collections::HashMap<String, String>,
}

impl Approvals {
    pub fn new(requests: Requests, thread: &str, turn: &str) -> Self {
        Self {
            requests,
            thread: thread.into(),
            turn: turn.into(),
            desktop: false,
            pending: Vec::new(),
            files: Default::default(),
        }
    }

    pub(super) fn desktop(requests: Requests, thread: &str, turn: &str) -> Self {
        let mut cards = Self::new(requests, thread, turn);
        cards.desktop = true;
        cards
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
        if p["turnId"] != self.turn || (self.desktop && rpc["method"] != ELICITATION) {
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
        let ticket = if self.desktop {
            view["hudOnly"] = json!(false);
            view["client"] = json!(agent_hud_agents::split::CODEX_DESKTOP);
            self.requests.register_native(id, view, now)
        } else {
            self.requests.register_native_held(id, view, now)
        };
        let Some(ticket) = ticket else {
            return false;
        };
        self.pending.push(Pending {
            // Only the envelope is needed to answer an empty form. Never
            // retain its raw tool arguments, turn metadata or persistence hints.
            rpc: if rpc["method"] == ELICITATION {
                json!({"id":rpc["id"],"method":ELICITATION})
            } else {
                rpc.clone()
            },
            ticket,
        });
        true
    }

    pub fn ready(&mut self) -> Option<Reply> {
        let mut i = 0;
        while i < self.pending.len() {
            let decision = match self.pending[i].ticket.response.try_recv() {
                Ok(value) => value,
                Err(TryRecvError::Empty) => {
                    i += 1;
                    continue;
                }
                Err(TryRecvError::Disconnected) => None,
            };
            let item = self.pending.remove(i);
            if self.desktop && decision.is_none() {
                continue;
            }
            let answer = decision.as_ref().unwrap_or(&Value::Null);
            // Only an explicit denial with instructions may submit text.
            // Bind it to this turn and never put it into the next-turn queue.
            let steer = answer["message"]
                .as_str()
                .map(str::trim)
                .filter(|text| {
                    item.rpc["method"] == ELICITATION
                        && answer["kind"] == "deny"
                        && !text.is_empty()
                })
                .map(|text| {
                    json!({"threadId":self.thread,"expectedTurnId":self.turn,
                    "input":[{"type":"text","text":text}]})
                });
            return Some(Reply {
                ticket: item.ticket.id,
                rpc: json!({"id":item.rpc["id"],"result":response(&item.rpc, answer)}),
                answered: decision.is_some(),
                steer,
            });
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
    if rpc["method"] == ELICITATION {
        return computer_use(p, now);
    }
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
            let mut keys = std::collections::HashSet::new();
            for q in p["questions"].as_array()? {
                let id = q["id"].as_str()?;
                if q["isSecret"] == true || id.trim().is_empty() || !keys.insert(id) {
                    return None;
                }
                let text = q["question"].as_str()?.trim();
                if text.is_empty() {
                    return None;
                }
                let options = match &q["options"] {
                    Value::Null => vec![],
                    Value::Array(options) => options
                        .iter()
                        .map(|o| {
                            let label = o["label"].as_str().filter(|s| !s.trim().is_empty())?;
                            Some(json!({"label":label,"description":o["description"].as_str()}))
                        })
                        .collect::<Option<Vec<_>>>()?,
                    _ => return None,
                };
                questions.push(json!({"id":id,"answerKey":id,"question":text,"header":q["header"].as_str(),
                    "allowsCustom":options.is_empty() || q["isOther"] == true,"options":options,"multiSelect":false}));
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
    let mut view = json!({"source":"codex","client":"codex","vendor":"Codex","sessionId":p["threadId"],
        "title":summary,"summary":summary,"toolName":tool,"kind":if question {"question"} else {"permission"},
        "hudOnly":true,"input":input,"detail":input,"cwd":p["cwd"],"createdAt":agent_hud_agents::iso(now),
        "allowsAlways":false,"questions":questions,"answersQuestion":question,"answersPlan":false,"plan":null,"suggestions":[]});
    if question {
        view["itemId"] = p["itemId"].clone();
        view["isBlocking"] = json!(p["isBlocking"] != false);
        view["allowsSkip"] = json!(true);
    }
    Some(view)
}

// This is Codex's empty, one-shot Computer Use consent form. An MCP URL,
// a challenge or even a form with one optional field needs its own client.
fn computer_use(p: &Value, now: i64) -> Option<Value> {
    let meta = &p["_meta"];
    if !agent_hud_agents::codex::brand::MANAGED
        .options
        .contains(&agent_hud_agents::brand::OptionKind::ComputerUse)
        || p["serverName"] != "cua_repl"
        || p["mode"] != "form"
        || meta["connector_id"] != "computer-use"
        || meta["codex_approval_kind"] != "mcp_tool_call"
        || p["requestedSchema"] != json!({"type":"object","properties":{}})
        || p.get("challenge").is_some()
        || p.get("url").is_some()
    {
        return None;
    }
    let message = p["message"].as_str()?.trim();
    let tool = meta["tool_name"].as_str()?;
    if message.is_empty()
        || message.len() > 4096
        || tool.is_empty()
        || tool.len() > 96
        || !tool.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
    {
        return None;
    }
    let detail = match meta["riskLevel"].as_str() {
        Some(risk @ ("low" | "medium" | "high" | "critical")) => format!("{tool} · {risk}"),
        _ => tool.to_owned(),
    };
    Some(
        json!({"source":"codex","client":"codex","vendor":"Codex","sessionId":p["threadId"],
        "computerUseTurnId":p["turnId"],"title":message,"summary":message,"toolName":"Computer Use",
        "kind":"permission","badge":"Computer Use","detail":detail,"input":detail,
        "hudOnly":true,"allowsAlways":false,"requiresHuman":true,
        "createdAt":agent_hud_agents::iso(now),"questions":[],"answersQuestion":false,
        "answersPlan":false,"plan":null,"suggestions":[]}),
    )
}

fn response(rpc: &Value, decision: &Value) -> Value {
    let allow = decision["kind"] == "allow";
    match rpc["method"].as_str() {
        Some(ELICITATION) => json!({
            "action": if allow { "accept" } else { "decline" },
            "content": if allow { json!({}) } else { Value::Null },
            "_meta": null
        }),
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
                    // The HUD omits skipped keys. The RPC carries an empty
                    // answer list for each of those questions.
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
