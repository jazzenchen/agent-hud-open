use super::*;
use crate::antigravity::routes::{AGY, LANGUAGE_SERVER};

const ANTIGRAVITY: &str = "antigravity";

fn chosen(route: &str, notice: Value) -> Value {
    chosen_for(ANTIGRAVITY, route, notice)
}

fn chosen_for(agent: &str, route: &str, notice: Value) -> Value {
    json!({ agent: {"route": route, "notice": notice} })
}

#[test]
fn nothing_saved_or_readable_turns_a_route_on() {
    for setting in [
        Value::Null,
        json!({}),
        json!([]),
        json!({ ANTIGRAVITY: null }),
        json!({ ANTIGRAVITY: "agy" }),
        json!({ ANTIGRAVITY: {"route": "agy"} }),
        chosen("agy", json!(true)),
        chosen("agy", json!("1")),
        chosen("acp", json!(1)),
        json!({"kimi": {"route": "agy", "notice": 1}}),
        json!({"kimi": {"route": "acp", "notice": 1}}),
    ] {
        // Only a route on by default, while nothing is saved for its agent.
        let defaults = ROUTES
            .into_iter()
            .filter(|route| route.on_by_default && setting[route.agent].is_null())
            .collect::<Vec<_>>();
        assert_eq!(confirmed(&setting), defaults, "{setting}");
    }
}

/// The routes `setting` turns on for `agent` alone.
fn of(setting: &Value, agent: &str) -> Vec<&'static Route> {
    confirmed(setting)
        .into_iter()
        .filter(|route| route.agent == agent)
        .collect()
}

/// Kimi Code's KAP route is on until the person turns it off, and off stays
/// saved; turning it on again takes the notice, as any route's does.
#[test]
fn a_route_on_by_default_stays_off_once_turned_off() {
    use crate::kimi::kap::KAP;
    let on_by_default = ROUTES.into_iter().filter(|route| route.on_by_default);
    assert_eq!(on_by_default.collect::<Vec<_>>(), [&KAP]);
    assert_eq!(of(&json!({}), "kimi"), [&KAP]);
    let off = choose(&json!({}), "kimi", None, None).unwrap();
    assert_eq!(off, json!({"kimi": {"route": null, "routes": {}}}));
    // What an earlier build saved for off reads the same.
    assert!(of(&json!({"kimi": {"route": null}}), "kimi").is_empty());
    assert!(of(&off, "kimi").is_empty());
    assert_eq!(outdated(&off, "kimi").first().copied(), None);
    assert!(choose(&off, "kimi", Some("kap"), None).is_err());
    let on = choose(&off, "kimi", Some("kap"), Some(KAP.version)).unwrap();
    assert_eq!(of(&on, "kimi"), [&KAP]);
    // Antigravity's routes stay off until chosen.
    assert!(of(&json!({}), ANTIGRAVITY).is_empty());
    assert_eq!(
        choose(&json!({}), ANTIGRAVITY, None, None).unwrap(),
        json!({})
    );
}

#[test]
fn only_the_notices_own_version_turns_its_route_on() {
    for route in ROUTES {
        let now = chosen_for(route.agent, route.id, json!(route.version));
        assert_eq!(of(&now, route.agent), [route]);
        assert_eq!(outdated(&now, route.agent).first().copied(), None);
        for other in [route.version - 1, route.version + 1] {
            let setting = chosen_for(route.agent, route.id, json!(other));
            assert!(of(&setting, route.agent).is_empty(), "{setting}");
            assert_eq!(
                outdated(&setting, route.agent).first().copied(),
                Some(route)
            );
        }
    }
    // One agent's route is no other's.
    assert!(of(&chosen("kap", json!(1)), ANTIGRAVITY).is_empty());
    assert_eq!(outdated(&json!({}), ANTIGRAVITY).first().copied(), None);
}

#[test]
fn a_choice_needs_the_current_notice_and_replaces_the_last_one() {
    let off = json!({});
    for notice in [None, Some(AGY.version - 1), Some(AGY.version + 1)] {
        assert!(choose(&off, ANTIGRAVITY, Some("agy"), notice).is_err());
    }
    let version = Some(AGY.version);
    assert!(choose(&off, ANTIGRAVITY, Some("acp"), version).is_err());
    assert!(choose(&off, "claude", Some("agy"), version).is_err());
    assert!(choose(&off, "claude", None, None).is_err());

    let agy = choose(&off, ANTIGRAVITY, Some("agy"), version).unwrap();
    assert_eq!(of(&agy, ANTIGRAVITY), [&AGY]);
    let server = choose(
        &agy,
        ANTIGRAVITY,
        Some(LANGUAGE_SERVER.id),
        Some(LANGUAGE_SERVER.version),
    )
    .unwrap();
    assert_eq!(of(&server, ANTIGRAVITY), [&LANGUAGE_SERVER]);
    assert_eq!(choose(&server, ANTIGRAVITY, None, None).unwrap(), off);
}

