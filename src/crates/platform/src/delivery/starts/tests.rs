use super::super::fixtures::{FakeClaude, StartFixture, JOB, REQUEST, SESSION};
use super::*;
use serde_json::json;

mod antigravity_cli;
#[cfg(windows)]
#[path = "tests/codex_projects.rs"]
mod codex_test_host;
#[cfg(unix)]
#[path = "tests/unix.rs"]
mod codex_test_host;
mod consent;
mod kept;
mod link_test;
mod remote_projects;
mod workspaces;
use codex_test_host::{mock_empty_codex_projects, CODEX_WITHOUT_DESKTOP};

#[test]
fn project_paths_use_native_components_and_portable_home_display() {
    let fixture = StartFixture::new();
    let starts = fixture.starts();
    let home = fixture.home();
    assert_eq!(
        starts.project_folder(
            &home
                .join("project/.claude/worktrees/task")
                .to_string_lossy()
        ),
        Some(home.join("project"))
    );
    assert_eq!(
        starts.project_folder(&home.join(".codex/worktrees/task").to_string_lossy()),
        None
    );
    assert_eq!(
        starts.project_folder(&home.join(".codex/worktrees-other/task").to_string_lossy()),
        Some(home.join(".codex/worktrees-other/task"))
    );
    assert_eq!(
        starts.written(&home.join("project/nested folder")),
        "~/project/nested folder"
    );
}

fn app(starts: &mut SessionStarts, fixture: &StartFixture, provider: Provider) -> Option<String> {
    starts
        .update_offers(&fixture.sessions())
        .into_iter()
        .find(|offer| offer.provider == provider)
        .map(|offer| offer.app)
}

#[test]
fn desktop_apps_are_looked_for_at_every_start() {
    let fixture = StartFixture::new();
    // What a first launch saved does not decide where a session lands.
    let mut config = fixture.config();
    config.claude_desktop = true;
    config.codex_desktop = true;
    let mut starts =
        SessionStarts::with_runner(config, fixture.receipts(), fixture.fake.clone()).unwrap();
    starts.set_application_folders(vec![
        fixture.root.join("Applications"),
        fixture.home().join("Applications"),
    ]);
    mock_empty_codex_projects(&fixture, &mut starts);
    assert_eq!(
        app(&mut starts, &fixture, Provider::Claude).as_deref(),
        Some("cli")
    );
    assert_eq!(
        app(&mut starts, &fixture, Provider::Codex).as_deref(),
        CODEX_WITHOUT_DESKTOP
    );

    fixture.install("Claude.app", false, true);
    fixture.install("ChatGPT.app", true, true);
    assert_eq!(
        app(&mut starts, &fixture, Provider::Claude).as_deref(),
        Some("cli")
    );
    assert_eq!(
        app(&mut starts, &fixture, Provider::Codex).as_deref(),
        Some("cli")
    );

    fixture.install("ChatGPT.app", true, false);
    fixture.install("Codex.app", false, true);
    assert_eq!(
        app(&mut starts, &fixture, Provider::Codex).as_deref(),
        Some("cli")
    );

    fixture.install("Claude.app", false, false);
    fixture.install("Codex.app", false, false);
    assert_eq!(
        app(&mut starts, &fixture, Provider::Claude).as_deref(),
        Some("cli")
    );
    assert_eq!(
        app(&mut starts, &fixture, Provider::Codex).as_deref(),
        CODEX_WITHOUT_DESKTOP
    );

    assert_eq!(starts.start_apps(Provider::Claude), Vec::<StartApp>::new());
    // An app in ~/Applications counts as well.
    fixture.install("Claude.app", true, true);
    let mut later = fixture.starts();
    assert_eq!(
        later.start_apps(Provider::Claude),
        vec![StartApp::Cli, StartApp::Desktop]
    );
    assert_eq!(
        app(&mut later, &fixture, Provider::Claude).as_deref(),
        Some("cli")
    );
}

#[test]
fn managed_start_rejects_background_jobs_and_keeps_receipt_identity_distinct() {
    let fixture = StartFixture::new();
    let mut starts = fixture.starts();
    let offers = starts.update_offers(&fixture.sessions());
    let launch = |app| StartRequest {
        app,
        ..fixture.request()
    };
    for app in [None, Some(StartApp::Desktop)] {
        assert!(matches!(
            starts.start_managed(launch(app), &offers, By::Remote),
            Err(Failure::Unsupported(_))
        ));
    }
    let cli = launch(Some(StartApp::Cli));
    let receipt = starts
        .start_managed(cli.clone(), &offers, By::Remote)
        .unwrap();
    assert_eq!(receipt.state, "rejected");
    assert_eq!(fixture.fake.ran("--bg"), 0);
    assert!(matches!(starts.start(cli), Err(Failure::IdentityConflict)));
    let normal = StartRequest {
        request_id: uuid::Uuid::new_v4().to_string(),
        ..launch(Some(StartApp::Cli))
    };
    assert_eq!(starts.start(normal.clone()).unwrap().state, "started");
    assert!(matches!(
        starts.start_managed(normal, &offers, By::Remote),
        Err(Failure::IdentityConflict)
    ));
    assert_eq!(fixture.fake.ran("--bg"), 1);
}

#[test]
fn manager_starts_are_scoped_to_one_provisioned_folder_and_request() {
    let fixture = StartFixture::new();
    let mut starts = fixture.starts();
    let offers = starts.update_offers(&fixture.sessions());
    let home = fixture.home();
    let root = home.join(".agenthud/workspaces");
    let chief = root.join("chief");
    let other = root.join("other");
    crate::os::private_directory(&chief).unwrap();
    crate::os::private_directory(&other).unwrap();
    let mut req = StartRequest {
        app: Some(StartApp::Cli),
        ..fixture.request()
    };
    let launch = |req: &StartRequest, path: &Path| {
        starts.start_manager(req.clone(), &offers, By::Remote, path)
    };
    assert!(matches!(launch(&req, &chief), Err(Failure::Rejected(_))));
    req.folder.clear();
    for invalid in [home.join("project"), root.join("missing"), root.join("..")] {
        assert!(matches!(launch(&req, &invalid), Err(Failure::Rejected(_))));
    }
    // The fake Claude doesn't support a managed turn. It must leave the
    // directory in place, keep the receipt and never try a background job.
    assert_eq!(launch(&req, &chief).unwrap().state, "rejected");
    assert!(chief.is_dir());
    assert_eq!(launch(&req, &chief).unwrap().state, "rejected");
    assert!(matches!(
        launch(&req, &other),
        Err(Failure::IdentityConflict)
    ));
    assert!(matches!(
        starts.start_managed(req, &offers, By::Remote),
        Err(Failure::IdentityConflict)
    ));
    assert_eq!(fixture.fake.ran("--bg"), 0);
}

#[test]
fn side_chat_adds_a_trusted_instruction_and_keeps_its_parent_on_retry() {
    let fixture = StartFixture::new();
    let mut starts = fixture.starts();
    starts.update_offers(&fixture.sessions());
    let request = fixture.request();
    let start =
        |id| starts.start_side_chat(request.clone(), &starts.offers, By::default(), id, false);
    assert_eq!(start(REQUEST).unwrap().state, "started");
    assert_eq!(start(REQUEST).unwrap().state, "started");
    assert!(matches!(start(SESSION), Err(Failure::IdentityConflict)));
    assert!(matches!(
        starts.start(request.clone()),
        Err(Failure::IdentityConflict)
    ));
    let calls = fixture.fake.calls.lock().unwrap();
    assert_eq!(calls.len(), 1);
    let args = &calls[0];
    assert_eq!(args[0], "--append-system-prompt");
    assert!(args[1].contains(REQUEST) && args[1].contains("read_session"));
    assert!(!args[1].contains(&request.text));
    assert_eq!(args.last(), Some(&request.text));
}

#[test]
fn a_claude_start_moves_only_where_the_desktop_app_is_installed() {
    let fixture = StartFixture::new();
    let mut starts = fixture.starts();
    starts.update_offers(&fixture.sessions());
    let receipt = starts.start(fixture.request()).unwrap();
    assert_eq!(receipt.state, "started");
    assert_eq!(receipt.channel, Some(agent_hud_agents::brand::Means::Run));
    assert_eq!(receipt.session_id.as_deref(), Some(SESSION));
    assert_eq!(receipt.job_id.as_deref(), Some(JOB));
    assert!(!receipt.handoff_pending);
    assert!(starts.pending_handoffs().is_empty());

    let fixture = StartFixture::new();
    fixture.install("Claude.app", true, true);
    let mut starts = fixture.starts();
    starts.update_offers(&fixture.sessions());
    let receipt = starts
        .start(StartRequest {
            app: Some(StartApp::Desktop),
            ..fixture.request()
        })
        .unwrap();
    assert!(receipt.handoff_pending);
    assert_eq!(
        fixture.fake.calls.lock().unwrap()[0],
        vec![
            "--permission-mode",
            "default",
            "--bg",
            "--",
            "Look at the failing test"
        ]
    );
    // The receipt is on disk, so a relaunch finds the move it still owes.
    let relaunched = fixture.starts();
    assert_eq!(relaunched.pending_handoffs().len(), 1);
    assert_eq!(
        relaunched.pending_handoffs()[0].session_id.as_deref(),
        Some(SESSION)
    );
}

