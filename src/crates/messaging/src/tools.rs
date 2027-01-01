//! Agent collaboration tools advertised by the host.
use super::*;

fn tool(
    name: &str,
    description: &str,
    read_only: bool,
    properties: Value,
    required: &[&str],
) -> Value {
    json!({"name":name, "description":description, "readOnly":read_only,
        "inputSchema":{"type":"object","properties":properties,"required":required,"additionalProperties":false}})
}

impl Messaging {
    pub fn session_tool() -> Value {
        tool("list_sessions",
            "Find sessions by client, project or search. Default recent includes live targets. active and all use the HUD index (requires HUD tools). delivery.status is available, unavailable or unknown, independent of state. Use deliverable true for confirmed targets. Follow nextOffset even after an empty filtered page. startFolders lists permitted folders and permissions.",
            true, json!({
                "client":{"type":"string","minLength":1,"description":"Agent or clientId, e.g. grok-cli or grok-build. Grok Build shares Cursor session IDs."},
                "search":{"type":"string"},
                "project":{"type":["string","null"],"description":"Exact project ID, null for no project."},
                "scope":{"type":"string","enum":["recent","active","all"]},
                "deliverable":{"type":"boolean","description":"true selects available, false selects unavailable. Omit to include unknown."},
                "agentPrioritized":{"type":"boolean","default":true,"description":"List desktop agent project folders first, newest within each group. Set false for newest overall."},
                "rootsOnly":{"type":"boolean","description":"Main sessions only by default."},
                "parentId":{"type":"string","minLength":1},
                "offset":{"type":"integer","minimum":0},
                "limit":{"type":"integer","minimum":1,"maximum":200}
            }), &[])
    }

    pub fn tools(preferences: &Preferences) -> Value {
        if !preferences.enabled {
            return json!({"tools":[]});
        }
        let (steering, delivery) = match preferences.steering {
            Steering::WhenAsked => ("Use delivery steer only when the user has explicitly asked you to put these words into that session's current turn. Never choose it on your own.", "Only when the user explicitly asked for it."),
            Steering::OnOwn => ("Use delivery steer when your words correct or change the work that session's turn is doing now. Keep it short. Queue new tasks and handoffs.", "Only for a short correction of the work in progress."),
            Steering::Always => ("You need not choose delivery steer. Agent HUD steers into a running turn when possible.", "Agent HUD chooses automatically, so leave it out."),
        };
        let ask = match preferences.replies {
            Replies::Never => "The recipient is not asked to reply.",
            Replies::WhenNeeded => {
                "The recipient is asked to reply only when you pass require_reply true."
            }
            Replies::Always => "Labelled messages request an answer automatically.",
        };
        let clients = Provider::ALL
            .into_iter()
            .filter(|provider| provider.abilities().starts == Starts::Agents)
            .map(Provider::as_str)
            .filter(|id| {
                delivery::Access::BUILT_IN
                    .closed(id, Use::Starts, By::Agent)
                    .is_none_or(|rule| !rule.opened_by.is_empty())
            })
            .collect::<Vec<_>>();
        let names = clients
            .iter()
            .map(|client| {
                if *client == "gemini" {
                    "Gemini Desktop"
                } else {
                    words::client_name(client)
                }
            })
            .collect::<Vec<_>>()
            .join(", ");
        let text = json!({"type":"string","minLength":1});
        let files = json!({
            "type": "array",
            "items": { "type": "string" },
            "description": "Optional local file paths to attach (supported by custom browser/local agent plugins)."
        });
        let mut send = json!({
            "to":{"type":"string","minLength":1,"description":"Exact target ID from list_sessions."},
            "text":text,
            "files":files,
            "delivery":{"type":"string","enum":["queue","steer"],"description":format!("Default queue starts a new turn when idle. steer interrupts an eligible turn. {delivery}")},
            "model":{"type":"string","description":"Only when the user asked for a model: an id or name from list_models. The session runs this message and the ones after it in that model. Use only when perMessage is true. Otherwise leave it out to keep the client's choice."},
            "replaces":{"type":"array","items":{"type":"string"},"description":"IDs of your pending messages to this same session to withdraw if possible. Check each replaced outcome."}
        });
        let mut start = json!({
            "client":{"type":"string","enum":clients},
            "text":text,
            "files":files,
            "folder":{"type":"string","description":"A folder from startFolders, or empty for none. Defaults to your session's project."},
            "model":{"type":"string","description":"Only when the user asked for a model: an id or name from list_models, for a client whose atStart is true. Left out, the session starts in its client's own choice."},
            "reasoningEffort":{"type":"string","description":"Only when the user asked: one of the model's supportedReasoningEfforts from list_models, for a client whose reasoningEffortAtStart is true. With no model, uses the client's listed default model."},
            "permission":{"type":"string","description":"Only when the user asked for one: a permission level id from the client's permissions in startFolders (list_sessions), as the client itself names its levels. Left out, the session starts in the client's own default (defaultPermission)."}
        });
        let mut reply = json!({"reply_to":{"type":"string","minLength":1,"description":"ID of the received message."},"text":text});
        let request = json!({"type":"boolean","description":"Request an answer to this message. Defaults to false."});
        if preferences.replies == Replies::WhenNeeded {
            send["require_reply"] = request.clone();
            start["require_reply"] = request.clone();
        }
        if preferences.replies != Replies::Never {
            reply["require_reply"] = request;
        }
        let receipt = "Check state and id with get_message. Queued, held or kept does not confirm delivery. Do not resend after a timeout without checking list_messages.";
        let tools = [
            Self::session_tool(),
            tool("list_models", "List model IDs, defaults, supported reasoning efforts and availability at start or per message. Only choose a model when the user asks.", true, json!({"client":{"type":"string","enum":models::clients().collect::<Vec<_>>(),"description":"One client. Leave out to list all."}}), &[]),
            tool("send_message", &format!("Send text to another session on this computer with user authorization. For a reply use reply_message. {ask} {steering} A steer always carries Agent HUD's label. {receipt}"), false, send, &["to","text"]),
            tool("start_session", &format!("Start a session with a first message in {names}. Choose a folder and permissions from list_sessions. {ask} {receipt}"), false, start, &["client","text"]),
            tool("reply_message", &format!("Answer a message you received. Agent HUD routes it back to its sender by reply_to. A reply requests no further answer by default. {receipt}"), false, reply, &["reply_to","text"]),
            tool("get_message", "Check one of this session's messages by id for delivery state, execution and reply. Explicit reply text is available in memory for up to one hour. A pickUp reply is returned once. Set again to reread it or wait up to 20 seconds for a new reply.", true, json!({
                "id":{"type":"string","minLength":1},
                "again":{"type":"boolean"},
                "wait":{"type":"integer","minimum":0,"maximum":MOST_WAIT_S}
            }), &["id"]),
            tool("list_messages", "List this session's sent and received message records from the past week, newest first. Defaults to both directions and 20 rows. Does not collect pending replies. Use get_message for a specific id.", true, json!({
                "direction":{"type":"string","enum":["sent","received","all"]},
                "limit":{"type":"integer","minimum":1,"maximum":100},
                "offset":{"type":"integer","minimum":0},
                "since":{"type":"integer","description":"Unix time in milliseconds, inclusive."}
            }), &[]),
        ];
        json!({"tools":tools})
    }
}
