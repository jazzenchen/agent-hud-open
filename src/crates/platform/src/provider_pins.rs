//! The provider table (`agents::provider`) held to what the tables that run
//! today answer: delivery's (`delivery::Provider::abilities_of`,
//! `takes_messages_on`, `wakes_idle`), Settings' (`client_features`) and the
//! rules' (`agents::access`). Where two of today's tables disagree with each
//! other, the disagreement is named in `KNOWN` and nowhere chosen silently.
use crate::delivery::{self, takes_messages_on, wakes_idle, Idle, Starts};
use agent_hud_agents::access::route::ROUTES;
use agent_hud_agents::access::{Access, By, Route, Use};
use agent_hud_agents::provider::{self, Can, Channel, Kind, Means, Provider};
use agent_hud_agents::{split, Os};

const SYSTEMS: [Os; 3] = [Os::MacOs, Os::Windows, Os::Linux];

/// Where today's tables disagree with each other, each with what the new
/// table says and why.
#[derive(Debug, PartialEq, Eq)]
enum Known {
    /// `abilities_of(Codex).model_per_message` is false, and Codex's delivery
    /// hands a model to a thread a terminal has loaded
    /// (`delivery::codex::unix::deliver`, `takes_choices`). The new table
    /// gives the terminal `Model`.
    CodexModel,
    /// `abilities_of(Kimi, Other)` has no way into an idle session, and
    /// `may_wake` wakes any Kimi session over KAP, the desktop app's too.
    /// The new table gives both clients the KAP server.
    KimiDesktopIdle,
}

fn old(id: &str) -> Option<delivery::Provider> {
    delivery::Provider::parse(id)
}
fn new(id: &str) -> &'static Provider {
    provider::by_id(id).unwrap_or_else(|| panic!("{id}"))
}
fn ids() -> impl Iterator<Item = &'static str> {
    agent_hud_agents::ALL.iter().map(|agent| agent.id)
}
/// The channels in use of `provider` that do `what`.
fn ways(provider: &Provider, what: Can) -> Vec<&'static Channel> {
    let all = provider.channels().into_iter().map(|(_, channel)| channel);
    all.filter(|channel| channel.live() && channel.can(what))
        .collect()
}

#[test]
fn a_message_goes_where_delivery_takes_one() {
    for id in ids() {
        let provider = new(id);
        for os in SYSTEMS {
            let takes = takes_messages_on(id, os);
            assert_eq!(provider.can_on(Can::TurnEnd, os), takes, "{id} on {os:?}");
        }
        let through = |means| {
            ways(provider, Can::TurnEnd)
                .iter()
                .any(|c| c.means == means)
        };
        let hook_channel = old(id).is_some_and(delivery::Provider::uses_hook_channel);
        let observer = old(id).is_some_and(delivery::Provider::uses_observer);
        assert_eq!(
            through(Means::Hooks) || through(Means::Observer),
            hook_channel,
            "{id}"
        );
        assert_eq!(through(Means::Observer), observer, "{id}");
    }
}

#[test]
fn steering_starting_and_models_are_the_delivery_tables() {
    let mut known = Vec::new();
    for id in ids() {
        let provider = new(id);
        let abilities = old(id).map(delivery::Provider::abilities);
        let steer = abilities.is_some_and(|row| row.steer);
        let starts = abilities.is_some_and(|row| row.starts != Starts::Nobody);
        let model = abilities.is_some_and(|row| row.model_per_message);
        assert_eq!(provider.can(Can::Steer), steer, "{id} steer");
        assert_eq!(provider.can(Can::Start), starts, "{id} starts");
        if provider.can(Can::Model) != model {
            assert_eq!(id, "codex");
            known.push(Known::CodexModel);
        }
    }
    assert_eq!(known, [Known::CodexModel]);
}