#[test]
fn a_turn_that_ended_with_a_question_moves_and_the_receipt_is_saved() {
    let fixture = StartFixture::new();
    fixture.install("Claude.app", false, true);
    let mut starts = fixture.starts();
    starts.update_offers(&fixture.sessions());
    let mut receipt = starts
        .start(StartRequest {
            app: Some(StartApp::Desktop),
            ..fixture.request()
        })
        .unwrap();
    assert_eq!(starts.handoff_check(&receipt), HandoffCheck::Wait);
    assert!(!starts.handoff_if_stopped(&mut receipt).unwrap());
    assert_eq!(fixture.fake.ran("stop"), 0);

    // `blocked`: the first turn stopped on a question for the user.
    fixture.fake.set_turn("blocked", Some("idle"));
    assert_eq!(starts.handoff_check(&receipt), HandoffCheck::Ready);
    assert!(starts.handoff_if_stopped(&mut receipt).unwrap());
    assert_eq!(fixture.fake.ran("stop"), 1);
    assert_eq!(
        fixture.fake.opened(),
        vec![format!("claude://resume?session={SESSION}")]
    );
    assert!(!receipt.handoff_pending);
    assert!(!fixture.saved_receipt().handoff_pending);
    assert!(starts.pending_handoffs().is_empty());
    // A retried phone request gets the saved receipt and starts nothing.
    assert!(
        !starts
            .start(StartRequest {
                app: Some(StartApp::Desktop),
                ..fixture.request()
            })
            .unwrap()
            .handoff_pending
    );
    assert_eq!(fixture.fake.ran("--bg"), 1);
}

#[test]
fn a_running_turn_waits_and_a_session_held_elsewhere_is_left_alone() {
    let fixture = StartFixture::new();
    fixture.install("Claude.app", false, true);
    let mut starts = fixture.starts();
    starts.update_offers(&fixture.sessions());
    let receipt = starts
        .start(StartRequest {
            app: Some(StartApp::Desktop),
            ..fixture.request()
        })
        .unwrap();

    // Background work the turn left running keeps the job.
    fixture.fake.set_turn("working", Some("idle"));
    assert_eq!(starts.handoff_check(&receipt), HandoffCheck::Wait);
    // A finished state the registry has not caught up with waits for it.
    fixture.fake.set_turn("done", Some("busy"));
    assert_eq!(starts.handoff_check(&receipt), HandoffCheck::Wait);
    // A turn waiting on an approval is still at work.
    fixture.fake.set_turn("blocked", Some("waiting"));
    assert_eq!(starts.handoff_check(&receipt), HandoffCheck::Wait);
    fixture.fake.set_turn("done", Some("idle"));
    assert_eq!(starts.handoff_check(&receipt), HandoffCheck::Ready);
    // The background service's own processes are not another client.
    fixture.fake.set_registry("daemon-worker", "idle");
    assert_eq!(starts.handoff_check(&receipt), HandoffCheck::Ready);
    // A job state Claude Code did not classify: the idle registry decides.
    fixture.fake.set_turn("failed", Some("idle"));
    assert_eq!(starts.handoff_check(&receipt), HandoffCheck::Ready);
    fixture.fake.set_turn("failed", None);
    assert_eq!(starts.handoff_check(&receipt), HandoffCheck::Wait);
    // An earlier move stopped the job but did not finish: it moves again.
    fixture.fake.set_turn("stopped", None);
    assert_eq!(starts.handoff_check(&receipt), HandoffCheck::Ready);

    // The desktop app (or a terminal) holds the session now.
    fixture.fake.set_turn("done", None);
    fixture.fake.set_registry("interactive", "idle");
    assert!(matches!(
        starts.handoff_check(&receipt),
        HandoffCheck::Drop(_)
    ));

    fixture.fake.set_turn("done", None);
    fixture.install("Claude.app", false, false);
    let HandoffCheck::Drop(reason) = starts.handoff_check(&receipt) else {
        panic!("a removed desktop app cannot take the session");
    };
    let mut dropped = receipt.clone();
    starts.drop_handoff(&mut dropped, reason).unwrap();
    assert!(!fixture.saved_receipt().handoff_pending);
    assert!(fixture.saved_receipt().reason.is_some());
    assert!(starts.pending_handoffs().is_empty());
    assert_eq!(fixture.fake.ran("stop"), 0);
}

fn settings(fixture: &StartFixture) -> Value {
    serde_json::from_slice(&fs::read(fixture.home().join(".claude.json")).unwrap()).unwrap()
}

fn without_project(request_id: &str) -> StartRequest {
    StartRequest {
        provider: Provider::Claude,
        request_id: request_id.into(),
        text: "Plan a trip".into(),
        folder: String::new(),
        title: None,
        model: None,
        reasoning_effort: None,
        app: None,
        permission: None,
    }
}

#[test]
fn codex_refuses_either_start_selection_before_creating_a_receipt() {
    let fixture = StartFixture::new();
    fixture.install("Codex.app", false, true);
    let mut starts = fixture.starts();
    starts.update_offers(&fixture.sessions());
    assert!(starts.model_at_start(Provider::Codex));
    assert!(starts.effort_at_start(Provider::Codex));
    for (model, effort) in [(Some("gpt-6-luna"), None), (None, Some("high"))] {
        let request = StartRequest {
            provider: Provider::Codex,
            app: Some(StartApp::Desktop),
            model: model.map(str::to_owned),
            reasoning_effort: effort.map(str::to_owned),
            ..without_project(REQUEST)
        };
        assert!(
            matches!(starts.start(request), Err(Failure::Unsupported(message)) if message.contains("the Codex that takes it"))
        );
        assert!(fs::read_dir(fixture.receipts()).unwrap().next().is_none());
    }
}

#[test]
fn claude_desktop_refuses_a_named_model_before_creating_a_receipt() {
    let fixture = StartFixture::new();
    let starts = fixture.starts();
    assert!(starts.model_at_start(Provider::Claude));
    fixture.install("Claude.app", false, true);
    let mut starts = fixture.starts();
    starts.update_offers(&fixture.sessions());
    // The desktop app takes the session in after its first turn and runs
    // the rest in the model chosen in the app.
    assert!(starts.model_at_start(Provider::Claude));
    let request = StartRequest {
        app: Some(StartApp::Desktop),
        model: Some("haiku".into()),
        ..without_project(REQUEST)
    };
    assert!(
        matches!(starts.start(request), Err(Failure::Unsupported(message)) if message.contains("Claude desktop app"))
    );
    assert!(fs::read_dir(fixture.receipts()).unwrap().next().is_none());
    assert!(fixture.fake.calls.lock().unwrap().is_empty());
}

#[test]
fn claude_offers_a_task_with_no_project_like_codex() {
    let fixture = StartFixture::new();
    let mut starts = fixture.starts();
    if CODEX_WITHOUT_DESKTOP.is_none() {
        fixture.install("ChatGPT.app", false, true);
    }
    mock_empty_codex_projects(&fixture, &mut starts);
    // The fixture trusts only the home folder; the task folder is outside it.
    let offers = starts.update_offers(&[]);
    for provider in [Provider::Claude, Provider::Codex] {
        let offer = offers
            .iter()
            .find(|offer| offer.provider == provider)
            .unwrap();
        assert!(offer.without_folder);
        assert!(offer.folders.is_empty());
    }
}

