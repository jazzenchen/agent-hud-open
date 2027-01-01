//! Why a message did not go into its session, as a short code that stays the
//! same across versions. A phone or the app puts it in people's words; the
//! receipt's own reason is for logs, never for the screen.
use super::{DeliveryState, Failure, Receipt};

/// The session did not take the message in time (about an hour); it may be
/// closed, or its client takes messages only when a turn ends.
pub const NOT_TAKEN: &str = "notTaken";
/// Sending messages to this client is switched off on the computer.
pub const MESSAGES_OFF: &str = "messagesOff";
/// Also match the reason persisted by earlier versions.
pub(super) const REOPENED: &str = "Another program opened the thread again";
pub(super) const MANAGED_BUSY: &str = "The managed session is busy";
pub(crate) const GEMINI_BUSY: &str = "Another Gemini message is in progress. Wait for its reply.";
pub const SESSION_BUSY: &str = "sessionBusy";
/// The client is not running, or does not have the session open.
pub const CLIENT_CLOSED: &str = "clientClosed";
/// The client is open, but this session goes on only there: Agent HUD
/// reaches it through a server that takes words only into the sessions
/// Agent HUD started with it (Antigravity's agy), and it did not start this
/// one. Nothing left for the client. Carried at the head of an
/// `Unavailable` failure's words: `notStartedHere: …`.
pub const NOT_STARTED_HERE: &str = "notStartedHere";
/// A conversation of Antigravity's apps, which only its local language
/// server reaches, and the person has that server's switch off (Settings →
/// Agents → Antigravity). Unlike `notStartedHere` it goes in once the switch
/// is on. Carried as `notStartedHere` is: `languageServerOff: …`.
pub const LANGUAGE_SERVER_OFF: &str = "languageServerOff";
/// The client turned the message down.
pub const REFUSED: &str = "refused";
/// The person's message was to take its session over, and the client would
/// not start it on Agent HUD's side (Claude Code in a folder it does not
/// trust); no program took the message either. Carried at the head of a
/// `Rejected` failure's words: `takeOverFailed: …`.
pub const TAKE_OVER_FAILED: &str = "takeOverFailed";
/// The client did not answer in time.
pub const TIMED_OUT: &str = "timedOut";
/// The client may have taken it; nothing confirmed either way.
pub const MAY_HAVE_RUN: &str = "mayHaveRun";
/// Withdrawn before the client took it.
pub const CANCELLED: &str = "cancelled";
/// Agent HUD itself could not hand the message over.
pub const APP_PROBLEM: &str = "macProblem";
/// Not a failure: the message waits in the queue of a session another
/// program has open (the ChatGPT app, a terminal's Codex), which takes it
/// once its own turn ends. A turn stopped there leaves it waiting until the
/// person goes on in that program. The code may name the program after a
/// colon: `heldElsewhere:ChatGPT`.
pub const HELD_ELSEWHERE: &str = "heldElsewhere";

/// A stop or a steer that went nowhere: the session's turn runs in another
/// program, where it is stopped or steered. May name that program after a
/// colon, as `heldElsewhere` does.
pub const TURN_ELSEWHERE: &str = "turnElsewhere";

/// The code of a stop or steer refused for a turn `holder` runs.
pub fn turn_elsewhere(holder: Option<&str>) -> String {
    match holder.map(str::trim).filter(|name| !name.is_empty()) {
        Some(name) => format!("{TURN_ELSEWHERE}:{name}"),
        None => TURN_ELSEWHERE.into(),
    }
}

/// `code` without the program's name after it, and that name.
pub fn named(code: &str) -> (&str, Option<&str>) {
    match code.split_once(':') {
        Some((base, name)) if !name.is_empty() => (base, Some(name)),
        Some((base, _)) => (base, None),
        None => (code, None),
    }
}

/// The code of a message waiting in a session `holder` has open.
pub fn held_elsewhere(holder: Option<&str>) -> String {
    match holder.map(str::trim).filter(|name| !name.is_empty()) {
        Some(name) => format!("{HELD_ELSEWHERE}:{name}"),
        None => HELD_ELSEWHERE.into(),
    }
}

/// Whether `code` says the message waits in a session another program has
/// open, and that program's name where known.
pub fn held_by(code: &str) -> Option<Option<&str>> {
    let rest = code.strip_prefix(HELD_ELSEWHERE)?;
    if rest.is_empty() {
        return Some(None);
    }
    rest.strip_prefix(':')
        .map(|name| Some(name).filter(|n| !n.is_empty()))
}

