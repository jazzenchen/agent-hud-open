//! Antigravity on the `agy` route: everything goes through its command line,
//! which never runs here. On the language server's route it is never run.
use super::*;

const CONVERSATION: &str = "44444444-5555-4666-8777-888888888888";

const fn closed(uses: &'static [Use], by: &'static [By]) -> Closed {
    Closed {
        agent: "antigravity",
        uses,
        by,
        basis: Basis::Terms,
        opened_by: &[],
        policy: "",
        about: None,
        checked: "",
    }
}
static AGY: Access = Access::with_route(Some(&agent_hud_agents::antigravity::routes::AGY));
static SERVER: Access = Access::with_route(Some(
    &agent_hud_agents::antigravity::routes::LANGUAGE_SERVER,
));

fn starts(fixture: &StartFixture, access: Access) -> SessionStarts {
    let mut config = fixture.config();
    config.antigravity_executable = Some(fixture.root.join("bin/agy"));
    let mut starts = SessionStarts::with_runner(config, fixture.receipts(), fixture.fake.clone())
        .unwrap()
        .with_access(access);
    starts.set_application_folders(vec![fixture.root.join("Applications")]);
    starts.set_commands(Default::default());
    starts
}
fn sessions(fixture: &StartFixture) -> Vec<Value> {
    vec![
        json!({"id":"antigravity:old","source":"antigravity","cwd":fixture.home().join("project"),"updatedAt":"2026-12-01T10:00:00Z","parentId":null}),
    ]
}
fn request(fixture: &StartFixture) -> StartRequest {
    StartRequest {
        provider: Provider::Antigravity,
        ..fixture.request()
    }
}
/// The shapes of antigravity.google/docs/cli/headless, as of 1.5.18.
fn init() -> String {
    json!({"event":"init","conversation_id":CONVERSATION,"init":{"cwd":"/p","tools":["run_command"],"permission_mode":"request-review"}}).to_string() + "\n"
}
fn result(id: &str, status: &str, error: &str) -> String {
    json!({"event":"result","result":{"conversation_id":id,"status":status,"response":"","error":error}})
        .to_string()
        + "\n"
}
/// A run that printed `stdout`, and, with a code, ended.
fn runs(fixture: &StartFixture, stdout: &str, code: Option<i32>, stderr: &'static str) {
    *fixture.fake.prints.lock().unwrap() = stdout.into();
    *fixture.fake.on_launch.lock().unwrap() =
        Some(Box::new(move |_, _| code.map(|code| ended(code, stderr))));
}
fn start(fixture: &StartFixture, request: StartRequest) -> StartReceipt {
    let mut starts = starts(fixture, AGY);
    starts.update_offers(&sessions(fixture));
    starts.start(request).unwrap()
}

#[test]
fn a_start_runs_agy_headless_with_its_words_on_standard_input() {
    let fixture = StartFixture::new();
    // Still at work: its first event is enough, and a line half written is none.
    runs(&fixture, &(init() + "{\"event\":\"step_up"), None, "");
    let mut starts = starts(&fixture, AGY);
    starts.update_offers(&sessions(&fixture));
    let text = "--dangerously-skip-permissions \"hi\" %PATH%\n@README.md and more\n";
    let asked = StartRequest {
        text: text.into(),
        ..request(&fixture)
    };
    let receipt = starts.start(asked.clone()).unwrap();
    assert_eq!(receipt.state, "started", "{:?}", receipt.reason);
    assert_eq!(receipt.session_id.as_deref(), Some(CONVERSATION));
    // It says that this is the lesser way: no ACP server is driven here.
    let said = receipt.reason.as_deref().unwrap_or_default();
    // And why: these starts were given no driver.
    assert!(
        said.ends_with("This app was not set up to drive ACP servers."),
        "{said}"
    );
    assert!(
        said.starts_with("Started without Antigravity's ACP server"),
        "{said}"
    );
    assert!(!receipt.handoff_pending);

    let launches = fixture.fake.launches();
    let (plan, input) = &launches[0];
    assert_eq!(plan.executable, fixture.root.join("bin/agy"));
    // All of it: no option that touches permissions, and none of the words.
    assert_eq!(
        plan.arguments,
        [
            "--input-format",
            "stream-json",
            "--output-format",
            "stream-json"
        ]
    );
    let folder = fixture.home().join("project");
    assert_eq!(plan.directory.as_deref(), Some(&*folder));
    // One line, which is one turn, with the words as they were given.
    assert_eq!(input.matches('\n').count(), 1);
    assert!(input.ends_with('\n'));
    assert_eq!(
        serde_json::from_str::<Value>(input).unwrap(),
        json!({"event":"user","message":{"content":text}})
    );
    // Sent once: the same request gives its receipt back.
    assert_eq!(
        starts.start(asked).unwrap().session_id,
        Some(CONVERSATION.into())
    );
    assert_eq!(fixture.fake.launches().len(), 1);
    assert!(fixture.fake.calls.lock().unwrap().is_empty());
}

