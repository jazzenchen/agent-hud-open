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
/// What a sending call answered when it sent `message`, as it stands now;
/// `waits` when the message waits for the user.
pub(crate) fn receipt(message: &Message, waits: bool, language: Language) -> Value {
    let mut answer = json!({
        "state": message.state,
        "reason": message.reason,
        "waitsForUser": waits,
    });
    if message.kind == Kind::Start {
        answer["sessionId"] = match message.to.session_id.as_str() {
            "" => Value::Null,
            session => session.into(),
        };
    }
    pick_up::pick_up_receipt(message, &mut answer, language);
    answer
}

/// What a sending call tells its agent: `delivered` true once Agent HUD
/// handed the words over (queued, steered, or a session started with them),
/// with a reason when they still wait for the client to open the session,
/// false with the reason when nothing was sent, null with the reason when the
/// client may have taken them without saying so. `waitsForUser` when the user
/// has the message to send or cancel (`held`), so its sender does not send it
/// again. A started session's id when known. When the other side answers is its own affair: nothing here waits
/// for it or reads it.
pub(crate) fn handed(result: Value) -> Value {
    let delivered = match result["state"].as_str() {
        Some("refused" | "held" | "cancelled") => Value::Bool(false),
        Some("uncertain") => Value::Null,
        _ => Value::Bool(true),
    };
    let mut answer = json!({ "delivered": delivered });
    // A queued message that waits for its client to open the session says
    // so, as a refused or uncertain one says why (Open #154).
    if !result["reason"].is_null() {
        answer["reason"] = result["reason"].clone();
    }
    if result["waitsForUser"] == true {
        answer["waitsForUser"] = true.into();
    }
    if !result["sessionId"].is_null() {
        answer["sessionId"] = result["sessionId"].clone();
    }
    for kept in ["id", "replies", "note", "replaced"] {
        if !result[kept].is_null() {
            answer[kept] = result[kept].clone();
        }
    }
    answer
}

pub(crate) fn refused(reason: &str) -> Value {
    json!({"state":"refused","reason":reason})
}
/// A refusal of an agent's sending call, with its code for a product's store
/// (`exchanges`); the agent is never told the code (`handed`).
pub(crate) fn refused_as(code: &str, reason: &str) -> Value {
    json!({"state":"refused","reason":reason,"code":code})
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

/// The code of why a delivery did not go in, or may not have, where the
/// journal says `state` of it.
pub(crate) fn delivery_code(
    receipt: &std::result::Result<agent_hud_platform::delivery::Receipt, String>,
    state: &str,
) -> Option<String> {
    use agent_hud_platform::delivery::undelivered;
    let code = match receipt {
        Ok(receipt) => undelivered::code(receipt).or_else(|| undelivered::waiting_code(receipt)),
        Err(_) => Some(undelivered::APP_PROBLEM),
    };
    code.or((state == "refused").then_some(undelivered::REFUSED))
        .map(str::to_owned)
}

/// The same for whatever was delivered, a start among it.
pub(crate) fn outcome_code(delivered: &Delivered, state: &str) -> Option<String> {
    match (delivered, state) {
        (Delivered::Sent(receipt) | Delivered::Queued(receipt, ..), _) => {
            delivery_code(receipt, state)
        }
        (Delivered::Started(_), "refused") => Some(reason::CANNOT_START.into()),
        (Delivered::Started(_), "uncertain") => Some(delivery::undelivered::MAY_HAVE_RUN.into()),
        (Delivered::Started(_), _) => None,
    }
}

/// Whether a delivery put its words into Codex's queue, and not into a
/// `codex exec` of their own.
pub(crate) fn in_codex_queue(delivered: &Delivered) -> bool {
    let (Delivered::Sent(receipt) | Delivered::Queued(receipt, ..)) = delivered else {
        return false;
    };
    receipt.as_ref().is_ok_and(|receipt| {
        receipt.provider == Provider::Codex && receipt.state == DeliveryState::Queued
    })
}

/// The journal's state and reason for a send's receipt.
pub(crate) fn send_outcome(
    receipt: &std::result::Result<agent_hud_platform::delivery::Receipt, String>,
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
        Ok(receipt) => match delivery::undelivered::waiting_code(receipt)
            .and_then(delivery::undelivered::held_by)
        {
            Some(holder) => ("queued", Some(words::held_elsewhere(language, holder))),
            None => (
                delivered_or_refused(receipt.state),
                receipt.reason.as_deref().map(plain),
            ),
        },
        Err(error) => ("refused", Some(plain(error))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A message waiting in a session another program holds is queued, with
    /// words naming that program for its sender and the code for screens.
    #[test]
    fn a_message_waiting_in_another_program_says_where() {
        use agent_hud_platform::delivery::{undelivered, Provider, Receipt};
        let receipt = |reason: &str| {
            Ok(Receipt {
                provider: Provider::Codex,
                session_id: "s".into(),
                thread_id: None,
                request_id: "r".into(),
                client_request_id: "agent-hud:r".into(),
                turn_id: None,
                channel: None,
                owner_client_id: None,
                state: DeliveryState::Queued,
                at_ms: 0,
                reason: Some(reason.into()),
            })
        };
        let named = receipt(&undelivered::held_elsewhere(Some("ChatGPT")));
        let (state, words) = send_outcome(&named, Language::En);
        assert_eq!(state, "queued");
        assert!(words
            .unwrap()
            .starts_with("ChatGPT has this Codex session open"));
        assert_eq!(
            delivery_code(&named, state).as_deref(),
            Some("heldElsewhere:ChatGPT")
        );
        let (_, words) = send_outcome(&receipt("heldElsewhere"), Language::En);
        assert!(words.unwrap().starts_with("Another program has"));
        let woken = receipt("Woke the thread in the Codex app");
        assert_eq!(delivery_code(&woken, "queued"), None);
    }

    #[test]
    fn a_start_reason_reads_as_words_not_as_a_client_error() {
        let other = plain("Rejected(\"Claude Code refused\")");
        assert_eq!(other, "Claude Code refused");
    }
}
