use super::*;
use crate::antigravity::routes::{AGY, LANGUAGE_SERVER};
use crate::kimi::kap::KAP;

const SERVICE: &str = "antigravity.languageServer";

/// Antigravity's command line is always on, whatever is saved; its
/// language server only while its switch is, and nothing an earlier build
/// saved for a route turns it on.
#[test]
fn antigravity_goes_by_its_brand_and_not_by_what_was_saved() {
    let nothing = json!({});
    for setting in [
        Value::Null,
        json!({}),
        json!({"antigravity": {"route": null, "routes": {}}}),
        json!({"antigravity": {"route": "languageServer", "notice": 2, "routes": {"languageServer": 2}}}),
    ] {
        assert_eq!(on_with(&setting, &nothing), [&AGY, &KAP], "{setting}");
    }
    let on = json!({ SERVICE: true });
    assert_eq!(on_with(&Value::Null, &on), [&AGY, &LANGUAGE_SERVER, &KAP]);
    for off in [json!({ SERVICE: false }), json!({ SERVICE: "yes" })] {
        assert_eq!(on_with(&Value::Null, &off), [&AGY, &KAP], "{off}");
    }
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

/// Kimi Code's route is on with nothing saved, and turned off it stays off;
/// turning it on again needs its notice.
#[test]
fn a_route_on_by_default_stays_off_once_turned_off() {
    let nothing = json!({});
    assert!(confirmed(&nothing).contains(&&KAP));
    let off = turn(&nothing, "kimi", "kap", false, None).unwrap();
    assert_eq!(off["kimi"], json!({"route": null, "routes": {}}));
    assert!(!confirmed(&off).contains(&&KAP));
    assert!(turn(&off, "kimi", "kap", true, None).is_err());
    let on = turn(&off, "kimi", "kap", true, Some(KAP.version)).unwrap();
    assert!(confirmed(&on).contains(&&KAP));
    assert_eq!(
        choose(&on, "kimi", None, None).unwrap()["kimi"]["route"],
        Value::Null
    );
}

/// An agent with a brand has no route to save: its ways follow its own
/// switches. One with no routes has none either.
#[test]
fn only_an_agent_with_routes_and_no_brand_saves_one() {
    for id in ["agy", "languageServer"] {
        assert!(turn(&json!({}), "antigravity", id, true, Some(0)).is_err());
        assert!(choose(&json!({}), "antigravity", Some(id), Some(0)).is_err());
    }
    assert!(choose(&json!({}), "antigravity", None, None).is_err());
    assert!(choose(&json!({}), "cursor", None, None).is_err());
    assert_eq!(offered("kimi").collect::<Vec<_>>(), [&KAP]);
    assert!(find("kimi", "agy").is_none());
}
