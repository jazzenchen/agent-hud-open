//! A way of working with an agent that is off until the person turns it on
//! by hand, having read a notice that says what it risks. A rule names the
//! routes that open it (`Closed::opened_by`), so another agent gets one with
//! a `Route` in `ROUTES` and its name in that agent's rules: nothing that
//! asks the rules changes.
//!
//! The saved choice (`SETTING`) holds the version of the notice the person
//! agreed to. One for another version and one for a route that is gone count
//! as off, and so does a missing one, but for a route on by default
//! (`Route::on_by_default`), which only a saved choice turns off. Agent HUD's Settings alone saves it
//! (`Runtime::set_agent_route`), never a general settings request.
use crate::l10n::Language;
use serde::Serialize;
use serde_json::{json, Value};
use std::sync::{PoisonError, RwLock};

/// The setting key: an object from an agent's id to its choice,
/// `{"route", "notice"}`. One route at a time for each agent.
pub const SETTING: &str = "agentRoutes";

#[derive(Debug)]
pub struct Route {
    pub agent: &'static str,
    pub id: &'static str,
    /// As Agent HUD names it, within a sentence too.
    pub name: fn(Language) -> String,
    /// The one Agent HUD recommends, where there are several.
    pub recommended: bool,
    /// On until the person turns it off, where nothing is saved for its
    /// agent; turning it off is saved as `{"route": null}`. Only an agent
    /// with one route has one that is on by default.
    pub on_by_default: bool,
    /// The notice's version: raised when its text changes in substance, so
    /// the person is asked again.
    pub version: u64,
    /// What turning it on does, in a line.
    pub summary: fn() -> String,
    /// The notice, in the app's language.
    pub notice: fn() -> Vec<Part>,
}

impl PartialEq for Route {
    fn eq(&self, other: &Self) -> bool {
        (self.agent, self.id) == (other.agent, other.id)
    }
}
impl Eq for Route {}

/// A notice's part, so that what the vendor says, what is known of a fault
/// and what Agent HUD advises are never mixed.
#[derive(Debug, Serialize)]
pub struct Part {
    pub heading: String,
    pub points: Vec<Point>,
}

/// A statement and, where it is not Agent HUD's own, its source.
#[derive(Debug, Serialize)]
pub struct Point {
    pub text: String,
    pub source: Option<Source>,
}

#[derive(Debug, Serialize)]
pub struct Source {
    pub name: String,
    pub url: &'static str,
}

impl Point {
    pub fn ours(text: String) -> Self {
        Self { text, source: None }
    }
    pub fn from(text: String, name: String, url: &'static str) -> Self {
        Self {
            text,
            source: Some(Source { name, url }),
        }
    }
}

/// Every route, in the order Settings offers them.
pub static ROUTES: [&Route; 3] = [
    &crate::antigravity::routes::AGY,
    &crate::antigravity::routes::LANGUAGE_SERVER,
    &crate::kimi::kap::KAP,
];

/// `agent`'s routes; none for an agent that has no such choice.
pub fn offered(agent: &str) -> impl Iterator<Item = &'static Route> + '_ {
    ROUTES.into_iter().filter(move |route| route.agent == agent)
}

pub fn find(agent: &str, id: &str) -> Option<&'static Route> {
    offered(agent).find(|route| route.id == id)
}

/// `agent`'s route in a `SETTING` value whose notice has changed since: off
/// until the person reads the new one.
pub fn outdated(setting: &Value, agent: &str) -> Option<&'static Route> {
    let saved = &setting[agent];
    let route = find(agent, saved["route"].as_str()?)?;
    (saved["notice"].as_u64() != Some(route.version)).then_some(route)
}

/// The routes a `SETTING` value turns on, those on by default included
/// while nothing is saved for their agent.
pub fn confirmed(setting: &Value) -> Vec<&'static Route> {
    let on = |route: &&'static Route| {
        let saved = &setting[route.agent];
        (route.on_by_default && saved.is_null())
            || (saved["route"] == route.id && saved["notice"].as_u64() == Some(route.version))
    };
    ROUTES.into_iter().filter(on).collect()
}

/// `setting` with `agent` on `route`, whose notice the person read at
/// version `notice`, or off without a route. Refuses any version but the
/// notice's own: what the person agrees to is what it says now.
pub fn choose(
    setting: &Value,
    agent: &str,
    route: Option<&str>,
    notice: Option<u64>,
) -> Result<Value, String> {
    if offered(agent).next().is_none() {
        return Err("This agent has no routes to choose from".into());
    }
    let mut next = setting.as_object().cloned().unwrap_or_default();
    match route {
        // Off stays off, also where a route is on by default.
        None if offered(agent).any(|route| route.on_by_default) => {
            next.insert(agent.into(), json!({"route": null}));
        }
        None => {
            next.remove(agent);
        }
        Some(id) => {
            let route = find(agent, id).ok_or("This agent has no such route")?;
            if notice != Some(route.version) {
                return Err("The route's current notice has to be agreed to first".into());
            }
            next.insert(
                agent.into(),
                json!({"route": route.id, "notice": route.version}),
            );
        }
    }
    Ok(Value::Object(next))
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

/// `agent`'s route turned on in this process.
pub(super) fn on(agent: &str) -> Option<&'static Route> {
    let on = ON.read().unwrap_or_else(PoisonError::into_inner);
    on.iter().copied().find(|route| route.agent == agent)
}

#[cfg(test)]
#[path = "route_tests.rs"]
mod tests;
