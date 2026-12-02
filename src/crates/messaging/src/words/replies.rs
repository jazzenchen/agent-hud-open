//! Replies kept for a sender that takes no messages (`get_replies`): what
//! the sender, and the one who replied, are told.
use agent_hud_core::l10n::{fill, tr_in, Language};

/// To the sender of a message whose reply is kept for it.
pub fn pick_up(language: Language) -> String {
    tr_in(language, "This session takes no messages from Agent HUD, so a reply to this message is kept for you instead: call get_replies with this id to read it. A reply is kept for an hour after it comes.")
}
/// To the one who replied: its reply is kept.
pub fn reply_kept(language: Language) -> String {
    tr_in(language, "Kept for its sender, which takes no messages from Agent HUD, to read with get_replies within an hour.")
}
/// `get_replies` named a message this session did not send, or one gone.
pub fn no_such_sent(language: Language, id: &str) -> String {
    fill(
        &tr_in(
            language,
            "This session sent no message with id {{id}} that Agent HUD still knows.",
        ),
        &[("id", &id)],
    )
}
/// A reply to this message comes as a turn, so none is kept.
pub fn reply_not_kept(language: Language) -> String {
    tr_in(
        language,
        "A reply to this message comes into your session as a new turn; none is kept here.",
    )
}
/// Every kept reply was read before.
pub fn replies_read(language: Language) -> String {
    tr_in(language, "Every reply kept for this message was given to you before. Pass again: true to read them again; a wait waits for a further reply.")
}
/// A reply came and its hour passed, or the app quit.
pub fn reply_expired(language: Language) -> String {
    tr_in(language, "A reply came and was dropped: it is kept an hour, and none is kept once Agent HUD quits. Ask again if it still matters.")
}
/// No reply yet.
pub fn no_reply_yet(language: Language) -> String {
    tr_in(
        language,
        "No reply yet. Call get_replies again later; do not send the message again.",
    )
}
