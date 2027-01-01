//! Clients' permission requests over ACP as the HUD's approval cards. The
//! card is shown whatever the person set for answering the client in the HUD
//! (`hudOnly`): a turn Agent HUD runs over ACP has no window of the client's
//! to answer it in. What a client's definition says of its requests
//! (`agents::acp::Acp`) decides which answers a card offers and whether
//! approving automatically may answer it.
use super::defined;
use crate::acp::{ChoiceKind, Interaction, PermissionAsk, Permissions, Withdrawn};
use agent_hud_core::requests::Requests;
use serde_json::{json, Value};
use std::{sync::mpsc::RecvTimeoutError, time::Duration};

/// How much of a call's input a card shows.
const DETAIL_LIMIT: usize = 2_000;

/// Puts each request on a card that waits the time the person set
/// (`approvalWaitMinutes`). Auto-approval applies as to any card.
pub struct Cards {
    requests: Requests,
}

impl Cards {
    pub fn new(requests: Requests) -> Self {
        Self { requests }
    }
}

impl Permissions for Cards {
    /// The option for the person's answer: allow once, always or deny once.
    /// One left unanswered within the wait time is turned down once (the
    /// owner's choice); where the agent offers no such option, the request
    /// is cancelled.
    fn ask(&self, ask: PermissionAsk, withdrawn: Withdrawn) -> Option<String> {
        let card_id = uuid::Uuid::new_v4().simple();
        let id = format!("acp:{}:{}:{card_id}", ask.client, ask.session);
        let now = crate::hooks::now_ms();
        let mut view = card(&ask, now);
        if let Some(interaction) = ask.interaction {
            if ask.client != "grok-cli" {
                return None;
            }
            view["detail"] = Value::Null;
            view["input"] = json!("");
            match interaction {
                Interaction::Question => {
                    let questions = agent_hud_agents::grok::acp::questions(&ask.input)?;
                    view["kind"] = json!("question");
                    view["questions"] = json!(questions);
                    view["answersQuestion"] = json!(true);
                }
                Interaction::Plan => {
                    // exit_plan_mode is a real decision even when plan.md is empty.
                    view["kind"] = json!("plan");
                    view["plan"] = match &ask.input {
                        Value::String(s) if !s.trim().is_empty() => json!(s),
                        Value::Null | Value::String(_) => json!(agent_hud_core::l10n::tr(
                            "Grok has not written a plan. Approval lets it start work without one.",
                        )),
                        _ => return None,
                    };
                    view["answersPlan"] = json!(true);
                }
            }
        }
        let ticket = self.requests.register_native_held(id.clone(), view, now)?;
        let decision = loop {
            match ticket.response.recv_timeout(Duration::from_millis(100)) {
                Ok(decision) => break decision,
                Err(RecvTimeoutError::Timeout) if withdrawn.is_withdrawn() => {
                    self.requests.cancel(&id);
                    return None;
                }
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => break None,
            }
        };
        let answered = decision.is_some();
        let chosen = match ask.interaction {
            Some(Interaction::Question) => decision
                .as_ref()
                .and_then(|d| agent_hud_agents::grok::acp::answers(&ask.input, d))
                .map(|v| v.to_string()),
            Some(Interaction::Plan) => decision
                .as_ref()
                .and_then(agent_hud_agents::grok::acp::plan)
                .map(|v| v.to_string()),
            None => permission(&ask, decision.as_ref()),
        };
        if answered {
            let (delivery, reason) = if chosen.is_some() {
                ("confirmed", None)
            } else {
                (
                    "failed",
                    Some(
                        "The request offered no way to give this answer once, so it was cancelled"
                            .to_owned(),
                    ),
                )
            };
            let (session, now) = (hud_session(&ask), crate::hooks::now_ms());
            self.requests
                .note_native_delivery(&id, &ask.client, &session, delivery, reason, now);
        }
        chosen
    }
}

fn permission(ask: &PermissionAsk, decision: Option<&Value>) -> Option<String> {
    let wanted = match decision.and_then(|d| d["kind"].as_str()) {
        Some("allow") => ChoiceKind::AllowOnce,
        // The card takes "always" only where it may be given.
        Some("always") if allows_always(ask) => ChoiceKind::AllowAlways,
        _ => ChoiceKind::RejectOnce,
    };
    let chosen = ask.options.iter().find(|option| option.kind == wanted);
    chosen.map(|option| option.id.clone())
}

/// Whether the person may answer `ask` with the client's "always": it
/// offers one, and its definition lets Agent HUD give it
/// (`agents::acp::Acp::always`).
fn allows_always(ask: &PermissionAsk) -> bool {
    let offered = |option: &crate::acp::PermissionChoice| option.kind == ChoiceKind::AllowAlways;
    defined(&ask.client).is_none_or(|(_, acp)| acp.always) && ask.options.iter().any(offered)
}

/// Whether `ask` is a question of the client's to the person, by its
/// definition (`agents::acp::Acp::question`): no rule answers one.
fn is_question(ask: &PermissionAsk) -> bool {
    let call = ask.call.as_deref().unwrap_or_default();
    defined(&ask.client).is_some_and(|(_, acp)| (acp.question)(call))
}

/// The session as Agent HUD keeps it.
fn hud_session(ask: &PermissionAsk) -> String {
    defined(&ask.client).map_or_else(
        || ask.session.clone(),
        |(_, acp)| (acp.session)(&ask.session),
    )
}

/// The HUD's card for `ask`: its title, and the call's command, file or
/// address (else its whole input) as the detail.
fn card(ask: &PermissionAsk, now: i64) -> Value {
    let agent = defined(&ask.client).map_or(ask.client.as_str(), |(agent, _)| agent.name);
    let title = [Some(ask.title.as_str()), ask.kind.as_deref()]
        .into_iter()
        .flatten()
        .find(|text| !text.trim().is_empty())
        .unwrap_or(agent)
        .to_owned();
    let subject = ["command", "file_path", "path", "url"]
        .into_iter()
        .find_map(|key| ask.input[key].as_str());
    let detail = match (&ask.input, subject) {
        (_, Some(subject)) => Some(subject.to_owned()),
        (Value::Null, None) => None,
        (Value::String(text), None) => Some(text.clone()),
        (input, None) => Some(input.to_string()),
    }
    .map(|text| text.chars().take(DETAIL_LIMIT).collect::<String>());
    let always = allows_always(ask);
    // A question is no permission, so that approving automatically never
    // answers it (`Requests::register_native_held`). Its card names no
    // answers, as the protocol has none for one: the person can only leave
    // it, which turns the request down.
    let kind = if is_question(ask) {
        "question"
    } else {
        "permission"
    };
    json!({
        "source": ask.client,
        // Agent HUD drives the command line, whose id is its agent's: the
        // agent's other clients' switches say nothing of it.
        "client": ask.client,
        "vendor": agent,
        "sessionId": hud_session(ask),
        "title": title,
        "summary": title,
        "toolName": ask.kind.clone().unwrap_or_default(),
        "kind": kind,
        "hudOnly": true,
        "input": detail.clone().unwrap_or_default(),
        "detail": detail,
        "cwd": null,
        "createdAt": agent_hud_agents::iso(now),
        "allowsAlways": always,
        "questions": [],
        "answersQuestion": false,
        "answersPlan": false,
        "plan": null,
        "suggestions": [],
    })
}
