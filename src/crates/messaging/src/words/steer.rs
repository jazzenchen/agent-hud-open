//! Steering: a message that goes into the recipient's turn in progress
//! (`delivery: steer`), what its recipient reads and why one was refused.
use agent_hud_core::l10n::{fill, tr_in, Language};

/// The words delivered, marked on their first line as going into the turn
/// in progress, so the recipient reads them as a correction to the work at
/// hand and not as a task of its own. A steer always carries the label.
pub fn steered(language: Language, delivered: String, body: &str) -> String {
    // Split at the known body boundary, never at a label quoted by the sender.
    // Slash-prefixed messages, follow-ups and older held drafts already lead
    // with their label.
    let (label, text, footer) = if let Some(tail) = delivered
        .strip_prefix(body)
        .and_then(|s| s.strip_prefix("\n\n"))
    {
        let (label, footer) = tail.split_at(tail.find('\n').unwrap_or(tail.len()));
        (label, body, footer)
    } else {
        let Some((label, rest)) = delivered.split_once("\n\n") else {
            return delivered;
        };
        (label, rest, "")
    };
    let Some(label) = label.strip_suffix(']') else {
        return delivered;
    };
    let mark = tr_in(language, "into your current turn");
    format!("{label} · {mark}]\n\n{text}{footer}")
}
/// With "Let agents decide when to steer", a steer's last line: it asks for
/// no reply, which would stop the turn it went into, since what it changes
/// shows in that turn's result. Only a question is answered.
pub fn steer_last_line(language: Language, to_client: &str, id: &str, delivered: String) -> String {
    let line = fill(
        &tr_in(language, "This goes into your current turn: take it into the work at hand, with no reply of its own. What it changes belongs in this turn's result. Only if it asks you something, answer with {{tool}}, reply_to: {{id}}."),
        &[("tool", &super::reply_tool(language, to_client)), ("id", &id)],
    );
    format!("{delivered}\n\n{line}")
}
/// The recipient's client takes no message into a turn in progress.
pub fn steer_unsupported(language: Language, client: &str) -> String {
    fill(
        &tr_in(language, "{{client}} sessions cannot be steered; send it with delivery queue to have it taken as a new turn."),
        &[("client", &super::client(client))],
    )
}
/// A steer found no turn in progress, so nothing was sent.
pub fn no_turn_to_steer(language: Language) -> String {
    tr_in(language, "That session has no turn in progress, so nothing was sent. If it still needs this, send it with delivery queue.")
}
/// list_sessions: a Codex session steer would go into now.
pub fn steer_ready(language: Language) -> String {
    tr_in(language, "A turn is in progress; a steer goes into it.")
}
/// list_sessions: an idle session.
pub fn steer_idle(language: Language) -> String {
    tr_in(
        language,
        "No turn is in progress; a steer would be refused.",
    )
}
/// list_sessions: a running session no app that takes a steer has open.
pub fn steer_closed(language: Language, client: &str) -> String {
    fill(
        &tr_in(
            language,
            "No {{client}} that takes a steer has this session open; a steer would be refused.",
        ),
        &[("client", &super::client(client))],
    )
}
/// A session waiting on an approval or a question reads no steer until it
/// is answered.
pub fn steer_waiting(language: Language) -> String {
    tr_in(language, "That session waits on an approval or a question, so nothing was sent. Tell the user; a steer is read only once it is answered.")
}
/// A reply never takes `delivery: steer`: Agent HUD itself puts it into its
/// sender's turn while that turn waits for it, and queues it otherwise.
pub fn steer_reply(language: Language) -> String {
    tr_in(
        language,
        "A reply takes no delivery steer, so nothing was sent. Send it again without it: Agent HUD puts a reply into its sender's turn by itself while that turn waits for it.",
    )
}
/// A steer for a Codex turn, which only the program that has the session
/// open takes.
pub fn steer_elsewhere(
    language: Language,
    holding: &agent_hud_platform::delivery::Holding,
) -> String {
    use agent_hud_platform::delivery::Holding;
    match holding {
        Holding::Elsewhere(Some(app)) => fill(
            &tr_in(language, "{{app}} has this Codex session open, not Agent HUD, so nothing was sent: its turn can only be steered or stopped in {{app}}. Send it with delivery queue to have it go in once that turn ends."),
            &[("app", app)],
        ),
        _ => tr_in(language, "Agent HUD can't put words into a Codex turn in progress, so nothing was sent: it can only be steered or stopped in the program that has the session open. Send it with delivery queue to have it go in once that turn ends."),
    }
}
/// A steer for a Codex session that runs no turn, as its last one was
/// stopped: queueing it, as `steer_elsewhere` says to, may not start one.
pub fn steer_codex_stopped(language: Language, app: Option<&str>) -> String {
    fill(
        &tr_in(language, "This Codex session has no turn in progress: its last one was stopped, so nothing was sent. With delivery queue the message goes into the session's queue, which Codex may hold until the user continues there: in {{app}}, Resume above the queued messages, or, in a terminal, any prompt. Tell the user if you send it."),
        &[("app", &app.unwrap_or("Codex"))],
    )
}
