//! The ways of working with an agent that the rules name (`Closed::opened_by`):
//! Antigravity's command line and its language server, and Kimi Code's KAP
//! server. Which of them is on follows from each agent's brand (`on_with`):
//! Antigravity's command line and Kimi's KAP server always, Antigravity's
//! language server while the person has its switch on. None has a notice,
//! and nothing is saved for them but that switch (`brand::SWITCHES`).
use crate::l10n::Language;
use serde_json::Value;
use std::sync::{PoisonError, RwLock};

/// The setting an earlier build saved its route choices in; read once, to
/// start the language server's switch as the person had it
/// (`had_language_server`).
pub const SETTING: &str = "agentRoutes";

#[derive(Debug)]
pub struct Route {
    pub agent: &'static str,
    pub id: &'static str,
    /// As Agent HUD names it, within a sentence too.
    pub name: fn(Language) -> String,
}

impl PartialEq for Route {
    fn eq(&self, other: &Self) -> bool {
        (self.agent, self.id) == (other.agent, other.id)
    }
}
impl Eq for Route {}

/// Every route.
pub static ROUTES: [&Route; 3] = [
    &crate::antigravity::routes::AGY,
    &crate::antigravity::routes::LANGUAGE_SERVER,
    &crate::kimi::kap::KAP,
];

/// `agent`'s routes; none for an agent that has none.
pub fn offered(agent: &str) -> impl Iterator<Item = &'static Route> + '_ {
    ROUTES.into_iter().filter(move |route| route.agent == agent)
}

pub fn find(agent: &str, id: &str) -> Option<&'static Route> {
    offered(agent).find(|route| route.id == id)
}

/// The routes on, by the saved switches (`brand::SWITCHES`): every one but
/// Antigravity's language server, which is on while its switch is.
pub fn on_with(switches: &Value) -> Vec<&'static Route> {
    let service = &crate::antigravity::routes::LANGUAGE_SERVER;
    let switch = crate::antigravity::brand::LANGUAGE_SERVER.id;
    let on = |route: &&'static Route| *route != service || switches[switch] == true;
    ROUTES.into_iter().filter(on).collect()
}

/// Whether what an earlier build saved in `setting` had Antigravity's
/// language server on: its switch then starts on, as the person chose.
pub fn had_language_server(setting: &Value) -> bool {
    let choice = &setting["antigravity"];
    choice["routes"]["languageServer"].is_u64() || choice["route"] == "languageServer"
}

/// The routes turned on in this process, which `Access::BUILT_IN` reads at
/// each check. Off until the runtime has read its settings.
static ON: RwLock<Vec<&'static Route>> = RwLock::new(Vec::new());

/// Takes the routes the saved settings turn on. Only the owner of the
/// settings calls it; `Access::BUILT_IN` follows at once.
pub fn follow(routes: Vec<&'static Route>) {
    *ON.write().unwrap_or_else(PoisonError::into_inner) = routes;
}

/// Every route turned on in this process.
pub fn all_on() -> Vec<&'static Route> {
    ON.read().unwrap_or_else(PoisonError::into_inner).clone()
}

/// `agent`'s routes turned on in this process.
pub(super) fn on(agent: &str) -> Vec<&'static Route> {
    let on = ON.read().unwrap_or_else(PoisonError::into_inner);
    let of = on.iter().copied().filter(|route| route.agent == agent);
    of.collect()
}

#[cfg(test)]
#[path = "route_tests.rs"]
mod tests;
