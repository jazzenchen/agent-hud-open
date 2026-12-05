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

/// The setting key: an object from an agent's id to its choices,
/// `{"routes": {id: notice}}`: each route it has on, with the version of
/// that route's notice the person agreed to. Several can be on at once.
/// What an earlier build saved, `{"route", "notice"}` for the one route it
/// allowed, is read as that route alone, and is still written beside
/// `routes` for the first route on, so an earlier build that reads these
/// settings keeps that one.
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

/// The notice version saved for `route` in a `SETTING` value: in `routes`
/// where that is there, else as the one route an earlier build saved.
fn saved(setting: &Value, route: &Route) -> Option<u64> {
    let choice = &setting[route.agent];
    match &choice["routes"] {
        Value::Object(routes) => routes.get(route.id)?.as_u64(),
        _ => (choice["route"] == route.id).then(|| choice["notice"].as_u64().unwrap_or(0)),
    }
}

/// `agent`'s routes in a `SETTING` value whose notice has changed since:
/// off until the person reads the new one.
pub fn outdated(setting: &Value, agent: &str) -> Vec<&'static Route> {
    let old = |route: &&'static Route| {
        saved(setting, route).is_some_and(|notice| notice != route.version)
    };
    offered(agent).filter(old).collect()
}

/// The routes a `SETTING` value turns on, those on by default included
/// while nothing is saved for their agent.
pub fn confirmed(setting: &Value) -> Vec<&'static Route> {
    let on = |route: &&'static Route| {
        (route.on_by_default && setting[route.agent].is_null())
            || saved(setting, route) == Some(route.version)
    };
    ROUTES.into_iter().filter(on).collect()
}

/// The routes on: an agent with a brand goes by its brand (Antigravity's
/// command line always, its language server while that switch is on in
/// `switches`, the saved `brand::SWITCHES`); the rest by what `setting`
/// saves for them (`confirmed`).
pub fn on_with(setting: &Value, switches: &Value) -> Vec<&'static Route> {
    let service = crate::antigravity::brand::LANGUAGE_SERVER.id;
    let on = |route: &&'static Route| match (route.agent, route.id) {
        ("antigravity", "agy") => true,
        ("antigravity", _) => switches[service] == true,
        _ => confirmed(setting).contains(route),
    };
    ROUTES.into_iter().filter(on).collect()
}

/// Whether what an earlier build saved in `setting` had Antigravity's
/// language server on: its switch then starts on, as the person chose.
pub fn had_language_server(setting: &Value) -> bool {
    let choice = &setting["antigravity"];
    choice["routes"]["languageServer"].is_u64() || choice["route"] == "languageServer"
}

/// What is saved for `agent` with these routes on, each at the notice the
/// person agreed to: nothing where none is on and none is on by default.
fn written(agent: &str, on: &[(&'static Route, u64)]) -> Option<Value> {
    if on.is_empty() && !offered(agent).any(|route| route.on_by_default) {
        return None;
    }
    let routes: serde_json::Map<String, Value> = on
        .iter()
        .map(|(route, notice)| (route.id.to_owned(), json!(notice)))
        .collect();
    let first = on.first();
    Some(match first {
        Some((route, notice)) => json!({"route": route.id, "notice": notice, "routes": routes}),
        // Off stays off, also where a route is on by default.
        None => json!({"route": null, "routes": routes}),
    })
}

/// `setting` with `agent`'s `route` turned on, at the notice the person
/// read (`notice`), or off, the agent's other routes staying as they are.
/// Refuses any version but the notice's own: what the person agrees to is
/// what it says now. A route kept from before whose notice has changed
/// since stays saved as it was, so it stays off and is still named.
pub fn turn(
    setting: &Value,
    agent: &str,
    id: &str,
    on: bool,
    notice: Option<u64>,
) -> Result<Value, String> {
    if crate::brand::by_id(agent).is_some() {
        return Err("This agent's ways follow its own switches".into());
    }
    let route = find(agent, id).ok_or("This agent has no such route")?;
    if on && notice != Some(route.version) {
        return Err("The route's current notice has to be agreed to first".into());
    }
    let mut kept: Vec<(&'static Route, u64)> = offered(agent)
        .filter(|other| *other != route)
        .filter_map(|other| {
            let default = other.on_by_default && setting[agent].is_null();
            let notice = saved(setting, other).or(default.then_some(other.version))?;
            Some((other, notice))
        })
        .collect();
    if on {
        kept.push((route, route.version));
        // In the order Settings offers them.
        let place = |route: &Route| ROUTES.iter().position(|one| *one == route);
        kept.sort_by_key(|(route, _)| place(route));
    }
    let mut next = setting.as_object().cloned().unwrap_or_default();
    match written(agent, &kept) {
        Some(choice) => next.insert(agent.into(), choice),
        None => next.remove(agent),
    };
    Ok(Value::Object(next))
}

/// `setting` with `agent` on `route` alone, whose notice the person read at
/// version `notice`, or with none of its routes on.
pub fn choose(
    setting: &Value,
    agent: &str,
    route: Option<&str>,
    notice: Option<u64>,
) -> Result<Value, String> {
    if crate::brand::by_id(agent).is_some() {
        return Err("This agent's ways follow its own switches".into());
    }
    if offered(agent).next().is_none() {
        return Err("This agent has no routes to choose from".into());
    }
    let on = match route {
        None => Vec::new(),
        Some(id) => {
            let route = find(agent, id).ok_or("This agent has no such route")?;
            if notice != Some(route.version) {
                return Err("The route's current notice has to be agreed to first".into());
            }
            vec![(route, route.version)]
        }
    };
    let mut next = setting.as_object().cloned().unwrap_or_default();
    match written(agent, &on) {
        Some(choice) => next.insert(agent.into(), choice),
        None => next.remove(agent),
    };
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

/// `agent`'s routes turned on in this process.
pub(super) fn on(agent: &str) -> Vec<&'static Route> {
    let on = ON.read().unwrap_or_else(PoisonError::into_inner);
    let of = on.iter().copied().filter(|route| route.agent == agent);
    of.collect()
}

#[cfg(test)]
#[path = "route_tests.rs"]
mod tests;
