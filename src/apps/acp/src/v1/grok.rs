//! Grok sends these as reverse RPCs, not session/request_permission.
//! Keep reading the connection while a person answers or cancels.
use super::{shown, Agent, ConnectionTo, Error, Link, PermissionAsk, Responder, Unshown};
use crate::wire::Interaction;
use agent_client_protocol::{JsonRpcRequest, JsonRpcResponse};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

#[derive(Debug, Clone, Serialize, Deserialize, JsonRpcRequest)]
#[request(method = "_x.ai/ask_user_question", response = Reply)]
pub(super) struct Question(pub Value);

#[derive(Debug, Clone, Serialize, Deserialize, JsonRpcRequest)]
#[request(method = "_x.ai/exit_plan_mode", response = Reply)]
pub(super) struct Plan(pub Value);

#[derive(Debug, Clone, Serialize, Deserialize, JsonRpcResponse)]
pub(super) struct Reply(Value);

#[derive(Clone)]
pub(super) struct Prompts {
    link: Link,
    unshown: Unshown,
}

impl Prompts {
    pub fn new(link: &Link, unshown: &Unshown) -> Self {
        Self {
            link: link.clone(),
            unshown: unshown.clone(),
        }
    }

    pub fn forward(
        &self,
        mut request: Value,
        interaction: Interaction,
        responder: Responder<Reply>,
        cx: ConnectionTo<Agent>,
    ) -> Result<(), Error> {
        if &*self.link.client != "grok-cli" {
            return responder.respond_with_error(Error::method_not_found());
        }
        let Some(session) = request["sessionId"].as_str().filter(|id| !id.is_empty()) else {
            return responder.respond_with_error(Error::invalid_params());
        };
        shown(&self.unshown, session);
        let (title, field) = match interaction {
            Interaction::Question => ("AskUserQuestion", "questions"),
            Interaction::Plan => ("ExitPlanMode", "planContent"),
        };
        let ask = PermissionAsk {
            client: self.link.client.to_string(),
            session: session.to_owned(),
            interaction: Some(interaction),
            title: title.into(),
            kind: None,
            call: request["toolCallId"].as_str().map(str::to_owned),
            input: request[field].take(),
            options: Vec::new(),
        };
        let answered = self.link.ask(ask, responder.cancellation());
        cx.spawn(async move {
            let value = answered
                .await
                .and_then(|s| serde_json::from_str(&s).ok())
                .unwrap_or_else(|| json!({"outcome":"cancelled"}));
            let _ = responder.respond(Reply(value));
            Ok(())
        })
    }
}

/// In Grok, a second session/prompt would create a new turn. Interject
/// appends context to the existing turn, which alone closes the session.
#[derive(Debug, Clone, Serialize, Deserialize, JsonRpcRequest)]
#[request(method="_x.ai/interject",response=Reply)]
#[serde(rename_all = "camelCase")]
pub(super) struct Interject {
    pub session_id: String,
    pub text: String,
}

impl Reply {
    pub fn queued(&self) -> bool {
        self.0["result"]["status"] == "queued" && self.0["error"].is_null()
    }
}
