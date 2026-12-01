use super::*;
use crate::antigravity::routes::{AGY, LANGUAGE_SERVER};

const ANTIGRAVITY: &str = "antigravity";

fn chosen(route: &str, notice: Value) -> Value {
    json!({ ANTIGRAVITY: {"route": route, "notice": notice} })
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
    ] {
        assert!(confirmed(&setting).is_empty(), "{setting}");
    }
}

#[test]
fn only_the_notices_own_version_turns_its_route_on() {
    for route in ROUTES {
        let now = chosen(route.id, json!(route.version));
        assert_eq!(confirmed(&now), [route]);
        assert_eq!(outdated(&now, ANTIGRAVITY), None);
        for other in [route.version - 1, route.version + 1] {
            let setting = chosen(route.id, json!(other));
            assert!(confirmed(&setting).is_empty(), "{setting}");
            assert_eq!(outdated(&setting, ANTIGRAVITY), Some(route));
        }
    }
    assert_eq!(outdated(&json!({}), ANTIGRAVITY), None);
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
    assert_eq!(confirmed(&agy), [&AGY]);
    let server = choose(
        &agy,
        ANTIGRAVITY,
        Some(LANGUAGE_SERVER.id),
        Some(LANGUAGE_SERVER.version),
    )
    .unwrap();
    assert_eq!(confirmed(&server), [&LANGUAGE_SERVER]);
    assert_eq!(choose(&server, ANTIGRAVITY, None, None).unwrap(), off);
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
            ("agy", 2, "66d233e27a36ccfb".into()),
            ("languageServer", 2, "73e700e50ec147a8".into()),
        ]
    );
}