/// The language server's own gate refuses every call in a test too, with
/// these words: they show whether it was asked.
#[test]
fn the_language_server_is_asked_only_while_it_is_open() {
    const REFUSED: &str = "does not use Antigravity's local service";
    let fixture = StartFixture::new();
    runs(&fixture, &init(), None, "");
    *fixture.fake.on_run.lock().unwrap() = Some(Box::new(|_| ProcessOutput {
        stdout: b"gemini-4-neon-high  Gemini 4 Neon (High)\n".to_vec(),
        ..ended(0, "")
    }));
    let mut open = starts(&fixture, SERVER);
    open.update_offers(&sessions(&fixture));
    let asked = open.start(request(&fixture)).unwrap();
    assert!(asked.reason.unwrap().contains(REFUSED));
    let models = open.models(Provider::Antigravity).unwrap_err();
    assert!(models.to_string().contains(REFUSED));
    assert!(fixture.fake.launches().is_empty());
    assert!(fixture.fake.calls.lock().unwrap().is_empty());

    // `agy` is there and stays where it is: that route never starts it.
    let refused = open.agy().unwrap_err().to_string();
    assert!(refused.contains("local language server"), "{refused}");

    let closed = starts(&fixture, AGY);
    assert!(closed.models(Provider::Antigravity).is_ok());
    let started = start(
        &fixture,
        StartRequest {
            request_id: "99999999-3333-4444-8555-666666666666".into(),
            ..request(&fixture)
        },
    );
    assert_eq!(started.state, "started", "{:?}", started.reason);
    assert_eq!(fixture.fake.launches().len(), 1);
}

#[test]
fn a_run_that_ends_before_it_names_a_session_is_refused_in_agys_words() {
    let unknown = "model nope is not recognized\nAvailable models:\n  gemini-4-neon-high";
    for (stdout, stderr, why) in [
        (
            result("", "ERROR", unknown),
            "another line",
            "model nope is not recognized",
        ),
        (
            String::new(),
            "\u{1b}[31mauthentication required\u{1b}[0m\n\n",
            "authentication required",
        ),
        (String::new(), "", "it ended with code 1"),
    ] {
        let fixture = StartFixture::new();
        runs(&fixture, &stdout, Some(1), stderr);
        let receipt = start(
            &fixture,
            StartRequest {
                folder: String::new(),
                ..request(&fixture)
            },
        );
        assert_eq!(receipt.state, "rejected");
        assert!(receipt.session_id.is_none());
        let reason = receipt.reason.unwrap();
        assert!(reason.contains(&format!("did not start a session: {why}")));
        assert!(!reason.contains("Available models"), "{reason}");
        // Its task folder, made for this start, is gone again, and nothing
        // ran a second time.
        assert!(!fixture
            .root
            .join("tasks/antigravity")
            .join(REQUEST)
            .exists());
        assert_eq!(fixture.fake.launches().len(), 1);
    }
}

#[test]
fn a_run_that_may_have_taken_the_words_is_never_called_refused() {
    // It named a session, then failed: the turn may have run.
    let fixture = StartFixture::new();
    let failed = init() + &result(CONVERSATION, "ERROR", "quota reached");
    runs(&fixture, &failed, Some(1), "");
    let receipt = start(&fixture, request(&fixture));
    assert_eq!(receipt.state, "uncertain");
    assert_eq!(receipt.session_id.as_deref(), Some(CONVERSATION));
    assert_eq!(receipt.reason.as_deref(), Some("quota reached"));

    // It ended well and named none.
    let fixture = StartFixture::new();
    runs(&fixture, "", Some(0), "");
    let receipt = start(&fixture, request(&fixture));
    assert_eq!(receipt.state, "uncertain");
    assert!(receipt.session_id.is_none());

    // It named one and ended well, a turned-down tool's notice included.
    let fixture = StartFixture::new();
    let done = init() + &result(CONVERSATION, "SUCCESS", "");
    runs(&fixture, &done, Some(0), "run_command was not allowed");
    let receipt = start(&fixture, request(&fixture));
    let said = receipt.reason.unwrap_or_default();
    assert_eq!(receipt.state, "started");
    assert!(
        said.starts_with("Started without Antigravity's ACP server"),
        "{said}"
    );
}