/// The code of a receipt whose message waits for another program, as
/// [`held_elsewhere`] gave it.
pub fn waiting_code(receipt: &Receipt) -> Option<&str> {
    let reason = receipt.reason.as_deref()?;
    (receipt.state == DeliveryState::Queued && held_by(reason).is_some()).then_some(reason)
}

impl Failure {
    /// This failure's code.
    pub fn code(&self) -> &'static str {
        match self {
            Failure::Unavailable(why) if why.starts_with(NOT_STARTED_HERE) => NOT_STARTED_HERE,
            Failure::Unavailable(why) if why.starts_with(LANGUAGE_SERVER_OFF) => {
                LANGUAGE_SERVER_OFF
            }
            Failure::Unavailable(why) if why == REOPENED || why == GEMINI_BUSY => SESSION_BUSY,
            Failure::Unavailable(why) if why == MANAGED_BUSY => SESSION_BUSY,
            Failure::Unavailable(_) => CLIENT_CLOSED,
            Failure::Rejected(why) if why.starts_with(TURN_ELSEWHERE) => TURN_ELSEWHERE,
            Failure::Rejected(why) if why.starts_with(TAKE_OVER_FAILED) => TAKE_OVER_FAILED,
            Failure::Rejected(_) => REFUSED,
            Failure::TimedOut => TIMED_OUT,
            Failure::AcceptanceUncertain => MAY_HAVE_RUN,
            Failure::InvalidInput(_)
            | Failure::Unsupported(_)
            | Failure::Protocol(_)
            | Failure::IdentityConflict
            | Failure::Io(_) => APP_PROBLEM,
        }
    }
}

