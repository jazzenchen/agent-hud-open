//! Why Agent HUD does not use a client for something (`delivery::Access`).
use super::*;
use agent_hud_platform::delivery::{Basis, Use, Why};

/// Agent HUD has closed `what` for the client (`delivery::Access`). Only a
/// rule that rests on the vendor's terms names them as the reason, and one
/// the person can open says where.
pub fn closed(language: Language, why: Why, what: Use, which: &str) -> String {
    let basis = match why {
        // An agent with one route has a switch for it, which the route names.
        Why::Off if single_route(which).is_some() => {
            let route = single_route(which).map(|route| (route.name)(language));
            let words = match what {
                Use::Wake => tr_in(
                    language,
                    "Agent HUD wakes an idle {{client}} session only once the user turns on {{route}} in Agent HUD (Settings → Messages → {{client}}), which explains its risks first. Messages still go in when a turn ends.",
                ),
                Use::Starts => tr_in(
                    language,
                    "Agent HUD starts {{client}} sessions only once the user turns on {{route}} in Agent HUD (Settings → Messages → {{client}}), which explains its risks first.",
                ),
                _ => tr_in(
                    language,
                    "{{client}} is off until the user turns on {{route}} in Agent HUD (Settings → Messages → {{client}}), which explains its risks first.",
                ),
            };
            let route = route.unwrap_or_default();
            return fill(&words, &[("client", &client(which)), ("route", &route)]);
        }
        Why::Off => return fill(
            &tr_in(
                language,
                "{{client}} is off until the user turns on a route to it in Agent HUD (Settings → Messages → {{client}}), which explains its risks first.",
            ),
            &[("client", &client(which))],
        ),
        Why::NotOn(route) => {
            let words = match what {
                Use::Messages | Use::Wake => tr_in(
                    language,
                    "Agent HUD can't send messages to {{client}}'s sessions through {{route}}, the route the user chose in Settings → Messages.",
                ),
                _ => tr_in(
                    language,
                    "Agent HUD can't do this with {{client}} through {{route}}, the route the user chose in Settings → Messages.",
                ),
            };
            return fill(
                &words,
                &[("client", &client(which)), ("route", &(route.name)(language))],
            );
        }
        Why::Rule(basis) => basis,
    };
    let words = match (basis, what) {
        (Basis::LocalOnly, _) => tr_in(
            language,
            "Agent HUD only sends to existing {{client}} sessions by hand on this computer.",
        ),
        (Basis::Terms, _) => tr_in(
            language,
            "Agent HUD has paused messages to {{client}} and its new sessions because of {{client}}'s terms.",
        ),
        (Basis::Fault, _) => tr_in(
            language,
            "Agent HUD has paused messages to {{client}} and its new sessions: starting {{client}}'s command line can disturb conversations it is already running. This waits for a fix in {{client}}.",
        ),
        (Basis::Unclear, Use::Wake) => tr_in(
            language,
            "{{client}}'s terms limit automated use, and its docs don't say whether other agents may wake a session this way. Agent HUD has turned this off for now. Messages still go in when a turn ends.",
        ),
        (Basis::Unclear, _) => tr_in(
            language,
            "{{client}}'s terms limit automated use, and its docs don't say whether other agents may start sessions this way. Agent HUD has turned this off for now.",
        ),
    };
    fill(&words, &[("client", &client(which))])
}

/// The one route `which` has, where it has exactly one.
fn single_route(which: &str) -> Option<&'static agent_hud_platform::delivery::Route> {
    let mut routes = agent_hud_platform::delivery::route::offered(which);
    let first = routes.next()?;
    routes.next().is_none().then_some(first)
}
