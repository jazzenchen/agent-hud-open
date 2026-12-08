use super::*;
use crate::antigravity::routes::{AGY, LANGUAGE_SERVER};
use crate::kimi::kap::KAP;
use serde_json::json;

const SERVICE: &str = "antigravity.languageServer";

/// Antigravity's command line and Kimi Code's KAP server are always on;
/// Antigravity's language server only while its switch is.
#[test]
fn every_route_is_on_but_the_language_server_which_has_its_switch() {
    for off in [
        Value::Null,
        json!({}),
        json!({ SERVICE: false }),
        json!({ SERVICE: "yes" }),
    ] {
        assert_eq!(on_with(&off), [&AGY, &KAP], "{off}");
    }
    assert_eq!(
        on_with(&json!({ SERVICE: true })),
        [&AGY, &LANGUAGE_SERVER, &KAP]
    );
}

/// What an earlier build saved says whether the language server was on
/// then, so its switch can start as the person left it.
#[test]
fn an_earlier_choice_of_the_language_server_is_read() {
    let both = json!({"antigravity": {"route": "agy", "notice": 3, "routes": {"agy": 3, "languageServer": 2}}});
    let alone = json!({"antigravity": {"route": "languageServer", "notice": 1}});
    assert!(had_language_server(&both) && had_language_server(&alone));
    for not in [
        Value::Null,
        json!({"antigravity": {"route": "agy", "notice": 3}}),
        json!({"antigravity": {"route": null, "routes": {}}}),
        json!({"kimi": {"route": "languageServer"}}),
    ] {
        assert!(!had_language_server(&not), "{not}");
    }
}

#[test]
fn each_agents_routes_are_told_apart() {
    assert_eq!(offered("kimi").collect::<Vec<_>>(), [&KAP]);
    assert_eq!(offered("antigravity").count(), 2);
    assert!(find("kimi", "agy").is_none() && find("cursor", "kap").is_none());
}