/// The code of a receipt whose message did not go in, or may not have; None
/// while it is on its way or once it went in.
pub fn code(receipt: &Receipt) -> Option<&'static str> {
    use DeliveryState::*;
    Some(match receipt.state {
        Uncertain => MAY_HAVE_RUN,
        Expired => NOT_TAKEN,
        Cancelled => CANCELLED,
        Refused => REFUSED,
        // A failed receipt keeps its `Failure` as text: the variant's name
        // leads it.
        Failed => {
            let reason = receipt.reason.as_deref().unwrap_or_default();
            match reason.split('(').next().unwrap_or_default() {
                "Rejected" if reason.contains(TURN_ELSEWHERE) => TURN_ELSEWHERE,
                "Rejected" if reason.contains(TAKE_OVER_FAILED) => TAKE_OVER_FAILED,
                "Unavailable" if reason.contains(NOT_STARTED_HERE) => NOT_STARTED_HERE,
                "Unavailable" if reason.contains(LANGUAGE_SERVER_OFF) => LANGUAGE_SERVER_OFF,
                "Unavailable" if reason.contains(REOPENED) || reason.contains(GEMINI_BUSY) => {
                    SESSION_BUSY
                }
                // Older builds stored transport failures as unavailable clients.
                "Unavailable" if reason.starts_with("Unavailable(\"Codex daemon ") => APP_PROBLEM,
                "Unavailable" => CLIENT_CLOSED,
                "Rejected" => REFUSED,
                "TimedOut" => TIMED_OUT,
                "AcceptanceUncertain" => MAY_HAVE_RUN,
                _ => APP_PROBLEM,
            }
        }
        Waiting | Taken | Started | Steered | Queued | CancelRequested | Interrupted => {
            return None
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::delivery::Provider;

    fn receipt(state: DeliveryState, reason: Option<String>) -> Receipt {
        Receipt {
            provider: Provider::Codex,
            session_id: "s".into(),
            thread_id: None,
            request_id: "r".into(),
            client_request_id: "agent-hud:r".into(),
            turn_id: None,
            channel: None,
            owner_client_id: None,
            state,
            at_ms: 0,
            reason,
        }
    }

    #[test]
    fn a_lost_daemon_is_not_a_closed_desktop_session() {
        let old = Failure::Unavailable("Codex daemon disconnected".into());
        assert_eq!(
            code(&receipt(DeliveryState::Failed, Some(old.to_string()))),
            Some(APP_PROBLEM)
        );
    }

    #[test]
    fn failed_receipts_take_the_code_of_their_failure() {
        for failure in [
            Failure::Unavailable("Native owner socket".into()),
            Failure::Unavailable(REOPENED.into()),
            Failure::Rejected("no-client-found".into()),
            Failure::Rejected(format!("{TAKE_OVER_FAILED}: Workspace not trusted")),
            Failure::TimedOut,
            Failure::AcceptanceUncertain,
            Failure::Protocol("Desktop IPC".into()),
            Failure::Io("disk full".into()),
            Failure::IdentityConflict,
        ] {
            let failed = receipt(DeliveryState::Failed, Some(failure.to_string()));
            assert_eq!(code(&failed), Some(failure.code()), "{failure}");
        }
        assert_eq!(
            code(&receipt(DeliveryState::Failed, None)),
            Some(APP_PROBLEM)
        );
    }

    #[test]
    fn an_expired_receipt_was_not_taken_whatever_its_stale_reason() {
        let stale = Some("Submission attempt recorded; no acceptance confirmed".into());
        assert_eq!(
            code(&receipt(DeliveryState::Expired, stale)),
            Some(NOT_TAKEN)
        );
        assert_eq!(
            code(&receipt(DeliveryState::Uncertain, None)),
            Some(MAY_HAVE_RUN)
        );
        assert_eq!(
            code(&receipt(DeliveryState::Refused, Some("busy".into()))),
            Some(REFUSED)
        );
        assert_eq!(
            code(&receipt(DeliveryState::Cancelled, None)),
            Some(CANCELLED)
        );
    }

    #[test]
    fn a_session_another_program_holds_is_named_in_the_code() {
        assert_eq!(held_elsewhere(Some("ChatGPT")), "heldElsewhere:ChatGPT");
        assert_eq!(held_elsewhere(Some(" ")), "heldElsewhere");
        assert_eq!(held_by("heldElsewhere:ChatGPT"), Some(Some("ChatGPT")));
        assert_eq!(held_by("heldElsewhere"), Some(None));
        assert_eq!(held_by("heldElsewhereX"), None);
        assert_eq!(held_by("clientClosed"), None);
        let queued = receipt(DeliveryState::Queued, Some(held_elsewhere(Some("iTerm"))));
        assert_eq!(waiting_code(&queued), Some("heldElsewhere:iTerm"));
        assert_eq!(code(&queued), None, "it is no failure");
        let started = receipt(DeliveryState::Started, Some(held_elsewhere(None)));
        assert_eq!(waiting_code(&started), None);
    }

    #[test]
    fn a_stop_or_steer_for_a_turn_elsewhere_has_its_own_code() {
        assert_eq!(turn_elsewhere(Some("ChatGPT")), "turnElsewhere:ChatGPT");
        assert_eq!(turn_elsewhere(None), "turnElsewhere");
        assert_eq!(
            named("turnElsewhere:ChatGPT"),
            ("turnElsewhere", Some("ChatGPT"))
        );
        assert_eq!(named("turnElsewhere"), ("turnElsewhere", None));
        let refused = Failure::Rejected(turn_elsewhere(Some("iTerm")));
        assert_eq!(refused.code(), TURN_ELSEWHERE);
        let failed = receipt(DeliveryState::Failed, Some(refused.to_string()));
        assert_eq!(code(&failed), Some(TURN_ELSEWHERE));
    }

    /// A session the client's server takes no words into, as Agent HUD did
    /// not start it there, is told apart from a client that is closed.
    #[test]
    fn a_session_agent_hud_did_not_start_has_its_own_code() {
        let failure = Failure::Unavailable(format!(
            "{NOT_STARTED_HERE}: Agent HUD did not start this session"
        ));
        assert_eq!(failure.code(), NOT_STARTED_HERE);
        let failed = receipt(DeliveryState::Failed, Some(failure.to_string()));
        assert_eq!(code(&failed), Some(NOT_STARTED_HERE));
        let off = Failure::Unavailable(format!(
            "{LANGUAGE_SERVER_OFF}: Antigravity's language server is off"
        ));
        assert_eq!(off.code(), LANGUAGE_SERVER_OFF);
        let failed = receipt(DeliveryState::Failed, Some(off.to_string()));
        assert_eq!(code(&failed), Some(LANGUAGE_SERVER_OFF));
        let closed = receipt(
            DeliveryState::Failed,
            Some(Failure::Unavailable("no service".into()).to_string()),
        );
        assert_eq!(code(&closed), Some(CLIENT_CLOSED));
    }

    #[test]
    fn messages_on_their_way_or_in_have_no_code() {
        for state in [
            DeliveryState::Waiting,
            DeliveryState::Taken,
            DeliveryState::Started,
            DeliveryState::Steered,
            DeliveryState::Queued,
            DeliveryState::CancelRequested,
            DeliveryState::Interrupted,
        ] {
            assert_eq!(code(&receipt(state, None)), None);
        }
    }
}
