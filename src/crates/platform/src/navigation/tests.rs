use super::*;

#[test]
fn harness_opens_only_its_main_window_when_the_link_is_registered() {
    for os in [Os::MacOs, Os::Windows] {
        for target in [
            json!({"kind":"deepseek-app"}),
            json!({"kind":"deepseek-app","id":"session/one?query=two","url":"https://example.com"}),
        ] {
            assert_eq!(
                session_url_on(&target, os, |url| url == "dsh://open"),
                Some("dsh://open".into())
            );
            assert_eq!(session_url_on(&target, os, |_| false), None);
        }
    }
}

#[test]
fn harness_opens_its_window_on_windows_when_the_scheme_is_registered() {
    let target = json!({"kind":"deepseek-app"});
    assert_eq!(
        session_url_on(&target, Os::Windows, |url| url == "dsh://open"),
        Some("dsh://open".into())
    );
    // An installer that never registered dsh:// leaves no way back to offer.
    assert_eq!(session_url_on(&target, Os::Windows, |_| false), None);
}

#[test]
fn harness_does_not_offer_an_unverified_desktop_link_on_linux() {
    assert_eq!(
        session_url_on(&json!({"kind":"deepseek-app"}), Os::Linux, |_| {
            panic!("an unsupported link must not query the host")
        }),
        None
    );
}

#[test]
fn harness_session_links_open_the_exact_session_on_windows() {
    for id in [
        "session-1456302e-07b2-4280-a8a6-986236e9094f",
        "session-a1b2c3d4a1b2c3d4a1b2c3d4a1b2c3d4",
        "orchestrator-a9ac75cc9a195e9c0bf7be76a6a21674",
    ] {
        let target = json!({"kind":"deepseek-session","id":id,"url":"https://example.com"});
        assert_eq!(
            session_url_on(&target, Os::Windows, |url| url.starts_with("dsh:")),
            Some(format!("dsh://open?session={id}"))
        );
    }
    let target =
        json!({"kind":"deepseek-session","id":"session-1456302e-07b2-4280-a8a6-986236e9094f"});
    // Harness found without a registered dsh://: only the app link opens.
    assert_eq!(
        session_url_on(&target, Os::Windows, |url| url == "dsh://open"),
        Some("dsh://open".into())
    );
    // An installer that never registered dsh:// leaves no way back to offer.
    assert_eq!(session_url_on(&target, Os::Windows, |_| false), None);
}

#[test]
fn a_harness_session_elsewhere_opens_the_app_as_before_session_links() {
    let target =
        json!({"kind":"deepseek-session","id":"session-1456302e-07b2-4280-a8a6-986236e9094f"});
    // macOS keeps the app link: Harness's window, never a Finder transcript.
    assert_eq!(
        session_url_on(&target, Os::MacOs, |url| url == "dsh://open"),
        Some("dsh://open".into())
    );
    assert_eq!(session_url_on(&target, Os::MacOs, |_| false), None);
    assert_eq!(
        session_url_on(&target, Os::Linux, |_| {
            panic!("an unverified host must not be queried")
        }),
        None
    );
}

#[test]
fn a_malformed_harness_session_id_opens_only_the_app() {
    for bad in [
        "session-short",
        "orchestrator-",
        "../etc/passwd",
        "session-1456302E-07b2-4280-a8a6-986236e9094f",
    ] {
        let target = json!({"kind":"deepseek-session","id":bad});
        for os in [Os::Windows, Os::MacOs] {
            assert_eq!(
                session_url_on(&target, os, |url| url == "dsh://open"),
                Some("dsh://open".into()),
                "{bad}"
            );
        }
    }
}

#[test]
fn app_links_do_not_accept_unknown_kinds_or_change_session_links() {
    for target in [
        Value::Null,
        json!({"kind":"unknown","url":"dsh://open"}),
        json!({"kind":"iterm-session"}),
    ] {
        assert_eq!(session_url_on(&target, Os::MacOs, |_| true), None);
    }
    assert_eq!(
        session_url_on(
            &json!({"kind":"iterm-session","id":"pane/1"}),
            Os::MacOs,
            |_| panic!("a session link does not use app-link discovery"),
        ),
        Some("iterm2:reveal?sessionid=pane%2F1".into())
    );
    assert!(app_target(&Discovery::NONE).is_none());
}

#[test]
fn claude_project_threads_open_the_exact_project_and_thread() {
    let first = json!({
        "kind": "claude-project-thread",
        "projectId": "chan_abcdefgh1234",
        "id": "cmsg_abcdefgh1234",
    });
    let second = json!({
        "kind": "claude-project-thread",
        "projectId": "chan_abcdefgh1234",
        "id": "cmsg_wxyz98765432",
    });

    assert_eq!(
        session_url_on(&first, Os::MacOs, |_| panic!(
            "Project thread routes do not use app-link discovery"
        )),
        Some("claude://claude.ai/code/project/chan_abcdefgh1234?thread=cmsg_abcdefgh1234".into())
    );
    assert_eq!(
        session_url_on(&second, Os::MacOs, |_| panic!(
            "Project thread routes do not use app-link discovery"
        )),
        Some("claude://claude.ai/code/project/chan_abcdefgh1234?thread=cmsg_wxyz98765432".into())
    );
}

