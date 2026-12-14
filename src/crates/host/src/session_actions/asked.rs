//! Between core's words on a session and the drivers': how an agent is asked
//! about one, and what came of archiving it.
use agent_hud_runtime::delivery::{Came, NotNow, SessionRef};
use serde_json::{json, Value};

/// How its agent is asked about a session, from core's words for it
/// (`asked_as`).
pub(super) fn session_ref(asked: &Value) -> SessionRef {
    let text = |key: &str| asked[key].as_str().map(str::to_owned);
    let below = asked["below"].as_array().into_iter().flatten();
    SessionRef {
        id: text("id").unwrap_or_default(),
        client: text("client"),
        listed_as: text("listedAs"),
        folder: text("folder").map(Into::into),
        below: below.filter_map(Value::as_str).map(str::to_owned).collect(),
    }
}

/// What came of archiving the session of `row`, by where it is archived now
/// (`inClient`); of one that is not, nothing was to be done.
pub(super) fn came_to(row: &Value) -> Value {
    let said = || row["said"].as_str().map(str::to_owned);
    let later = |why| Came::Later { why, said: said() };
    json!(match row["inClient"].as_str() {
        Some("inUse") => later(NotNow::InUse),
        Some("notRunning") => later(NotNow::NotRunning),
        Some("waiting") => later(NotNow::NoAnswer),
        Some("refused") => Came::Refused { said: said() },
        Some("no") => Came::Unsupported,
        _ => Came::Done,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_session_is_asked_about_as_its_agents_list_has_it() {
        let asked = json!({"source":"claude","id":"a","client":"claude-desktop","listedAs":"local_1","folder":"w","below":["b"]});
        let session = session_ref(&asked);
        assert_eq!(session.id, "a");
        assert_eq!(session.client.as_deref(), Some("claude-desktop"));
        assert_eq!(session.listed_as.as_deref(), Some("local_1"));
        assert_eq!(session.folder.unwrap(), std::path::Path::new("w"));
        assert_eq!(session.below, ["b"]);
        let bare = session_ref(&json!({"id":"a","listedAs":null,"folder":null,"below":[]}));
        assert_eq!(bare, SessionRef::new("a"));
    }

    #[test]
    fn where_it_is_archived_says_what_came_of_it() {
        for (row, came) in [
            (json!({"inClient":"archived"}), json!({"came":"done"})),
            (
                json!({"inClient":"inUse","said":"open"}),
                json!({"came":"later","why":"inUse","said":"open"}),
            ),
            (
                json!({"inClient":"notRunning"}),
                json!({"came":"later","why":"notRunning"}),
            ),
            (
                json!({"inClient":"refused","said":"unsaved"}),
                json!({"came":"refused","said":"unsaved"}),
            ),
            (json!({"inClient":"no"}), json!({"came":"unsupported"})),
            (json!({"archived":false}), json!({"came":"done"})),
        ] {
            assert_eq!(came_to(&row), came);
        }
    }
}
