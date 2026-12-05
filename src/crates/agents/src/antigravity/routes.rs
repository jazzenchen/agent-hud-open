//! The two ways Agent HUD works with Antigravity beyond reading its own
//! files, as the rules that close its uses name them (`access::CLOSED`).
//! Which of them is on follows from Antigravity's brand (`brand`): its
//! command line always, and the language server while the person has its
//! switch on (`access::route::on_with`). Neither has a notice any more.
use crate::access::Route;
use crate::l10n::tr_in;

/// Its own command line, `agy`: its ACP server for sessions, and a run of
/// it for each other thing asked of it.
pub static AGY: Route = Route {
    agent: super::AGENT.id,
    id: "agy",
    name: |_| "agy".to_owned(),
    recommended: true,
    on_by_default: true,
    version: 0,
    summary: String::new,
    notice: Vec::new,
};

/// The language server its apps run on this computer.
pub static LANGUAGE_SERVER: Route = Route {
    agent: super::AGENT.id,
    id: "languageServer",
    name: |language| tr_in(language, "Antigravity's local language server"),
    recommended: false,
    on_by_default: false,
    version: 0,
    summary: String::new,
    notice: Vec::new,
};