#[test]
fn claude_project_threads_are_mac_only_and_reject_malformed_ids() {
    let good_project = "chan_abcdefgh1234";
    let good_thread = "cmsg_abcdefgh1234";
    let target = |project: &str, thread: &str| {
        json!({
            "kind": "claude-project-thread",
            "projectId": project,
            "id": thread,
        })
    };

    for os in [Os::Windows, Os::Linux] {
        assert_eq!(
            session_url_on(&target(good_project, good_thread), os, |_| panic!(
                "unverified host"
            )),
            None
        );
    }

    for (project, thread) in [
        ("project/other", good_thread),
        ("chan_short", good_thread),
        ("chan_abcdefgh1234?x=y", good_thread),
        (good_project, "local_abcdefgh1234"),
        (good_project, "cmsg_pending_abcdefgh"),
        (good_project, "cmsg_abcdefgh1234#fragment"),
        (good_project, "cmsg_short"),
    ] {
        assert_eq!(
            session_url_on(&target(project, thread), Os::MacOs, |_| panic!(
                "Project thread routes do not use app-link discovery"
            )),
            None,
            "{project} / {thread}"
        );
    }
}

#[test]
fn claude_desktop_local_session_still_opens_its_existing_route() {
    let target = json!({
        "kind": "claude-desktop",
        "id": "local_12345678-1234-1234-1234-123456789abc",
    });
    assert_eq!(
        session_url_on(&target, Os::MacOs, |_| panic!(
            "local Claude routes do not use app-link discovery"
        )),
        Some("claude://claude.ai/epitaxy/local_12345678-1234-1234-1234-123456789abc".into())
    );
}

#[test]
fn cursor_cloud_agent_opens_the_agents_window() {
    let target = json!({"kind":"cursor-agent","id":"bc-1234","cwd":null});
    assert_eq!(
        session_url(&target).as_deref(),
        Some("cursor://anysphere.cursor-deeplink/agent?id=bc-1234")
    );
}

#[test]
fn cursor_local_session_opens_its_folder() {
    let target = json!({"kind":"cursor-agent","id":"3e8f2eb2-c0d0","cwd":"/Users/a/my proj"});
    assert_eq!(
        session_url(&target).as_deref(),
        Some("cursor://file/Users/a/my%20proj")
    );
    assert!(session_url(&json!({"kind":"cursor-agent","id":"x","cwd":null})).is_none());
}

#[test]
fn a_local_cursor_session_names_its_folder_to_open_in_cursor() {
    let local = json!({"kind":"cursor-agent","id":"3e8f2eb2-c0d0","cwd":" /Users/a/my proj "});
    assert_eq!(
        cursor_folder(&local).and_then(|folder| folder.to_str()),
        Some("/Users/a/my proj")
    );
    // A cloud agent opens by its link, and a relative or missing folder is no folder.
    for target in [
        json!({"kind":"cursor-agent","id":"bc-1234","cwd":"/Users/a/p"}),
        json!({"kind":"cursor-agent","id":"3e8f","cwd":"relative"}),
        json!({"kind":"cursor-agent","id":"3e8f","cwd":null}),
        json!({"kind":"grok-bot-agent","id":"3e8f","cwd":"/Users/a/p"}),
    ] {
        assert_eq!(cursor_folder(&target), None, "{target}");
    }
}

#[test]
fn cursor_app_link_is_offered_only_where_it_is_registered() {
    let target = json!({"kind":"cursor-app"});
    assert_eq!(
        session_url_on(&target, Os::MacOs, |url| url == "cursor://"),
        Some("cursor://".into())
    );
    assert_eq!(session_url_on(&target, Os::MacOs, |_| false), None);
    for os in [Os::Windows, Os::Linux] {
        assert_eq!(
            session_url_on(&target, os, |_| panic!("unverified link")),
            None
        );
    }
}

#[test]
fn gemini_opens_only_local_chat_ids_on_mac() {
    let target = serde_json::json!({"kind":"gemini-conversation","id":"c_abcdef0123456789"});
    assert_eq!(
        super::session_url_on(&target, agent_hud_agents::Os::MacOs, |_| true).as_deref(),
        Some("googlegemini://conversation/c_abcdef0123456789")
    );
    assert!(super::session_url_on(&target, agent_hud_agents::Os::Windows, |_| true).is_none());
    let bad = serde_json::json!({"kind":"gemini-conversation","id":"c_abcdef0123456789?x"});
    assert!(super::session_url_on(&bad, agent_hud_agents::Os::MacOs, |_| true).is_none());
}
