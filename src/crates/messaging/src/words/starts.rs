//! Starting a session (`start_session`): why one could not start, where the
//! client's own state says more than "not offered".
use agent_hud_core::l10n::{fill, tr_in, Language};
use agent_hud_platform::delivery::KeptRefusal;

/// `folder` is one the person keeps for starts, and `why` keeps it from
/// `client`.
pub fn kept_folder(
    language: Language,
    client: &str,
    folder: &str,
    why: KeptRefusal,
    folders: &[String],
) -> String {
    let list = if folders.is_empty() {
        "—".to_owned()
    } else {
        folders.join(", ")
    };
    let reason = match why {
        KeptRefusal::Missing => tr_in(
            language,
            "{{folder}} is in the user's list of folders agents may start sessions in, but it no longer exists.",
        ),
        KeptRefusal::Untrusted => tr_in(
            language,
            "{{folder}} is in the user's list of folders agents may start sessions in, but {{client}} hasn't trusted it yet, so no session can start there. {{client}} trusts a folder once the user opens it there and agrees to trust it.",
        ),
        KeptRefusal::NoCodexProject => tr_in(
            language,
            "{{folder}} is in the user's list of folders agents may start sessions in, but it isn't a project in the Codex app, so no session can start there. The user can add it as a project in the Codex app.",
        ),
    };
    let choose = tr_in(
        language,
        "Choose one of: {{list}}; or pass an empty folder for its own task folder.",
    );
    fill(
        &format!("{reason} {choose}"),
        &[
            ("folder", &folder),
            ("client", &super::client(client)),
            ("list", &list),
        ],
    )
}
/// No Codex runs here to take a new thread: neither its desktop app nor the
/// background service an interactive `codex` starts.
pub fn codex_not_running(language: Language) -> String {
    tr_in(language, "No session was started: Codex isn't running on this computer. Codex starts its background service the first time it is opened (run codex in a terminal); after that, sessions can start here.")
}
