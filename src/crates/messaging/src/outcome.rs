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
        "id": message.id,
        "code": message.code,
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

/// Queuing and keeping do not confirm receipt. A client whose outcome
/// is uncertain must never lead the agent to retry blindly.
pub(super) fn delivery_confirmed(state: &str) -> Value {
    match state {
        "taken" | "started" | "steered" => json!(true),
        "uncertain" => Value::Null,
        _ => json!(false),
    }
}

pub(crate) fn handed(mut result: Value) -> Value {
    let delivered = delivery_confirmed(result["state"].as_str().unwrap_or_default());
    if let Some(fields) = result.as_object_mut() {
        fields.retain(|key, value| !value.is_null() && (key != "waitsForUser" || value == true));
        fields.insert("delivered".into(), delivered);
    }
    result
}

pub(crate) fn refused(reason: &str) -> Value {
    json!({"state":"refused","reason":reason})
}
/// A refusal of an agent's sending call, with its code for a product's store
/// and the caller.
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
                // A channel can take a prompt into its own queue and still
                // drop it before it enters the turn. Keep tracking the draft.
                match receipt.state {
                    DeliveryState::Taken if receipt.provider.queues_in_channel() => "queued",
                    other => delivered(other),
                },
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
