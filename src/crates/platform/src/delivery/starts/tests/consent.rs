//! Clients that cannot start here, listed with why (`unstarted`), and Claude
//! Code's Bypass permissions, which wait for the person's consent.
use super::*;

fn bypass(starts: &SessionStarts) -> PermissionLevel {
    starts
        .permission_levels(Provider::Claude)
        .into_iter()
        .find(|level| level.id == "bypassPermissions")
        .unwrap()
}

#[test]
fn bypass_needs_consent_until_claude_code_settings_record_it() {
    let fixture = StartFixture::new();
    let mut starts = fixture.starts();
    assert!(bypass(&starts).needs_consent);
    let offered = starts.update_offers(&fixture.sessions());
    let claude = offered
        .iter()
        .find(|offer| offer.provider == Provider::Claude)
        .unwrap();
    let level = claude
        .permissions
        .iter()
        .find(|level| level.id == "bypassPermissions")
        .unwrap();
    assert!(level.needs_consent);
    // Only Bypass waits for it; the levels that ask say nothing of it.
    assert!(
        claude
            .permissions
            .iter()
            .filter(|level| level.needs_consent)
            .count()
            == 1
    );
    let wire = serde_json::to_value(level).unwrap();
    assert_eq!(wire["needsConsent"], true);

    fs::write(
        fixture.home().join(".claude/settings.json"),
        r#"{"skipDangerousModePermissionPrompt":true}"#,
    )
    .unwrap();
    assert!(!bypass(&starts).needs_consent);
    let wire = serde_json::to_value(&starts.permission_levels(Provider::Claude)).unwrap();
    assert!(wire
        .as_array()
        .unwrap()
        .iter()
        .all(|level| level.get("needsConsent").is_none()));
}

#[test]
fn claude_codes_refusal_for_want_of_consent_has_a_code() {
    let said = "--bg with bypassPermissions requires accepting the disclaimer first. Run `claude --dangerously-skip-permissions` once interactively.";
    assert!(super::super::consent::wants_consent(said));
    assert!(!super::super::consent::wants_consent(
        "This folder is not trusted"
    ));
    assert_eq!(
        refusal_code(&Failure::Rejected(BYPASS_UNCONSENTED.into())),
        Some("bypassUnconsented")
    );
    assert_eq!(refusal_code(&Failure::Rejected("other".into())), None);
}

#[test]
fn a_client_used_here_without_its_command_line_is_listed_with_why() {
    let fixture = StartFixture::new();
    let mut config = fixture.config();
    config.claude_executable = Some(PathBuf::new());
    let mut starts =
        SessionStarts::with_runner(config, fixture.receipts(), fixture.fake.clone()).unwrap();
    starts.set_application_folders(vec![fixture.root.join("Applications")]);
    starts.set_commands(Default::default());
    let sessions = fixture.sessions();
    assert!(starts
        .offers_for(&sessions)
        .iter()
        .all(|offer| offer.provider != Provider::Claude));
    let unstarted = starts.unstarted(&sessions, By::Remote);
    let claude = unstarted
        .iter()
        .find(|each| each.provider == Provider::Claude)
        .expect("Claude has a session here");
    assert_eq!(claude.reason, "notInstalled");
    assert!(claude
        .install
        .as_deref()
        .is_some_and(|install| install.contains("claude.ai/install")));
    assert!(claude.words().contains("command line is not installed"));
    // Clients with no session and no app here are not listed.
    assert!(unstarted.iter().all(|each| each.provider != Provider::Pi));
    // A start that asks for it anyway says why.
    let failure = starts.start(fixture.request()).unwrap_err();
    assert!(
        matches!(&failure, Failure::Unavailable(why) if why.contains("not installed")),
        "{failure:?}"
    );
}

#[test]
fn a_client_that_can_start_is_not_listed_as_unstarted() {
    let fixture = StartFixture::new();
    let starts = fixture.starts();
    assert!(starts
        .unstarted(&fixture.sessions(), By::Remote)
        .iter()
        .all(|each| each.provider != Provider::Claude));
}

#[test]
fn a_bypass_start_claude_code_refuses_for_want_of_consent_says_so() {
    let fixture = StartFixture::new();
    let mut starts = fixture.starts();
    starts.update_offers(&fixture.sessions());
    let mut request = fixture.request();
    request.permission = Some("bypassPermissions".into());
    // A refused start is a receipt, kept for its request identity: its code
    // and words say why, without the failure's kind.
    let receipt = starts.start(request).unwrap();
    assert_eq!(receipt.state, "rejected");
    assert_eq!(receipt.code.as_deref(), Some("bypassUnconsented"));
    assert_eq!(receipt.words.as_deref(), Some(BYPASS_UNCONSENTED));
}
