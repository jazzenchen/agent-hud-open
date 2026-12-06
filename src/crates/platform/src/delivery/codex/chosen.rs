//! Codex with one engine alone chosen by the person (agents
//! `brand::Choice`): a message or a start goes through that engine's ways
//! only, and is refused with the choice named where it has none.
use super::{Failure, Result, StartApp};
use agent_hud_agents::brand::{Kind, Reason};

/// The kind of engine the person chose alone for Codex, where one is.
pub(in crate::delivery) fn pinned() -> Option<Kind> {
    crate::brand::chosen(&agent_hud_agents::codex::brand::BRAND).kind()
}

/// Why a message does not go where only `kind` is chosen and it cannot do
/// what is asked.
pub(in crate::delivery) fn not_on_chosen(kind: Kind) -> Failure {
    Failure::Unsupported(Reason::ChosenCannot.told(Some(kind)))
}

/// Why a message does not go where only `kind` is chosen and the other
/// engine is busy with the thread now (running a turn of it, or holding it
/// in a terminal).
pub(in crate::delivery) fn held_by_the_other(kind: Kind) -> Failure {
    Failure::Unsupported(Reason::NotChosen.told(Some(kind)))
}

/// Whether a new thread starts in the desktop app, by the engine chosen
/// alone (`pinned`), the app the start names and the client's usual app
/// (`usual`). A pin decides where nothing is named; a start naming the
/// other engine is refused with the choice named.
pub(in crate::delivery) fn start_in_desktop(
    pinned: Option<Kind>,
    app: Option<StartApp>,
    usual: bool,
) -> Option<Result<bool>> {
    let kind = pinned?;
    let named = app.map(|app| match app {
        StartApp::Desktop => Kind::Desktop,
        StartApp::Cli => Kind::Cli,
    });
    Some(match named {
        Some(named) if named != kind => Err(not_on_chosen(kind)),
        _ => Ok(kind == Kind::Desktop || (kind != Kind::Cli && usual)),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A pin decides where a start runs, whatever the usual app; a start
    /// that names the other engine is refused naming the choice; no pin
    /// leaves it to the usual rule.
    #[test]
    fn a_pin_decides_where_a_codex_start_runs() {
        assert_eq!(
            start_in_desktop(Some(Kind::Cli), None, true).unwrap().ok(),
            Some(false)
        );
        assert_eq!(
            start_in_desktop(Some(Kind::Desktop), None, false)
                .unwrap()
                .ok(),
            Some(true)
        );
        let named = start_in_desktop(Some(Kind::Cli), Some(StartApp::Desktop), true).unwrap();
        assert_eq!(
            named.unwrap_err(),
            Failure::Unsupported(
                "Only the command line is chosen for this agent in Settings, and it cannot do this."
                    .into()
            )
        );
        assert!(start_in_desktop(None, Some(StartApp::Desktop), true).is_none());
    }
}