#[test]
fn a_named_model_goes_to_agy_which_checks_it_and_never_as_an_option() {
    let fixture = StartFixture::new();
    runs(&fixture, &init(), None, "");
    let named = |model: &str| StartRequest {
        model: Some(model.into()),
        ..request(&fixture)
    };
    assert_eq!(
        start(&fixture, named("gemini-4-neon-high")).state,
        "started"
    );
    let launches = fixture.fake.launches();
    assert_eq!(
        launches[0].0.arguments[4..],
        ["--model", "gemini-4-neon-high"]
    );

    for odd in ["--dangerously-skip-permissions", "two words", ""] {
        let fixture = StartFixture::new();
        let receipt = start(&fixture, named(odd));
        assert_eq!(receipt.state, "rejected", "{odd}");
        assert!(receipt.reason.unwrap().contains("no model named"));
        assert!(fixture.fake.launches().is_empty());
    }
}

#[test]
fn models_are_the_ones_agy_lists() {
    let fixture = StartFixture::new();
    let starts = starts(&fixture, AGY);
    let answer = |code, stdout: &'static str, stderr: &'static str| {
        *fixture.fake.on_run.lock().unwrap() = Some(Box::new(move |_| ProcessOutput {
            stdout: stdout.as_bytes().to_vec(),
            ..ended(code, stderr)
        }));
        starts.models(Provider::Antigravity)
    };
    let list = answer(
        0,
        "Available models:\n\u{1b}[1mgemini-4-neon-xhigh\u{1b}[0m           Gemini 4 Neon (XHigh)\r\ngemini-4-neon-high\tGemini 4 Neon (High)\n\n",
        "",
    )
    .unwrap();
    let rows = list
        .models
        .iter()
        .map(|model| (model.id.as_str(), model.name.as_str()))
        .collect::<Vec<_>>();
    assert_eq!(
        rows,
        [
            ("gemini-4-neon-xhigh", "Gemini 4 Neon (XHigh)"),
            ("gemini-4-neon-high", "Gemini 4 Neon (High)")
        ]
    );
    assert_eq!((list.default.as_deref(), list.aliases), (None, false));
    assert_eq!(
        list.resolve("gemini 4 neon (high)").as_deref(),
        Some("gemini-4-neon-high")
    );
    assert_eq!(*fixture.fake.calls.lock().unwrap(), [["models"]]);

    // It says why it could not; nothing it prints passes for a model.
    let refused = answer(1, "", "authentication required\n").unwrap_err();
    assert!(refused.to_string().contains("authentication required"));
    assert!(answer(0, "Please sign in first\n", "").is_err());
}

#[test]
fn without_its_command_line_it_is_not_offered_and_its_app_takes_no_start() {
    let fixture = StartFixture::new();
    fixture.install("Antigravity.app", false, true);
    let offer = |starts: &SessionStarts| {
        starts
            .offers_for(&sessions(&fixture))
            .into_iter()
            .find(|offer| offer.provider == Provider::Antigravity)
    };
    let with = offer(&starts(&fixture, AGY)).unwrap();
    assert_eq!(with.app, "cli");
    assert_eq!(with.folders, ["~/project"]);
    assert_eq!(offer(&starts(&fixture, SERVER)).unwrap().app, "desktop");
    // The app alone takes a start only through its language server.
    let app = fixture.starts();
    assert!(offer(&app.with_access(AGY)).is_none());
    assert!(offer(&fixture.starts().with_access(SERVER)).is_some());
}

/// It would open the IDE, and take none of the words.
#[test]
fn the_ides_launcher_is_never_run_as_the_command_line() {
    let fixture = StartFixture::new();
    crate::os::private_directory(&fixture.root.join("bin")).unwrap();
    fs::write(fixture.root.join("bin/agy"), "#!/bin/sh\nopen -a IDE\n").unwrap();
    let starts = starts(&fixture, AGY);
    assert!(!starts
        .offers_for(&sessions(&fixture))
        .iter()
        .any(|offer| offer.provider == Provider::Antigravity));
    assert!(starts.models(Provider::Antigravity).is_err());
    let older = StartOffer {
        provider: Provider::Antigravity,
        app: "cli".into(),
        folders: vec!["~/project".into()],
        without_folder: true,
        apps: Vec::new(),
        permissions: Vec::new(),
    };
    let refused = starts.start_with(request(&fixture), &[older]).unwrap();
    assert_eq!(refused.state, "rejected");
    assert!(fixture.fake.launches().is_empty());
    assert!(fixture.fake.calls.lock().unwrap().is_empty());
}

