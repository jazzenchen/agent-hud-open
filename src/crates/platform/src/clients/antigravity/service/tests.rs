/// A write through the read path would be asked of every running service.
#[test]
fn a_write_is_never_asked_of_one_service_after_another() {
    for method in [
        "StartCascade",
        "SendUserCascadeMessage",
        "SendAgentMessage",
        "CancelCascadeInvocation",
        "HandleCascadeUserInteraction",
    ] {
        assert!(super::allowed(method).is_ok());
        assert_eq!(
            super::call(method, &serde_json::json!({})).unwrap_err(),
            super::WRITE_NEEDS_ONE_SERVICE
        );
    }
    assert!(!super::writes("GetUserStatus"));
}
