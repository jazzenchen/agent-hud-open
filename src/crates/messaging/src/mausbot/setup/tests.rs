use super::*;

#[test]
fn chat_authorization_never_accepts_admin_scope() {
    assert!(super::super::api::chat_only(&json!({"scopes":["client"]})));
    assert!(!super::super::api::chat_only(
        &json!({"scopes":["admin","client"]})
    ));
    assert!(!super::super::api::chat_only(&json!({})));
}