#[test]
fn the_first_claude_task_with_no_project_trusts_the_task_folder() {
    let fixture = StartFixture::new();
    // The key as Claude Code spells a folder in its settings.
    let root = fixture.root.join("tasks").join("claude");
    let key = claude_key(&root);
    let mut starts = fixture.starts();
    starts.update_offers(&fixture.sessions());

    let receipt = starts.start(without_project(REQUEST)).unwrap();
    assert_eq!(receipt.state, "started");
    assert!(root.join(REQUEST).is_dir());
    assert_eq!(
        fixture.fake.calls.lock().unwrap()[0],
        vec!["--permission-mode", "default", "--bg", "--", "Plan a trip"]
    );
    let after = settings(&fixture);
    assert_eq!(after["projects"][&key]["hasTrustDialogAccepted"], true);
    assert_eq!(after["projects"][&key]["allowedTools"], json!([]));
    // The folders Claude Code trusted before stay trusted.
    let home = claude_key(&fixture.home());
    assert_eq!(after["projects"][&home]["hasTrustDialogAccepted"], true);

    // Later tasks find it trusted and leave the settings as they are.
    let written = fs::read(fixture.home().join(".claude.json")).unwrap();
    let later = "33333333-4444-4555-8666-777777777777";
    assert_eq!(
        starts.start(without_project(later)).unwrap().state,
        "started"
    );
    assert_eq!(
        fs::read(fixture.home().join(".claude.json")).unwrap(),
        written
    );
}

#[test]
fn trusting_the_task_folder_keeps_what_claude_code_wrote() {
    let fixture = StartFixture::new();
    let root = claude_key(&fixture.root.join("tasks").join("claude"));
    let home = claude_key(&fixture.home());
    fs::write(
        fixture.home().join(".claude.json"),
        serde_json::to_vec(&json!({
            "numStartups": 28,
            "projects": {
                home.clone(): {"hasTrustDialogAccepted": true},
                root.clone(): {"hasTrustDialogAccepted": false, "allowedTools": ["Bash"], "lastCost": 1.5},
            },
        }))
        .unwrap(),
    )
    .unwrap();
    let mut starts = fixture.starts();
    starts.update_offers(&[]);
    assert_eq!(
        starts.start(without_project(REQUEST)).unwrap().state,
        "started"
    );
    let after = settings(&fixture);
    assert_eq!(after["numStartups"], 28);
    assert_eq!(
        after["projects"][&home],
        json!({"hasTrustDialogAccepted": true})
    );
    assert_eq!(
        after["projects"][&root],
        json!({"hasTrustDialogAccepted": true, "allowedTools": ["Bash"], "lastCost": 1.5})
    );
}

#[test]
fn trusting_the_task_folder_changes_only_its_entry() {
    let fixture = StartFixture::new();
    let root = fixture.root.join("tasks").join("claude");
    let key = serde_json::to_string(&claude_key(&root)).unwrap();
    let file = fixture.home().join(".claude.json");
    // Claude Code's own order, not alphabetical.
    let before = format!(
        "{{\n  \"numStartups\": 28,\n  \"projects\": {{\n    {key}: {{\n      \"allowedTools\": [],\n      \"hasTrustDialogAccepted\": false\n    }}\n  }},\n  \"autoUpdates\": false\n}}\n"
    );
    fs::write(&file, &before).unwrap();
    fixture.starts().trust_task_folder().unwrap();
    assert_eq!(
        fs::read_to_string(&file).unwrap(),
        before.replace(
            "\"hasTrustDialogAccepted\": false",
            "\"hasTrustDialogAccepted\": true"
        )
    );
}

#[test]
fn settings_that_do_not_read_are_left_alone() {
    let fixture = StartFixture::new();
    // Half written, as a Claude Code mid-save might leave it.
    fs::write(fixture.home().join(".claude.json"), b"{\"projects\": {").unwrap();
    let mut starts = fixture.starts();
    starts.update_offers(&[]);
    assert!(matches!(
        starts.start(without_project(REQUEST)),
        Err(Failure::Unavailable(_))
    ));
    assert_eq!(
        fs::read(fixture.home().join(".claude.json")).unwrap(),
        b"{\"projects\": {"
    );
    assert_eq!(fixture.fake.ran("--bg"), 0);
}

#[test]
fn launch_trusts_the_task_folder_only_where_claude_code_is_set_up() {
    let fixture = StartFixture::new();
    // As Claude Code looks it up: with forward slashes on Windows.
    let key = super::claude_key(&fixture.root.join("tasks").join("claude"));
    fixture.starts().trust_task_folder().unwrap();
    assert_eq!(
        settings(&fixture)["projects"][&key]["hasTrustDialogAccepted"],
        true
    );

    // No Claude Code command: its settings are not touched.
    let fixture = StartFixture::new();
    let before = fs::read(fixture.home().join(".claude.json")).unwrap();
    let mut config = fixture.config();
    // Fixed as none: None would look on this computer.
    config.claude_executable = Some(PathBuf::new());
    SessionStarts::with_runner(config, fixture.receipts(), fixture.fake.clone())
        .unwrap()
        .trust_task_folder()
        .unwrap();
    assert_eq!(
        fs::read(fixture.home().join(".claude.json")).unwrap(),
        before
    );

    // Claude Code never ran: no settings file is made for it.
    fs::remove_file(fixture.home().join(".claude.json")).unwrap();
    fixture.starts().trust_task_folder().unwrap();
    assert!(!fixture.home().join(".claude.json").exists());
}

const HARNESS_SESSION: &str = "session-11111111-2222-4333-8444-555555555555";

