//! Messages that wait for the person: what their sender is told, and why one
//! waits, as the person reads it.
use super::super::held::Outcome;
use super::super::journal::Party;
use agent_hud_core::l10n::{fill, tr_in, Language};
use serde_json::Value;

/// To the sender: its message went nowhere, and the person has it.
pub fn held(language: Language, reason: &str) -> String {
    let text = tr_in(language, "Nothing was sent. The message waits in Agent HUD for the user to decide: do not send it again, and you are told what they choose.");
    format!("{reason} {text}").trim().to_owned()
}
/// To the sender: its message is queued, and its recipient takes nothing.
pub fn held_queued(language: Language, reason: &str) -> String {
    let text = tr_in(language, "Agent HUD also shows it to the user, who can cancel it or, once it expires, send it: do not send it again yourself.");
    format!("{reason} {text}").trim().to_owned()
}
pub fn held_expired(language: Language, client: &str) -> String {
    fill(
        &tr_in(
            language,
            "{{client}} did not take it within an hour. It won't be sent automatically.",
        ),
        &[("client", &super::client(client))],
    )
}
pub fn held_unsure(language: Language) -> String {
    tr_in(language, "It may have gone in, but nothing confirmed it. Look in the session; Agent HUD will not send it again.")
}
/// One the person sent, as the app stopped: its channel has it.
pub fn held_in_queue(language: Language) -> String {
    tr_in(
        language,
        "It is in the session's queue and goes in when the session can take it.",
    )
}
/// The app stopped before it sent what the person chose to send.
pub fn held_stopped(language: Language) -> String {
    tr_in(
        language,
        "Agent HUD stopped before it was sent. Nothing went in.",
    )
}
/// A click on a message that is no longer there.
pub fn held_gone(language: Language) -> String {
    tr_in(
        language,
        "This message was already delivered or handled elsewhere.",
    )
}
/// A takeover that did not happen: another program took the session
/// meanwhile, or its client refused.
pub fn not_taken(snapshot: &Value) -> String {
    let language = crate::snapshot::language(snapshot);
    tr_in(
        language,
        "Agent HUD couldn't take this session over. Close it in the other program and try again.",
    )
}
/// To the sender: the session it wrote to is archived, and stayed so.
pub(crate) fn still_archived(language: Language) -> String {
    tr_in(
        language,
        "This session is archived, and Agent HUD couldn't restore it, so nothing was sent.",
    )
}
/// A click on something a message no longer offers.
pub fn held_changed(language: Language) -> String {
    tr_in(
        language,
        "This can't be done any more. Look at the message again.",
    )
}
/// Why a message the person cancelled went nowhere.
pub fn held_cancelled(language: Language) -> String {
    tr_in(
        language,
        "The user cancelled it in Agent HUD, so it was not delivered.",
    )
}
/// A withdrawal that came too late.
pub fn held_taken(language: Language) -> String {
    tr_in(
        language,
        "The session had already taken this message, so it can't be cancelled.",
    )
}

/// Why a message turned down with `reason` waits. A steer's reason tells its
/// sender to queue the words instead, which is the person's choice now.
pub fn held_because(language: Language, reason: String) -> String {
    if reason == super::no_turn_to_steer(language) {
        tr_in(
            language,
            "It was meant for a turn in progress, and none was running.",
        )
    } else {
        reason
    }
}

/// The bubble's code for a refusal its sender was told in `reason`, where
/// the delivery code alone would say less (`held_because`).
pub fn held_code(language: Language, reason: Option<&str>) -> Option<&'static str> {
    use super::super::held::shown;
    let reason = reason?;
    if reason == super::no_turn_to_steer(language) {
        Some(shown::NO_TURN)
    } else if pinned(language, reason) {
        Some(shown::NOT_CHOSEN)
    } else {
        None
    }
}

/// Whether `reason` begins with a sentence a choice of one engine gives
/// (`pick::Reason::words_for`): the person's own setting kept it out.
fn pinned(language: Language, reason: &str) -> bool {
    use agent_hud_platform::brand::model::{pick::Reason, Kind};
    let reasons = [
        Reason::ChosenCannot,
        Reason::NotChosen,
        Reason::Off,
        Reason::NothingReady,
        Reason::NotOurs,
    ];
    let kinds = [Kind::Desktop, Kind::Ide, Kind::Cli];
    reasons.iter().any(|why| {
        kinds.iter().any(|kind| {
            let said = tr_in(language, why.words_for(Some(*kind)));
            reason.starts_with(said.as_str())
        })
    })
}

/// What a sender is told once the person decided: each message's id, where
/// it was going and what they chose.
pub fn told(language: Language, id: &str, told: &[(&str, &Party, Outcome)]) -> String {
    let label = fill(
        &tr_in(language, "[Agent HUD · notice · {{id}}]"),
        &[("id", &id)],
    );
    let mut lines = vec![tr_in(
        language,
        "The user decided about messages you sent that were waiting for them:",
    )];
    for (id, to, outcome) in told {
        let line = match outcome {
            Outcome::Sent => tr_in(language, "{{id}} to {{client}}: sent"),
            Outcome::Cancelled => tr_in(
                language,
                "{{id}} to {{client}}: cancelled, so it was not delivered",
            ),
            Outcome::Unsure => tr_in(
                language,
                "{{id}} to {{client}}: let go; nothing confirmed whether it was delivered",
            ),
        };
        let client = super::client(&to.client);
        lines.push(format!(
            "- {}",
            fill(&line, &[("id", id), ("client", &client)])
        ));
    }
    lines.push(tr_in(
        language,
        "Do not send any of them again unless the user asks. This notice needs no reply.",
    ));
    format!("{label}\n\n{}", lines.join("\n"))
}

#[cfg(test)]
mod pin_tests {
    use super::*;

    /// A refusal that names the person's choice of one engine shows as
    /// that choice in the bubble, in any language it was told in.
    #[test]
    fn a_refusal_by_the_chosen_engine_shows_as_the_choice() {
        let told = "Only the desktop app is chosen for this agent in Settings, and this session belongs to another app of it. Nothing was sent.";
        assert_eq!(held_code(Language::En, Some(told)), Some("notChosen"));
        let other = "Claude can't take messages in this session right now.";
        assert_eq!(held_code(Language::En, Some(other)), None);
    }
}
