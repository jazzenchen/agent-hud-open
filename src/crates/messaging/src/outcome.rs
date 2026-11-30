//! How a message stands, and the plain reasons and ids the tools return.
use super::*;

/// A local client's reason without its kind's wrapping: `Unavailable("…")`
/// reads as what is inside.
pub(crate) fn plain(reason: &str) -> String {
    match reason.split_once('(') {
        Some((kind, rest))
            if !kind.is_empty()
                && kind.chars().all(|c| c.is_ascii_alphabetic())
                && rest.ends_with(')') =>
        {
            let inner = &rest[..rest.len() - 1];
            serde_json::from_str::<String>(inner).unwrap_or_else(|_| inner.to_owned())
        }
        _ => match reason {
            "TimedOut" => "The client did not answer in time".into(),
            "AcceptanceUncertain" => "The client may have taken it; it was not confirmed".into(),
            "IdentityConflict" => "A different message already used this id".into(),
            other => other.into(),
        },
    }
}
pub(crate) fn refused(reason: &str) -> Value {
    json!({"state":"refused","reason":reason})
}
pub(crate) fn check_text(text: &str, language: Language) -> Option<String> {
    if text.trim().is_empty() {
        return Some(words::empty(language));
    }
    if text.trim_start().starts_with(PHONE_TAG) {
        return Some(words::phone_tag(language));
    }
    None
}
pub(crate) fn message_id() -> String {
    format!("m-{}", &uuid::Uuid::new_v4().simple().to_string()[..12])
}
pub(crate) fn provider(client: &str) -> Provider {
    Provider::parse(client).unwrap_or(Provider::Codex)
}
/// How a message stands from its delivery receipt alone.
pub(crate) fn delivered(state: DeliveryState) -> &'static str {
    use DeliveryState::*;
    match state {
        Waiting | Queued | CancelRequested => "queued",
        Taken => "taken",
        Started | Steered => "started",
        Refused | Failed | Cancelled | Interrupted => "refused",
        Expired => "expired",
        Uncertain => "uncertain",
    }
}
pub(crate) fn delivered_or_refused(state: DeliveryState) -> &'static str {
    match delivered(state) {
        "taken" | "started" => "queued",
        other => other,
    }
}

/// What a sending call answered when it sent `message`, as it stands now.
pub(crate) fn receipt(message: &Message) -> Value {
    let mut answer = json!({
        "state": message.state,
        "reason": message.reason,
    });
    if message.kind == Kind::Start {
        answer["sessionId"] = match message.to.session_id.as_str() {
            "" => Value::Null,
            session => session.into(),
        };
    }
    if let Some(route) = &message.mausbot_route {
        answer["messageId"] = json!(message.id);
        answer["mausbot"] = json!({"origin":message.from.session_id,"reply":route.reply});
    }
    answer
}

/// What a sending call tells its agent: `delivered` true once Agent HUD
/// handed the words over (queued, steered, or a session started with them),
/// with a reason when they still wait for the client to open the session,
/// false with the reason when nothing was sent, null with the reason when the
/// client may have taken them without saying so. A started session's id when
/// known. When the other side answers is its own affair: nothing here waits
/// for it or reads it.
pub(crate) fn handed(result: Value) -> Value {
    let delivered = match result["state"].as_str() {
        Some("refused") => Value::Bool(false),
        Some("uncertain") => Value::Null,
        _ => Value::Bool(true),
    };
    let mut answer = json!({ "delivered": delivered });
    // A queued message that waits for its client to open the session says
    // so, as a refused or uncertain one says why (Open #154).
    if !result["reason"].is_null() {
        answer["reason"] = result["reason"].clone();
    }
    if !result["sessionId"].is_null() {
        answer["sessionId"] = result["sessionId"].clone();
    }
    if !result["mausbot"].is_null() {
        answer["messageId"] = result["messageId"].clone();
        answer["mausbot"] = result["mausbot"].clone();
    }
    answer
}

/// The journal's state and reason for a send's receipt.
pub(crate) fn send_outcome(
    receipt: &std::result::Result<agent_hud_platform::delivery::Receipt, String>,
    steer: bool,
    client: &str,
    language: Language,
) -> (&'static str, Option<String>) {
    match receipt {
        Ok(receipt) if receipt.state == DeliveryState::Steered => ("steered", None),
        Ok(receipt)
            if receipt
                .reason
                .as_deref()
                .is_some_and(|reason| reason.contains(delivery::NO_TURN_TO_STEER)) =>
        {
            ("refused", Some(words::no_turn_to_steer(language)))
        }
        // Nothing that takes a steer answers for this Codex thread: say what
        // the sender can do instead of naming a socket (#178).
        Ok(receipt)
            if steer
                && client == "codex"
                && receipt.state == DeliveryState::Failed
                && receipt
                    .reason
                    .as_deref()
                    .is_some_and(|reason| reason.starts_with("Unavailable(")) =>
        {
            ("refused", Some(words::steer_codex_unanswered(language)))
        }
        Ok(receipt) => (
            delivered_or_refused(receipt.state),
            receipt.reason.as_deref().map(plain),
        ),
        Err(error) => ("refused", Some(plain(error))),
    }
}