/// An agent can have several routes on, each with its own notice: turning
/// one on or off leaves the others as they are.
#[test]
fn routes_are_turned_on_and_off_one_by_one() {
    let (agy, server) = (Some(AGY.version), Some(LANGUAGE_SERVER.version));
    let one = turn(&json!({}), ANTIGRAVITY, "agy", true, agy).unwrap();
    assert_eq!(of(&one, ANTIGRAVITY), [&AGY]);
    let both = turn(&one, ANTIGRAVITY, LANGUAGE_SERVER.id, true, server).unwrap();
    assert_eq!(of(&both, ANTIGRAVITY), [&AGY, &LANGUAGE_SERVER]);
    // In the order Settings offers them, whichever was turned on first.
    let other = turn(&json!({}), ANTIGRAVITY, LANGUAGE_SERVER.id, true, server).unwrap();
    let other = turn(&other, ANTIGRAVITY, "agy", true, agy).unwrap();
    assert_eq!(other, both);
    // Each needs its own notice at its own version.
    for notice in [None, agy.map(|version| version + 1)] {
        assert!(turn(&one, ANTIGRAVITY, LANGUAGE_SERVER.id, true, notice).is_err());
    }
    assert!(turn(&one, ANTIGRAVITY, "acp", true, agy).is_err());
    let left = turn(&both, ANTIGRAVITY, "agy", false, None).unwrap();
    assert_eq!(of(&left, ANTIGRAVITY), [&LANGUAGE_SERVER]);
    let none = turn(&left, ANTIGRAVITY, LANGUAGE_SERVER.id, false, None).unwrap();
    assert_eq!(none, json!({}));
    // Kimi's, on by default, stays off once turned off this way too.
    let off = turn(&json!({}), "kimi", "kap", false, None).unwrap();
    assert!(of(&off, "kimi").is_empty());
}

/// The one route an earlier build saved stays on as it was, and another
/// turned on beside it leaves it on. An earlier build that reads what is
/// saved now still finds the first route on.
#[test]
fn the_one_route_saved_before_holds_and_takes_another_beside_it() {
    for route in [&AGY, &LANGUAGE_SERVER] {
        let before = chosen(route.id, json!(route.version));
        assert_eq!(of(&before, ANTIGRAVITY), [route]);
        let other = if route == &AGY {
            &LANGUAGE_SERVER
        } else {
            &AGY
        };
        let both = turn(&before, ANTIGRAVITY, other.id, true, Some(other.version)).unwrap();
        assert_eq!(of(&both, ANTIGRAVITY), [&AGY, &LANGUAGE_SERVER]);
        let saved = &both[ANTIGRAVITY];
        assert_eq!(
            (&saved["route"], &saved["notice"]),
            (&json!("agy"), &json!(AGY.version))
        );
        // Turning the other off again leaves the first as it was read.
        let back = turn(&both, ANTIGRAVITY, other.id, false, None).unwrap();
        assert_eq!(of(&back, ANTIGRAVITY), [route]);
    }
    // One saved before whose notice has changed since stays off and named,
    // and another turned on beside it does not turn it on.
    let older = chosen("agy", json!(AGY.version - 1));
    let with = turn(
        &older,
        ANTIGRAVITY,
        LANGUAGE_SERVER.id,
        true,
        Some(LANGUAGE_SERVER.version),
    );
    let with = with.unwrap();
    assert_eq!(of(&with, ANTIGRAVITY), [&LANGUAGE_SERVER]);
    assert_eq!(outdated(&with, ANTIGRAVITY), [&AGY]);
}

/// What is offered for each agent: one recommended, and its ids its own.
#[test]
fn each_agents_routes_are_told_apart() {
    for route in ROUTES {
        assert_eq!(find(route.agent, route.id), Some(route));
        let recommended = offered(route.agent).filter(|route| route.recommended);
        assert_eq!(recommended.count(), 1, "{}", route.agent);
        assert!(crate::agent::by_id(route.agent).is_some());
        assert!(route.version > 0);
    }
    assert_eq!(offered("claude").count(), 0);
}

/// Each notice names where what it says of the vendor is from.
#[test]
fn what_a_notice_says_of_others_has_its_source() {
    for route in ROUTES {
        let parts = (route.notice)();
        let links = |part: &Part| part.points.iter().filter(|p| p.source.is_some()).count();
        assert_eq!(links(&parts[0]), parts[0].points.len(), "{}", route.id);
        for source in parts
            .iter()
            .flat_map(|part| &part.points)
            .filter_map(|point| point.source.as_ref())
        {
            assert!(source.url.starts_with("https://"), "{}", source.url);
        }
    }
}

/// A notice's text belongs to its version. When this fails, raise the
/// route's `version` if the change is one of substance, so the person is
/// asked again, and then write the new digest here.
#[test]
fn a_notices_text_is_the_one_its_version_stands_for() {
    use sha2::{Digest, Sha256};
    let texts = ROUTES.map(|route| {
        let text = serde_json::to_string(&(route.notice)()).unwrap();
        let digest = format!("{:x}", Sha256::digest(text.as_bytes()));
        (route.id, route.version, digest[..16].to_owned())
    });
    assert_eq!(
        texts,
        [
            ("agy", 3, "0060d18bcedea662".into()),
            ("languageServer", 2, "73e700e50ec147a8".into()),
            ("kap", 1, "57ba3757c746a0cd".into()),
        ]
    );
}