/// Each client's way into an idle session, by delivery's row for it: the
/// command line's where that is proven, any other's otherwise.
#[test]
fn an_idle_session_is_reached_where_delivery_reaches_one() {
    let mut known = Vec::new();
    for id in ids() {
        for client in new(id).clients {
            let row = match client.kind {
                Kind::Cli => delivery::Client::Cli,
                Kind::Desktop | Kind::Ide => delivery::Client::Other,
            };
            let idle = old(id).is_some_and(|old| old.abilities_of(row).idle != Idle::Nothing);
            if (client.ways(Can::Idle).next().is_some()) != idle {
                assert_eq!((id, client.kind), ("kimi", Kind::Desktop));
                known.push(Known::KimiDesktopIdle);
            }
        }
        // What is in the session itself and wakes it: an observer, a hook.
        let split = split::ids(id);
        for client in split {
            let in_session = ways(new(id), Can::Idle)
                .iter()
                .any(|channel| matches!(channel.means, Means::Hooks | Means::Observer));
            assert_eq!(in_session, wakes_idle(client), "{client}");
        }
    }
    assert_eq!(known, [Known::KimiDesktopIdle]);
}

/// Settings → Agents lists the same for every client of an agent, here on
/// this system: `live`, `answer` and `talk`, closed or not.
#[test]
fn settings_lists_what_the_table_says() {
    let can = crate::client_features::client_features();
    let closed = crate::client_features::closed_features();
    for id in ids() {
        let provider = new(id);
        for client in split::ids(id) {
            let listed = |feature: &str| {
                can[client].iter().any(|one| one == feature)
                    || closed
                        .get(client)
                        .is_some_and(|closed| closed.iter().any(|(one, _)| *one == feature))
            };
            let seen = provider.channels().iter().any(|(_, channel)| {
                matches!(channel.means, Means::Files | Means::Hooks | Means::Observer)
            }) || agent_hud_agents::by_id(id).is_some_and(|agent| agent.hooks.is_some());
            assert_eq!(listed("live"), seen, "{client} live");
            assert_eq!(
                listed("answer"),
                provider.can(Can::Answer),
                "{client} answer"
            );
            let talk = provider.can_on(Can::TurnEnd, crate::os::OS);
            assert_eq!(listed("talk"), talk, "{client} talk");
        }
    }
}

/// A use the rules close until a route is on is one whose every channel
/// needs a route: with that route on it opens, with another or none it
/// stays closed.
#[test]
fn a_route_opens_what_the_rules_say_it_opens() {
    let routes = std::iter::once(None).chain(ROUTES.iter().copied().map(Some));
    for on in routes {
        let access = Access::with_route(on);
        for id in ids() {
            let on = on.filter(|route: &&Route| route.agent == id);
            // Open through some channel: one that needs no route, or the one on.
            let open = |what| {
                ways(new(id), what).iter().any(|channel| {
                    channel
                        .allowed_by()
                        .is_none_or(|needs| on.is_some_and(|on| on == needs))
                })
            };
            let has = |what| !ways(new(id), what).is_empty();
            for (what, can) in [
                (Use::Messages, Can::TurnEnd),
                (Use::Wake, Can::Idle),
                (Use::Starts, Can::Start),
                (Use::Requests, Can::Answer),
            ] {
                if !has(can) {
                    continue;
                }
                let closed = access.closed(id, what, By::Agent).is_some();
                assert_eq!(closed, !open(can), "{id} {what:?} with {on:?}");
            }
        }
    }
}

/// A new session starts in a named model where `SessionStarts::
/// model_at_start_in` says so, client by client: Codex only through its
/// shared daemon, which Windows has none of; Claude Code only as a job of
/// its command line; Antigravity and Harness either way. Kimi Code takes
/// one over its ACP server alone, which KAP stands before.
#[test]
fn a_new_session_names_its_model_where_a_start_takes_one() {
    for id in ids() {
        for os in SYSTEMS {
            for desktop in [true, false] {
                let takes = match id {
                    "codex" => !desktop && os != Os::Windows,
                    "claude" => !desktop,
                    "antigravity" | "deepseek" => true,
                    _ => false,
                };
                let side = |kind: Kind| (kind != Kind::Cli) == desktop;
                let clients = new(id).clients.iter().filter(|client| side(client.kind));
                let described = clients.clone().count() > 0;
                let can = clients.flat_map(|client| client.ways(Can::StartModel));
                let can = can.filter(|channel| channel.runs_on(os)).count() > 0;
                assert_eq!(can, takes && described, "{id} on {os:?}, desktop {desktop}");
            }
        }
    }
}