fn harness_request(fixture: &StartFixture) -> StartRequest {
    StartRequest {
        provider: Provider::DeepSeek,
        ..fixture.request()
    }
}
/// The fixture's session list with a DeepSeek Harness session in the project.
fn harness_sessions(fixture: &StartFixture) -> Vec<Value> {
    let mut sessions = fixture.sessions();
    sessions.push(json!({"id":format!("deepseek:{HARNESS_SESSION}"),"source":"deepseek","cwd":fixture.home().join("project"),"updatedAt":"2026-10-21T10:00:00Z","parentId":null}));
    sessions
}
/// A running host checks in immediately. A cold host checks in only when
/// the runner opens the desktop app, however long the start takes to reach it.
fn harness_host(
    channel: &Path,
    on_open: Option<&FakeClaude>,
    answer: Value,
) -> std::thread::JoinHandle<Value> {
    let hosts = channel.join("hosts");
    let check_in = move || {
        crate::os::private_directory(&hosts).unwrap();
        fs::write(hosts.join("777.json"), br#"{"at":1,"desktop":true}"#).unwrap();
    };
    if let Some(runner) = on_open {
        *runner.on_open.lock().unwrap() = Some(Box::new(check_in));
    } else {
        check_in();
    }
    let channel = channel.to_path_buf();
    std::thread::spawn(move || {
        for _ in 0..500 {
            // As the plugin does: only `.json` requests (Agent HUD writes
            // each through a `.tmp` beside it first), answered by a rename.
            let asked = fs::read_dir(channel.join("starts/777"))
                .ok()
                .and_then(|files| {
                    files
                        .flatten()
                        .find(|entry| entry.path().extension().is_some_and(|e| e == "json"))
                })
                .and_then(|entry| {
                    let value =
                        serde_json::from_slice::<Value>(&fs::read(entry.path()).ok()?).ok()?;
                    let temp = entry.path().with_extension("answer");
                    fs::write(&temp, answer.to_string()).ok()?;
                    fs::rename(&temp, entry.path()).ok()?;
                    Some(value)
                });
            if let Some(asked) = asked {
                return asked;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        panic!("no start was asked of the Harness host");
    })
}

#[test]
fn harness_is_offered_with_its_plugin_and_a_host_or_the_desktop_app() {
    let fixture = StartFixture::new();
    let channel = fixture.root.join("deepseek-channel");
    let offered = |starts: &mut SessionStarts| {
        starts
            .update_offers(&harness_sessions(&fixture))
            .into_iter()
            .find(|offer| offer.provider == Provider::DeepSeek)
    };
    // No channel: the product's own starts, which the phone reads.
    assert!(offered(&mut fixture.starts()).is_none());
    let mut starts = fixture
        .starts()
        .with_deepseek_channel(Some(DeepSeekChannel::new(channel.clone())));
    // The plugin is not installed: its folders are missing.
    fixture.install("DeepSeek Harness.app", false, true);
    assert!(offered(&mut starts).is_none());
    crate::os::private_directory(&channel.join("hosts")).unwrap();
    let offer = offered(&mut starts).unwrap();
    assert_eq!(offer.app, "desktop");
    assert_eq!(offer.folders, ["~/project"]);
    // Neither a running host nor the app to open.
    fixture.install("DeepSeek Harness.app", false, false);
    assert!(offered(&mut starts).is_none());
    fs::write(
        channel.join("hosts/777.json"),
        br#"{"at":1,"desktop":false}"#,
    )
    .unwrap();
    assert_eq!(offered(&mut starts).unwrap().app, "cli");
}

#[test]
fn harness_offers_its_own_workspaces_after_its_recent_folders() {
    let fixture = StartFixture::new();
    let channel = fixture.root.join("deepseek-channel");
    crate::os::private_directory(&channel.join("hosts")).unwrap();
    fixture.install("DeepSeek Harness.app", false, true);
    let home = fixture.home();
    for folder in ["project", "Documents/old-workspace"] {
        fs::create_dir_all(home.join(folder)).unwrap(); // plain directory
    }
    let storages = home.join(".dsh").join("storages");
    fs::create_dir_all(&storages).unwrap(); // plain directory
    let path = |folder: &str| home.join(folder).to_string_lossy().into_owned();
    fs::write(
        storages.join("workspace.json"),
        json!({
            "global": {"workspaceIds": ["w-old", "w-project", "w-gone", "w-relative"]},
            "tables": {"workspaces": {
                "w-project": {"path": path("project")},
                "w-old": {"path": path("Documents/old-workspace")},
                "w-gone": {"path": path("removed")},
                "w-relative": {"path": "relative/folder"}
            }}
        })
        .to_string(),
    )
    .unwrap();
    let mut starts = fixture
        .starts()
        .with_deepseek_channel(Some(DeepSeekChannel::new(channel)));
    let offer = starts
        .update_offers(&harness_sessions(&fixture))
        .into_iter()
        .find(|offer| offer.provider == Provider::DeepSeek)
        .unwrap();
    // The recent session's folder first, then the workspace no session has
    // used lately; a missing or relative workspace is left out.
    assert_eq!(offer.folders, ["~/project", "~/Documents/old-workspace"]);
}

#[test]
fn a_harness_start_opens_the_desktop_app_when_no_host_runs() {
    let fixture = StartFixture::new();
    let channel = fixture.root.join("deepseek-channel");
    crate::os::private_directory(&channel.join("hosts")).unwrap();
    fixture.install("DeepSeek Harness.app", false, true);
    let mut starts = fixture
        .starts()
        .with_deepseek_channel(Some(DeepSeekChannel::new(channel.clone())));
    starts.update_offers(&harness_sessions(&fixture));
    let host = harness_host(
        &channel,
        Some(&fixture.fake),
        json!({"takenAt":1,"sessionId":HARNESS_SESSION,"startedAt":2}),
    );
    let receipt = starts.start(harness_request(&fixture)).unwrap();
    assert_eq!(receipt.state, "started", "{:?}", receipt.reason);
    assert_eq!(
        receipt.session_id,
        Some(format!("deepseek:{HARNESS_SESSION}"))
    );
    assert_eq!(fixture.fake.opened(), ["dsh://open"]);
    let asked = host.join().unwrap();
    assert_eq!(asked["cwd"], json!(fixture.home().join("project")));
    assert_eq!(asked["text"], "Look at the failing test");
    assert_eq!(asked["id"], REQUEST);
    // The same request again returns the saved receipt and asks nothing new.
    let again = starts.start(harness_request(&fixture)).unwrap();
    assert_eq!(again.session_id, receipt.session_id);
    assert_eq!(fixture.fake.opened().len(), 1);
}

#[test]
fn a_harness_start_reports_what_harness_refused() {
    let fixture = StartFixture::new();
    let channel = fixture.root.join("deepseek-channel");
    let mut starts = fixture
        .starts()
        .with_deepseek_channel(Some(DeepSeekChannel::new(channel.clone())));
    let host = harness_host(
        &channel,
        None,
        json!({"takenAt":1,"refused":"no such folder"}),
    );
    starts.update_offers(&harness_sessions(&fixture));
    let receipt = starts.start(harness_request(&fixture)).unwrap();
    host.join().unwrap();
    assert_eq!(receipt.state, "rejected");
    assert!(receipt.reason.unwrap().contains("no such folder"));
    assert!(receipt.session_id.is_none());
    // A running host is used as it is: the app is not opened.
    assert!(fixture.fake.opened().is_empty());
}

use super::super::process::ProcessOutput;

/// Starts that find Pi and OpenCode at fake paths, with Pi's agent folder
/// and OpenCode's data folder inside the fixture.
fn run_starts(fixture: &StartFixture, installed: &[Provider]) -> SessionStarts {
    let mut config = fixture.config();
    config.environment.insert(
        "PI_CODING_AGENT_DIR".into(),
        fixture.root.join("pi-agent").to_string_lossy().into(),
    );
    config.environment.insert(
        "XDG_DATA_HOME".into(),
        fixture.root.join("xdg-data").to_string_lossy().into(),
    );
    let mut starts =
        SessionStarts::with_runner(config, fixture.receipts(), fixture.fake.clone()).unwrap();
    starts.set_application_folders(Vec::new());
    starts.set_commands(
        installed
            .iter()
            .map(|provider| (*provider, fixture.root.join("bin").join(provider.as_str())))
            .collect(),
    );
    starts
}
/// The fixture's sessions with a Pi and an OpenCode session in the project.
fn run_sessions(fixture: &StartFixture) -> Vec<Value> {
    let mut sessions = fixture.sessions();
    for (id, source) in [("pi:01a1cbbb", "pi"), ("opencode:ses_1", "opencode")] {
        sessions.push(json!({"id":id,"source":source,"cwd":fixture.home().join("project"),"updatedAt":"2026-10-21T11:00:00Z","parentId":null}));
    }
    sessions
}
fn ended(code: i32, stderr: &str) -> ProcessOutput {
    ProcessOutput {
        code: Some(code),
        stdout: Vec::new(),
        stderr: stderr.as_bytes().to_vec(),
        timed_out: false,
    }
}

#[test]
fn pi_and_opencode_are_offered_only_where_their_command_line_is() {
    let fixture = StartFixture::new();
    let offered = |starts: &SessionStarts| {
        starts
            .offers_by(&run_sessions(&fixture), By::Here)
            .into_iter()
            .map(|offer| offer.provider)
            .collect::<Vec<_>>()
    };
    let mut expected = vec![Provider::Claude];
    if CODEX_WITHOUT_DESKTOP.is_some() {
        expected.push(Provider::Codex);
    }
    assert_eq!(offered(&run_starts(&fixture, &[])), expected);
    expected.push(Provider::OpenCode);
    assert_eq!(
        offered(&run_starts(&fixture, &[Provider::OpenCode])),
        expected
    );
    let starts = run_starts(&fixture, &[Provider::Pi, Provider::OpenCode]);
    let offers = starts.offers_by(&run_sessions(&fixture), By::Here);
    let agent_offers = starts.offers_by(&run_sessions(&fixture), By::Agent);
    for provider in [Provider::Pi, Provider::OpenCode] {
        assert!(!agent_offers.iter().any(|o| o.provider == provider));
        let request = StartRequest {
            provider,
            ..fixture.request()
        };
        assert!(matches!(
            starts.start_as(request, &offers, By::Agent),
            Err(Failure::Unsupported(_))
        ));
        assert!(fixture.fake.launches().is_empty());
        let offer = offers
            .iter()
            .find(|offer| offer.provider == provider)
            .unwrap();
        // A run of the command line, in its own sessions' projects or a task
        // folder of its own.
        assert_eq!(offer.app, "cli");
        assert_eq!(offer.folders, ["~/project"]);
        assert!(offer.without_folder);
    }
}

#[test]
fn pi_files_a_session_under_its_folder_spelled_with_dashes() {
    assert_eq!(
        pi_names(Path::new(r"\Users\me\my project")),
        ["--Users-me-my project--"]
    );
    assert_eq!(
        pi_names(Path::new(r"C:\Users\me\proj")),
        ["--C--Users-me-proj--"]
    );
}
fn pi_names(folder: &Path) -> Vec<String> {
    super::runs::pi_folders(folder)
}

#[test]
fn a_pi_start_runs_pi_with_its_first_message_on_standard_input() {
    let fixture = StartFixture::new();
    let mut starts = run_starts(&fixture, &[Provider::Pi]);
    starts.offers = starts.offers_by(&run_sessions(&fixture), By::Here);
    let sessions = fixture.root.join("pi-agent/sessions");
    // Pi saves the session under the id it was given, in the folder it runs in.
    *fixture.fake.on_launch.lock().unwrap() = Some(Box::new(move |plan, _| {
        let folder = plan.directory.as_ref().unwrap();
        let id = &plan.arguments[2];
        let saved = sessions.join(&super::runs::pi_folders(folder)[0]);
        crate::os::private_directory(&saved).unwrap();
        fs::write(
            saved.join(format!("2026-11-19T15-27-22-581Z_{id}.jsonl")),
            "{}",
        )
        .unwrap();
        None
    }));
    let text = "@README.md says \"hi\" %PATH%\nand more";
    let receipt = starts
        .start_as(
            StartRequest {
                provider: Provider::Pi,
                text: text.into(),
                ..fixture.request()
            },
            &starts.offers,
            By::Here,
        )
        .unwrap();
    assert_eq!(receipt.state, "started", "{:?}", receipt.reason);
    assert_eq!(receipt.session_id, Some(format!("pi:{REQUEST}")));
    let launches = fixture.fake.launches();
    let (plan, input) = &launches[0];
    assert_eq!(plan.executable, fixture.root.join("bin/pi"));
    assert_eq!(plan.arguments, ["-p", "--session-id", REQUEST]);
    assert_eq!(
        plan.directory.as_deref(),
        Some(&*fixture.home().join("project"))
    );
    // Told its folder by PWD too, which OpenCode reads first.
    assert_eq!(
        plan.environment.get("PWD").map(PathBuf::from),
        Some(fixture.home().join("project"))
    );
    // The words go in whole on standard input, never as an argument.
    assert_eq!(input, text);
    // Started once: the same request returns its receipt.
    let again = starts
        .start_as(
            StartRequest {
                provider: Provider::Pi,
                text: text.into(),
                ..fixture.request()
            },
            &starts.offers,
            By::Here,
        )
        .unwrap();
    assert_eq!(again.session_id, receipt.session_id);
    assert_eq!(fixture.fake.launches().len(), 1);

    let parent = format!("pi:{REQUEST}");
    let side = starts
        .start_side_chat(
            StartRequest {
                provider: Provider::Pi,
                request_id: SESSION.into(),
                text: text.into(),
                ..fixture.request()
            },
            &starts.offers,
            By::Here,
            &parent,
            false,
        )
        .unwrap();
    assert_eq!(side.session_id, Some(format!("pi:{SESSION}")));
    let launches = fixture.fake.launches();
    let (plan, input) = &launches[1];
    assert_eq!(plan.arguments[3], "--append-system-prompt");
    assert!(plan.arguments[4].contains(&parent) && !plan.arguments[4].contains(text));
    assert_eq!(input, text);
}

#[test]
fn a_run_that_ends_before_it_saves_a_session_is_refused_with_what_it_said() {
    let fixture = StartFixture::new();
    let mut starts = run_starts(&fixture, &[Provider::Pi]);
    starts.offers = starts.offers_by(&run_sessions(&fixture), By::Here);
    *fixture.fake.on_launch.lock().unwrap() = Some(Box::new(|_, _| {
        Some(ended(
            1,
            "Warning: creating a new session\n\u{1b}[91m\u{1b}[1mError: \u{1b}[0mNo API key found for mock\n\u{1b}[0m\n",
        ))
    }));
    let receipt = starts
        .start_as(
            StartRequest {
                provider: Provider::Pi,
                folder: String::new(),
                ..fixture.request()
            },
            &starts.offers,
            By::Here,
        )
        .unwrap();
    assert_eq!(receipt.state, "rejected");
    assert!(receipt.session_id.is_none());
    // The last line it wrote says why.
    assert!(receipt
        .reason
        .unwrap()
        .contains("Pi ended before it started a session: Error: No API key found for mock"));
    // Its task folder, made for this start, is gone again.
    assert!(!fixture.root.join("tasks/pi").join(REQUEST).exists());
}

#[test]
fn a_run_starts_in_the_clients_own_model() {
    let fixture = StartFixture::new();
    let mut starts = run_starts(&fixture, &[Provider::OpenCode]);
    starts.offers = starts.offers_by(&run_sessions(&fixture), By::Here);
    let receipt = starts
        .start_as(
            StartRequest {
                provider: Provider::OpenCode,
                model: Some("anthropic/claude-sonnet".into()),
                reasoning_effort: None,
                ..fixture.request()
            },
            &starts.offers,
            By::Here,
        )
        .unwrap();
    assert_eq!(receipt.state, "rejected");
    assert!(receipt.reason.unwrap().contains("model it chooses itself"));
    assert!(fixture.fake.launches().is_empty());
    assert!(!starts.model_at_start(Provider::OpenCode));
}

#[test]
fn an_opencode_start_finds_its_new_session_in_opencodes_database() {
    let fixture = StartFixture::new();
    let mut starts = run_starts(&fixture, &[Provider::OpenCode]);
    starts.offers = starts.offers_by(&run_sessions(&fixture), By::Here);
    let data = fixture.root.join("xdg-data/opencode");
    // OpenCode 1.19's table, as far as a start reads it: an older session in
    // the same folder, a task's child session and another folder's session
    // are not the one this run made.
    *fixture.fake.on_launch.lock().unwrap() = Some(Box::new(move |plan, _| {
        let folder = plan
            .directory
            .as_ref()
            .unwrap()
            .to_string_lossy()
            .into_owned();
        crate::os::private_directory(&data).unwrap();
        let db = rusqlite::Connection::open(data.join("opencode.db")).unwrap();
        db.execute_batch(
            "CREATE TABLE session (id text PRIMARY KEY, parent_id text, directory text NOT NULL, time_created integer NOT NULL)",
        )
        .unwrap();
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_millis() as i64;
        for (id, parent, directory, at) in [
            ("ses_old", None, folder.as_str(), now - 60_000),
            ("ses_new", None, folder.as_str(), now + 5),
            ("ses_task", Some("ses_new"), folder.as_str(), now + 9),
            ("ses_elsewhere", None, "/elsewhere", now),
        ] {
            db.execute(
                "INSERT INTO session VALUES (?1, ?2, ?3, ?4)",
                rusqlite::params![id, parent, directory, at],
            )
            .unwrap();
        }
        None
    }));
    let receipt = starts
        .start_as(
            StartRequest {
                provider: Provider::OpenCode,
                folder: String::new(),
                ..fixture.request()
            },
            &starts.offers,
            By::Here,
        )
        .unwrap();
    assert_eq!(receipt.state, "started", "{:?}", receipt.reason);
    assert_eq!(receipt.session_id.as_deref(), Some("opencode:ses_new"));
    let (plan, input) = &fixture.fake.launches()[0];
    assert_eq!(plan.arguments, ["run"]);
    // A task of its own, in a folder made for it.
    assert_eq!(
        plan.directory.as_deref(),
        Some(&*fixture.root.join("tasks/opencode").join(REQUEST))
    );
    assert_eq!(input, "Look at the failing test");
}

#[test]
fn windows_desktop_executables_and_packages_are_matched_per_provider() {
    let fixture = StartFixture::new();
    let apps_dir = fixture.root.join("win-apps");
    let touch = |rel: &str| {
        let path = apps_dir.join(rel);
        fs::create_dir_all(path.parent().unwrap()).unwrap(); // plain directory
        fs::write(&path, b"MZ").unwrap();
        path
    };
    let antigravity_exe = touch("antigravity/Antigravity.exe");
    let antigravity_ide_exe = touch("Antigravity IDE/Antigravity IDE.exe");
    let deepseek_exe = touch("DeepSeek Harness/DeepSeek Harness.exe");
    let deepseek_next_exe = touch("DSH NEXT/DSH NEXT.exe");
    let codex_exe = touch("Codex/Codex.exe");
    let claude_exe = touch("Claude/Claude.exe");
    let claude_store = apps_dir.join("Packages/Claude_pzs8sxrjxfjjc");
    fs::create_dir_all(&claude_store).unwrap(); // plain directory

    // Each executable matches only its own provider.
    assert!(desktop_in(
        std::slice::from_ref(&antigravity_exe),
        Provider::Antigravity
    ));
    assert!(!desktop_in(
        std::slice::from_ref(&antigravity_exe),
        Provider::Codex
    ));
    assert!(!desktop_in(
        std::slice::from_ref(&antigravity_exe),
        Provider::Claude
    ));
    assert!(antigravity::desktop_installed(std::slice::from_ref(
        &antigravity_exe
    )));
    assert!(antigravity::desktop_installed(std::slice::from_ref(
        &antigravity_ide_exe
    )));
    assert!(!antigravity::desktop_installed(std::slice::from_ref(
        &codex_exe
    )));
    assert!(desktop_in(
        std::slice::from_ref(&deepseek_exe),
        Provider::DeepSeek
    ));
    // Harness's 2.x build, DSH NEXT, as a program or the folder holding it.
    assert!(desktop_in(
        std::slice::from_ref(&deepseek_next_exe),
        Provider::DeepSeek
    ));
    assert!(desktop_in(
        &[deepseek_next_exe.parent().unwrap().to_path_buf()],
        Provider::DeepSeek
    ));
    assert!(!desktop_in(
        std::slice::from_ref(&deepseek_next_exe),
        Provider::Codex
    ));
    assert!(desktop_in(
        std::slice::from_ref(&codex_exe),
        Provider::Codex
    ));
    assert!(desktop_in(
        std::slice::from_ref(&claude_exe),
        Provider::Claude
    ));
    assert!(desktop_in(
        std::slice::from_ref(&claude_store),
        Provider::Claude
    ));
    assert!(!desktop_in(
        std::slice::from_ref(&claude_store),
        Provider::Antigravity
    ));

    // Antigravity without a CLI executable is offered as a desktop app once
    // Antigravity.exe is present. Claude still defaults to the CLI.
    let mut starts = fixture.starts().with_access(Access::OPEN);
    assert!(!starts
        .offers_for(&fixture.sessions())
        .iter()
        .any(|offer| offer.provider == Provider::Antigravity));
    starts.set_application_folders(vec![antigravity_exe, codex_exe, claude_exe, claude_store]);
    mock_empty_codex_projects(&fixture, &mut starts);
    let offers = starts.offers_for(&fixture.sessions());
    let find_app = |provider| {
        offers
            .iter()
            .find(|offer| offer.provider == provider)
            .map(|offer| offer.app.as_str())
    };
    assert_eq!(find_app(Provider::Antigravity), Some("desktop"));
    assert_eq!(find_app(Provider::Codex), Some("cli"));
    assert!(starts.desktop(Provider::Codex));
    assert!(starts.desktop(Provider::Claude));
    assert_eq!(find_app(Provider::Claude), Some("cli"));

    // Closed, it is not offered however it is installed.
    let starts = starts.with_access(Access::BUILT_IN);
    assert!(!starts
        .offers_for(&fixture.sessions())
        .iter()
        .any(|offer| offer.provider == Provider::Antigravity));
}

/// A rule for agents alone: the person is offered the client and starts it,
/// while an agent, and whoever does not say who asks, is neither offered nor
/// started one.
#[test]
fn starts_closed_for_agents_stay_open_to_the_person() {
    static RULES: [Closed; 1] = [Closed {
        agent: "claude",
        uses: &[Use::Starts],
        by: &[By::Agent],
        basis: Basis::Unclear,
        opened_by: &[],
        policy: "",
        about: None,
        checked: "",
    }];
    let fixture = StartFixture::new();
    let starts = fixture.starts().with_access(Access::of(&RULES));
    let sessions = fixture.sessions();
    let claude = |offers: &[StartOffer]| {
        offers
            .iter()
            .any(|offer| offer.provider == Provider::Claude)
    };
    let offers = starts.offers_by(&sessions, By::Here);
    assert!(claude(&offers) && claude(&starts.offers_by(&sessions, By::Remote)));
    assert!(!claude(&starts.offers_by(&sessions, By::Agent)));
    assert!(!claude(&starts.offers_for(&sessions)));

    for refused in [
        starts.start_as(fixture.request(), &offers, By::Agent),
        starts.start_with(fixture.request(), &offers),
        starts.start(fixture.request()),
    ] {
        assert!(matches!(refused, Err(Failure::Unsupported(_))));
    }
    let started = starts
        .start_as(fixture.request(), &offers, By::Here)
        .unwrap();
    assert_eq!(started.state, "started");
    // Once started, asking again gives that receipt, whoever asks.
    let again = starts
        .start_as(fixture.request(), &offers, By::Agent)
        .unwrap();
    assert_eq!(again.session_id, started.session_id);
}

/// Neither the language server nor `agy -p` starts a closed client's
/// session, even in a folder an older list offered.
#[test]
fn a_closed_client_starts_nothing_and_lists_no_models() {
    let fixture = StartFixture::new();
    let mut config = fixture.config();
    config.antigravity_executable = Some(fixture.root.join("bin/agy"));
    let starts =
        SessionStarts::with_runner(config, fixture.receipts(), fixture.fake.clone()).unwrap();
    let request = StartRequest {
        provider: Provider::Antigravity,
        request_id: REQUEST.into(),
        text: "Look at the failing test".into(),
        folder: String::new(),
        title: None,
        model: None,
        reasoning_effort: None,
        app: None,
        permission: None,
    };
    let offer = StartOffer {
        provider: Provider::Antigravity,
        folders: Vec::new(),
        without_folder: true,
        app: "cli".into(),
        apps: Vec::new(),
        permissions: Vec::new(),
    };
    assert!(matches!(
        starts.start_with(request, &[offer]),
        Err(Failure::Unsupported(_))
    ));
    assert!(matches!(
        starts.models(Provider::Antigravity),
        Err(Failure::Unsupported(_))
    ));
    assert!(!fixture.root.join("tasks/antigravity").exists());
}

#[test]
fn desktop_detection_caches_live_probes_until_ttl_expires() {
    let fixture = StartFixture::new();
    let starts = fixture.starts();
    let start = std::time::Instant::now();
    let mut probes = 0usize;

    assert!(starts.desktop_cached(Provider::Antigravity, start, |_| {
        probes += 1;
        true
    }));
    assert!(starts.desktop_cached(
        Provider::Antigravity,
        start + Duration::from_secs(59),
        |_| {
            probes += 1;
            false
        },
    ));
    assert_eq!(
        probes, 1,
        "within TTL returns cached result without re-probing"
    );

    assert!(
        !starts.desktop_cached(Provider::Antigravity, start + DESKTOP_CACHE_TTL, |_| {
            probes += 1;
            false
        },)
    );
    assert_eq!(probes, 2, "once TTL expires, re-probes live desktop state");
}

/// The same folder, as a caller's client may spell it: a trailing
/// separator, or written in full instead of under `~`.
#[test]
fn an_offered_folder_is_matched_by_another_spelling_of_it() {
    let fixture = StartFixture::new();
    let starts = fixture.starts();
    let project = starts.written(&fixture.home().join("project"));
    assert_eq!(project, "~/project");
    for spelling in [
        format!("{project}/"),
        fixture
            .home()
            .join("project")
            .to_string_lossy()
            .into_owned(),
    ] {
        assert_eq!(
            starts
                .offered_named(&spelling, std::slice::from_ref(&project))
                .as_deref(),
            Some(project.as_str()),
            "{spelling} names the offered folder"
        );
    }
    assert_eq!(
        starts.offered_named("", std::slice::from_ref(&project)),
        None
    );
    assert_eq!(
        starts.offered_named(
            &fixture.home().join("elsewhere").to_string_lossy(),
            &[project]
        ),
        None
    );
}

/// A start asked for in another spelling lands in the folder the client was
/// offered, not in a second name for it.
#[test]
fn a_start_takes_an_offered_folder_spelled_another_way() {
    let fixture = StartFixture::new();
    let mut starts = fixture.starts();
    starts.update_offers(&fixture.sessions());
    let mut request = fixture.request();
    request.folder = format!("{}/project/", fixture.home().to_string_lossy());
    let receipt = starts.start(request).unwrap();
    assert_eq!(receipt.state, "started");
    assert_eq!(receipt.session_id.as_deref(), Some(SESSION));
}

/// With both Claude's command line and its desktop app, a start names
/// where it runs: on the command line it keeps a named model and permission
/// level and moves nowhere; in the app it keeps a permission level, which
/// the app keeps when it takes the session in, but no model, and moves.
#[test]
fn a_claude_start_on_the_command_line_keeps_its_model_and_permission_level() {
    let fixture = StartFixture::new();
    fixture.install("Claude.app", false, true);
    let mut starts = fixture.starts();
    starts.update_offers(&fixture.sessions());
    let offer = starts.update_offers_ref()[0].clone();
    assert_eq!(offer.app, "cli");
    assert_eq!(offer.apps, ["cli", "desktop"]);
    let choices = starts
        .choices(Some(&offer), Provider::Claude, false)
        .unwrap();
    assert_eq!(choices.apps[0].app, StartApp::Cli);
    assert!(choices.apps[0].model_at_start);
    let levels: Vec<_> = choices.apps[0]
        .permissions
        .iter()
        .map(|l| l.id.as_str())
        .collect();
    assert_eq!(
        levels,
        [
            "default",
            "acceptEdits",
            "plan",
            "auto",
            "bypassPermissions"
        ]
    );
    let unasked: Vec<_> = choices.apps[0]
        .permissions
        .iter()
        .filter(|l| l.never_asks)
        .map(|l| l.id.as_str())
        .collect();
    assert_eq!(unasked, ["auto", "bypassPermissions"]);
    assert!(!choices.apps[1].model_at_start);
    assert_eq!(choices.apps[1].permissions, choices.apps[0].permissions);

    let receipt = starts
        .start(StartRequest {
            model: Some("opus".into()),
            permission: Some("plan".into()),
            app: Some(StartApp::Cli),
            ..fixture.request()
        })
        .unwrap();
    assert!(!receipt.handoff_pending);
    assert_eq!(
        fixture.fake.calls.lock().unwrap()[0],
        vec![
            "--model",
            "opus",
            "--permission-mode",
            "plan",
            "--bg",
            "--",
            "Look at the failing test"
        ]
    );

    // In the app the job starts in the level: the app keeps the mode the
    // session started in when it takes it in.
    starts
        .start(StartRequest {
            permission: Some("default".into()),
            app: Some(StartApp::Desktop),
            ..without_project("44444444-4444-4444-8444-444444444444")
        })
        .unwrap();
    let calls = fixture.fake.calls.lock().unwrap().clone();
    let call = calls
        .iter()
        .rev()
        .find(|call| call.iter().any(|a| a == "--bg"));
    assert_eq!(call.unwrap()[..3], ["--permission-mode", "default", "--bg"]);

    // A level the client does not offer is refused, on either way.
    for (permission, app) in [
        ("dangerously-everything", StartApp::Cli),
        ("dontAsk", StartApp::Desktop),
    ] {
        let request = StartRequest {
            permission: Some(permission.into()),
            app: Some(app),
            ..without_project("33333333-3333-4333-8333-333333333333")
        };
        assert!(matches!(
            starts.start(request),
            Err(Failure::Unsupported(_))
        ));
    }
}

/// Without the desktop app there is one way only, and naming the app fails.
#[test]
fn a_start_cannot_name_an_app_that_is_not_here() {
    let fixture = StartFixture::new();
    let mut starts = fixture.starts();
    starts.update_offers(&fixture.sessions());
    assert!(starts.update_offers_ref()[0].apps.is_empty());
    let request = StartRequest {
        app: Some(StartApp::Desktop),
        ..fixture.request()
    };
    assert!(matches!(
        starts.start(request),
        Err(Failure::Unsupported(_))
    ));
}

/// Codex's presets go with `thread/start`; its full access is not one.
#[test]
fn codex_permission_levels_are_its_own_presets() {
    let request = |permission: &str| StartRequest {
        provider: Provider::Codex,
        permission: Some(permission.into()),
        ..StartFixture::new().request()
    };
    let params =
        crate::delivery::codex::thread_start(&std::env::temp_dir(), &request("auto"), None);
    assert_eq!(params["approvalPolicy"], "on-request");
    assert_eq!(params["sandbox"], "workspace-write");
    let params =
        crate::delivery::codex::thread_start(&std::env::temp_dir(), &request("read-only"), None);
    assert_eq!(params["sandbox"], "read-only");
    let params =
        crate::delivery::codex::thread_start(&std::env::temp_dir(), &request("danger"), None);
    assert!(params.get("sandbox").is_none());
}

/// A start that names no level runs in the client's own default, one of the
/// levels it offers: Claude Code's `default` (also when the desktop app
/// takes the session in, which keeps the mode), Codex's `auto` (on request,
/// in the workspace), which `thread/start` keeps with the thread, not an
/// agent whose start carries no level. The default is what the person's
/// picker preselects.
#[test]
fn a_start_that_names_no_level_runs_in_the_clients_own_default() {
    let fixture = StartFixture::new();
    let starts = fixture.starts();
    let level = |provider| starts.default_level(provider);
    assert_eq!(level(Provider::Claude).as_deref(), Some("default"));
    assert_eq!(level(Provider::Codex).as_deref(), Some("auto"));
    assert_eq!(level(Provider::DeepSeek), None);
    for provider in [Provider::Claude, Provider::Codex] {
        let levels = starts.permission_levels(provider);
        let preselected = level(provider);
        assert!(levels.iter().any(|l| Some(&l.id) == preselected.as_ref()));
    }
}

/// A started command line gets what the person's shell sets, as in their
/// terminal: a sign-in variable only `.zshrc` names reaches Claude Code, the
/// configured variables still win, and the shell's folders lead its `PATH`.
#[test]
fn started_command_lines_get_the_shell_environment() {
    let fixture = StartFixture::new();
    let mut config = fixture.config();
    config
        .environment
        .insert("CONFIGURED".into(), "configured".into());
    let shell_bin = fixture.home().join("shell-bin");
    let shell = BTreeMap::from([
        ("ANTHROPIC_AUTH_TOKEN".to_owned(), "from-zshrc".to_owned()),
        ("CONFIGURED".to_owned(), "shell".to_owned()),
    ]);
    let env = super::commands::environment_given(&config, Some((vec![shell_bin.clone()], shell)));
    assert_eq!(env["ANTHROPIC_AUTH_TOKEN"], "from-zshrc");
    assert_eq!(env["CONFIGURED"], "configured");
    let path = std::env::split_paths(&env["PATH"]).collect::<Vec<_>>();
    assert_eq!(path.first(), Some(&shell_bin));
    assert!(path.contains(&fixture.home().join(".local/bin")));
    assert_eq!(
        path.iter().filter(|folder| **folder == shell_bin).count(),
        1,
        "each folder once"
    );
    // Before the shell answered, the app's own environment as before.
    let plain = super::commands::environment_given(&config, None);
    assert!(!plain.contains_key("ANTHROPIC_AUTH_TOKEN"));
    assert_eq!(plain["CONFIGURED"], "configured");
}

/// The copy of Claude Code inside the Claude desktop app has no sign-in of
/// its own, so a session is never started with it: the person's own copy
/// is taken, and with none there is no Claude to start.
#[test]
fn claude_starts_never_take_the_desktop_apps_copy() {
    use crate::installs::{Program, Programs, Source};
    let fixture = StartFixture::new();
    let own = fixture.home().join(".local/bin/claude");
    let carried = fixture.home().join("Claude.app/claude");
    let programs = |found: Vec<Program>| Programs {
        found,
        ..Programs::default()
    };
    assert_eq!(
        own_program(programs(vec![
            Program {
                path: carried.clone(),
                source: Source::App
            },
            Program {
                path: own.clone(),
                source: Source::Folder
            },
        ])),
        Some(own)
    );
    assert_eq!(
        own_program(programs(vec![Program {
            path: carried,
            source: Source::App
        }])),
        None
    );
    let manual = fixture.home().join("chosen/claude");
    assert_eq!(
        own_program(programs(vec![Program {
            path: manual.clone(),
            source: Source::Manual
        }])),
        Some(manual)
    );
}

#[test]
fn codex_start_prefers_the_apps_own_copy_over_an_older_cli_on_path() {
    use crate::installs::{Program, Programs, Source};
    let fixture = StartFixture::new();
    let stale_cli = fixture.home().join(".local/bin/codex");
    let app_bundled = fixture
        .home()
        .join("WindowsApps/OpenAI.Codex_26.1218.6710.0/app/resources/codex");
    let programs = |found: Vec<Program>| Programs {
        found,
        ..Programs::default()
    };
    assert_eq!(
        codex_program(programs(vec![
            Program {
                path: stale_cli.clone(),
                source: Source::Path,
            },
            Program {
                path: app_bundled.clone(),
                source: Source::App,
            },
        ])),
        Some(app_bundled)
    );
    assert_eq!(
        codex_program(programs(vec![Program {
            path: stale_cli.clone(),
            source: Source::Path,
        }])),
        Some(stale_cli)
    );
    let manual = fixture.home().join("chosen/codex");
    assert_eq!(
        codex_program(programs(vec![Program {
            path: manual.clone(),
            source: Source::Manual,
        }])),
        Some(manual)
    );
    assert_eq!(codex_program(programs(Vec::new())), None);
}

#[test]
fn start_receipts_keep_the_actual_channel_and_read_older_rows_without_one() {
    use agent_hud_agents::brand::Means;
    let mut receipt = StartReceipt::blank(Provider::Codex, REQUEST.into());
    let old = serde_json::to_value(&receipt).unwrap();
    assert!(old.get("channel").is_none());
    assert_eq!(
        serde_json::from_value::<StartReceipt>(old).unwrap().channel,
        None
    );
    for (handed, expected) in [
        (codex::Handed::Queued(None), Means::Queue),
        (codex::Handed::Running, Means::Run),
    ] {
        receipt.channel = Some(handed.channel());
        let row = serde_json::to_value(&receipt).unwrap();
        assert_eq!(row["channel"], expected.id());
        let saved = serde_json::from_value::<StartReceipt>(row).unwrap();
        assert_eq!(saved.request_id, REQUEST);
        assert_eq!(saved.channel, Some(expected));
    }
}

fn trae_start_fixture() -> (StartFixture, PathBuf) {
    let fixture = StartFixture::new();
    let channel = fixture.root.join("hook-channel");
    crate::os::private_directory(&channel.join("trae-start")).unwrap();
    (fixture, channel)
}

fn write_trae_capability(
    channel: &Path,
    workspace: &Path,
    sessions: &[&str],
    at: i64,
    allow: bool,
) {
    std::fs::write(
        channel.join("trae-start/capability.json"),
        serde_json::to_vec(&json!({
            "version": 1,
            "client": "trae-cn",
            "allowStart": allow,
            "workspace": workspace.to_string_lossy(),
            "sessions": sessions,
            "at": at
        }))
        .unwrap(),
    )
    .unwrap();
}

fn trae_request(_fixture: &StartFixture, folder: String, request_id: String) -> StartRequest {
    StartRequest {
        provider: Provider::Trae,
        request_id,
        text: "the first ordinary HUD message".into(),
        folder,
        title: Some("first".into()),
        model: None,
        reasoning_effort: None,
        app: None,
        permission: None,
    }
}

#[test]
fn trae_start_offers_only_a_fresh_explicit_local_capability_for_its_bound_project() {
    let (fixture, channel) = trae_start_fixture();
    let workspace = fixture.home().join("project");
    let mut starts = fixture.starts().with_trae_channel(Some(channel.clone()));
    let has = |starts: &SessionStarts| {
        starts
            .offers_kept(&fixture.sessions(), By::Agent, &[])
            .into_iter()
            .find(|offer| offer.provider == Provider::Trae)
    };
    assert!(has(&starts).is_none(), "no channel capability, no offer");
    let at = crate::hooks::now_ms();
    let _ = starts.update_offers(&fixture.sessions());
    write_trae_capability(&channel, &workspace, &["trae-cn:one"], at, false);
    let _ = starts.update_offers(&fixture.sessions());
    assert!(has(&starts).is_none(), "not explicitly enabled");
    write_trae_capability(&channel, &workspace, &["trae-cn:one"], at - 60_000, true);
    let _ = starts.update_offers(&fixture.sessions());
    assert!(has(&starts).is_none(), "stale capability is not authority");
    assert!(starts.launch_way(Provider::Trae, true, By::Agent).is_none());
    write_trae_capability(&channel, &workspace, &["bad"], at, true);
    let _ = starts.update_offers(&fixture.sessions());
    assert!(has(&starts).is_none(), "malformed bound ids are refused");
    write_trae_capability(&channel, &workspace, &["trae-cn:one"], at, true);
    let _ = starts.update_offers(&fixture.sessions());
    let offer = has(&starts).expect("explicit same-project capability offers start");
    assert!(!offer.without_folder);
    assert_eq!(offer.folders, ["~/project"]);
    assert!(starts
        .launch_way(Provider::Trae, false, By::Agent)
        .is_none());
    assert!(starts
        .launch_way(Provider::Trae, true, By::Remote)
        .is_none());
    assert_eq!(offer.app, "desktop");
    assert!(offer.permissions.is_empty());
    let recent = [json!({"source": Provider::Trae.as_str(), "cwd": fixture.home()})];
    let kept = [fixture.root.to_string_lossy().into_owned()];
    let here = starts.offers_kept(&recent, By::Here, &kept);
    assert_eq!(kept::folders(&here, Provider::Trae), ["~/project"]);
    assert!(!starts
        .remote_offers(&recent, Some(&here))
        .iter()
        .any(|offer| offer.provider == Provider::Trae));
    assert!(
        !starts
            .offers_kept(&fixture.sessions(), By::Remote, &[])
            .iter()
            .any(|offer| offer.provider == Provider::Trae),
        "a remote picker never gets the local capability"
    );
    write_trae_capability(
        &channel,
        &fixture.home().join("elsewhere"),
        &["trae-cn:one"],
        at,
        true,
    );
    let _ = starts.update_offers(&fixture.sessions());
    // The workspace must exist and be the offered project.
    assert!(has(&starts).is_none());
}

#[test]
fn trae_start_reuses_its_request_identity_and_accepts_only_a_new_registered_id() {
    let (fixture, channel) = trae_start_fixture();
    let workspace = fixture.home().join("project");
    write_trae_capability(
        &channel,
        &workspace,
        &["trae-cn:one"],
        crate::hooks::now_ms(),
        true,
    );
    let mut starts = fixture.starts().with_trae_channel(Some(channel.clone()));
    let _ = starts.update_offers(&fixture.sessions());
    let offers = starts.offers_kept(&fixture.sessions(), By::Agent, &[]);
    let folder = offers
        .iter()
        .find(|offer| offer.provider == Provider::Trae)
        .unwrap()
        .folders[0]
        .clone();
    let request_id = uuid::Uuid::new_v4().to_string();
    let result = channel
        .join("trae-start/results")
        .join(format!("{request_id}.json"));
    crate::os::private_directory(result.parent().unwrap()).unwrap();
    std::fs::write(
        &result,
        serde_json::to_vec(&json!({
            "version": 1, "requestId": request_id, "ok": true,
            "workspace": workspace.to_string_lossy(), "sessionId": "trae-cn:newtask",
            "auto": true, "at": crate::hooks::now_ms()
        }))
        .unwrap(),
    )
    .unwrap();
    let request = trae_request(&fixture, folder, request_id.clone());
    let started = starts
        .start_as(request.clone(), &offers, By::Agent)
        .unwrap();
    assert_eq!(started.state, "started");
    assert_eq!(started.session_id.as_deref(), Some("trae-cn:newtask"));
    assert_eq!(started.channel, Some(agent_hud_agents::brand::Means::Hooks));
    let asked: Value = serde_json::from_slice(
        &std::fs::read(
            channel
                .join("trae-start/requests")
                .join(format!("{request_id}.json")),
        )
        .unwrap(),
    )
    .unwrap();
    assert_eq!(asked["workspace"], workspace.to_string_lossy().as_ref());
    assert!(
        asked.get("text").is_none(),
        "the body never enters start control files"
    );
    // Same request identity returns the saved receipt, without another start.
    let again = starts.start_as(request, &offers, By::Agent).unwrap();
    assert_eq!(again.session_id, started.session_id);
    assert_eq!(again.request_id, request_id);

    // A result naming an already bound task is reuse, never a new start.
    let reuse_id = uuid::Uuid::new_v4().to_string();
    let reuse_result = channel
        .join("trae-start/results")
        .join(format!("{reuse_id}.json"));
    std::fs::write(
        &reuse_result,
        serde_json::to_vec(&json!({
            "version": 1, "requestId": reuse_id, "ok": true,
            "workspace": workspace.to_string_lossy(), "sessionId": "trae-cn:one",
            "auto": true
        }))
        .unwrap(),
    )
    .unwrap();
    let reuse = trae_request(&fixture, "~/project".into(), reuse_id);
    let reused = starts.start_as(reuse, &offers, By::Agent).unwrap();
    assert_eq!(reused.state, "rejected");
    assert_eq!(reused.session_id, None);
    assert!(reused
        .reason
        .unwrap_or_default()
        .contains("IdentityConflict"));

    // A reported create/register failure is final and carries no guessed id.
    let failed_id = uuid::Uuid::new_v4().to_string();
    std::fs::write(
        channel
            .join("trae-start/results")
            .join(format!("{failed_id}.json")),
        serde_json::to_vec(&json!({
            "version": 1, "requestId": failed_id, "ok": false,
            "workspace": workspace.to_string_lossy(), "reason": "hook probe timed out"
        }))
        .unwrap(),
    )
    .unwrap();
    let failed = trae_request(&fixture, "~/project".into(), failed_id);
    let refused = starts.start_as(failed, &offers, By::Agent).unwrap();
    assert_eq!(refused.state, "rejected");
    assert_eq!(refused.session_id, None);
    assert!(
        refused
            .reason
            .as_deref()
            .is_some_and(|reason| reason.contains("hook probe timed out")),
        "{:?}",
        refused.reason
    );

    // The same new id without the Auto confirmation is not accepted as a
    // successful start: it is uncertain and names no task to receive a body.
    let no_auto_id = uuid::Uuid::new_v4().to_string();
    std::fs::write(
        channel
            .join("trae-start/results")
            .join(format!("{no_auto_id}.json")),
        serde_json::to_vec(&json!({
            "version": 1, "requestId": no_auto_id, "ok": true,
            "workspace": workspace.to_string_lossy(), "sessionId": "trae-cn:notauto"
        }))
        .unwrap(),
    )
    .unwrap();
    let no_auto = trae_request(&fixture, "~/project".into(), no_auto_id);
    let uncertain = starts.start_as(no_auto, &offers, By::Agent).unwrap();
    assert_eq!(uncertain.state, "uncertain");
    assert_eq!(uncertain.session_id, None);
}
