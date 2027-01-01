//! The permission request the stand-in helper shows.
use super::super::wire::*;
use serde_json::json;

pub(super) fn question(client: &str, session: &str) -> PermissionAsk {
    let choice = |id: &str, name: &str, kind| PermissionChoice {
        id: id.into(),
        name: name.into(),
        kind,
    };
    PermissionAsk {
        interaction: None,
        client: client.into(),
        session: session.into(),
        title: "Run ls".into(),
        kind: Some("execute".into()),
        input: json!({ "command": "ls" }),
        options: vec![
            choice("allow_once", "Allow", ChoiceKind::AllowOnce),
            choice("reject_once", "Reject", ChoiceKind::RejectOnce),
        ],
        call: None,
    }
}