/// Who asks counts as it does for every other client.
#[test]
fn starts_closed_for_agents_alone_still_go_for_the_person() {
    static RULES: [Closed; 2] = [
        closed(&[Use::LocalService], &[By::Here, By::Remote, By::Agent]),
        closed(&[Use::Starts], &[By::Agent]),
    ];
    let fixture = StartFixture::new();
    runs(&fixture, &init(), None, "");
    let starts = starts(&fixture, Access::of(&RULES));
    let offered = |by| {
        starts
            .offers_by(&sessions(&fixture), by)
            .into_iter()
            .filter(|offer| offer.provider == Provider::Antigravity)
            .collect::<Vec<_>>()
    };
    assert!(offered(By::Agent).is_empty());
    assert_eq!(offered(By::Remote).len(), 1);
    let offers = offered(By::Here);
    assert!(matches!(
        starts.start_as(request(&fixture), &offers, By::Agent),
        Err(Failure::Unsupported(_))
    ));
    assert!(fixture.fake.launches().is_empty());
    let started = starts.start_as(request(&fixture), &offers, By::Here);
    assert_eq!(started.unwrap().state, "started");
}

/// Which of Antigravity's routes starts a new session: its command line
/// alone on its route, the language server alone on its own, and, with
/// both on, the command line first, by Antigravity's own order
/// (`agents::provider`).
#[test]
fn a_new_session_starts_with_agy_first_where_both_routes_are_on() {
    use agent_hud_agents::antigravity::routes;
    static BOTH: Access = Access::with_routes(&routes::AGY, &routes::LANGUAGE_SERVER);
    let fixture = StartFixture::new();
    assert!(starts(&fixture, AGY).agy_starts());
    assert!(!starts(&fixture, SERVER).agy_starts());
    assert!(starts(&fixture, BOTH).agy_starts());
    // Its models are then the ones `agy` lists, which a start is checked by.
    let both = starts(&fixture, BOTH);
    *fixture.fake.on_run.lock().unwrap() = Some(Box::new(move |_| ProcessOutput {
        stdout: b"Available models:\ngemini-4-neon-high\tGemini 4 Neon (High)\n".to_vec(),
        ..ended(0, "")
    }));
    let listed = both.models(Provider::Antigravity).unwrap();
    assert_eq!(listed.models[0].id, "gemini-4-neon-high");
    // With no `agy` here the language server starts it, as on its route.
    let mut config = fixture.config();
    config.antigravity_executable = None;
    let mut without = SessionStarts::with_runner(config, fixture.receipts(), fixture.fake.clone())
        .unwrap()
        .with_access(BOTH);
    without.set_commands(Default::default());
    assert!(!without.agy_starts());
}

/// Smart, with both routes on: while the Antigravity app runs, a start that
/// names no model or permission level goes to it, so the person sees the
/// session there (#246); otherwise `agy` starts it, as before.
#[test]
fn a_smart_start_goes_to_the_running_app() {
    use agent_hud_agents::antigravity::routes;
    static BOTH: Access = Access::with_routes(&routes::AGY, &routes::LANGUAGE_SERVER);
    let fixture = StartFixture::new();
    let plain = request(&fixture);
    let mut both = starts(&fixture, BOTH);
    assert!(!both.antigravity_in_app(&plain), "no app runs");
    both.set_antigravity_app(true);
    assert!(both.antigravity_in_app(&plain));
    let named = StartRequest {
        model: Some("gemini-4-neon-high".into()),
        ..plain.clone()
    };
    assert!(!both.antigravity_in_app(&named), "agy names its models");
    let permitted = StartRequest {
        permission: Some("default".into()),
        ..plain.clone()
    };
    assert!(!both.antigravity_in_app(&permitted));
    // With the language server's route closed, the app takes no start.
    let mut agy = starts(&fixture, AGY);
    agy.set_antigravity_app(true);
    assert!(!agy.antigravity_in_app(&plain));
}
