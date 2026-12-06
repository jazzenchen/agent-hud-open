//! Codex with one engine alone chosen by the person (agents
//! `brand::Choice`): a message or a start goes through that engine's ways
//! only, and is refused with the choice named where it has none.
use super::{Failure, Result, StartApp};
use agent_hud_agents::brand::{Kind, Reason};

/// The kind of engine the person chose alone for Codex, where one is.
pub(in crate::delivery) fn pinned() -> Option<Kind> {
    crate::brand::chosen(&agent_hud_agents::codex::brand::BRAND).kind()
}

/// Why a message does not go where only `kind` is chosen and it has none.
pub(in crate::delivery) fn not_on_chosen(kind: Kind) -> Failure {
    Failure::Unsupported(Reason::NothingReady.words_for(Some(kind)).into())
}

/// Whether a new thread starts in the desktop app: as the start names, or,
/// where it names none, as the person chose. A start naming the other
/// engine than the one chosen is refused.
pub(in crate::delivery) fn start_in_desktop(app: Option<StartApp>) -> Result<bool> {
    let named = app.map(|app| match app {
        StartApp::Desktop => Kind::Desktop,
        StartApp::Cli => Kind::Cli,
    });
    match (pinned(), named) {
        (Some(kind), Some(named)) if kind != named => Err(not_on_chosen(kind)),
        (_, Some(named)) => Ok(named == Kind::Desktop),
        (pinned, None) => Ok(pinned == Some(Kind::Desktop)),
    }
}
