use super::*;

pub(super) const CODEX_WITHOUT_DESKTOP: Option<&str> = None;

fn mock_codex_projects(
    fixture: &StartFixture,
    starts: &mut SessionStarts,
    catalog: Result<Vec<codex::Project>>,
) {
    let executable = fixture.config().codex_executable.unwrap();
    crate::os::private_directory(executable.parent().unwrap()).unwrap();
    fs::write(executable, b"Codex fixture, never run").unwrap();
    starts.codex_projects.set_fixture(catalog);
}

pub(super) fn mock_empty_codex_projects(fixture: &StartFixture, starts: &mut SessionStarts) {
    mock_codex_projects(fixture, starts, Ok(Vec::new()));
}

#[test]
fn desktop_project_offers_and_lookup_choose_a_unique_deepest_root() {
    let fixture = StartFixture::new();
    let mut starts = fixture.starts();
    fixture.install("ChatGPT.app", false, true);
    let parent = fixture.home().join("project");
    let child = parent.join("child");
    let nested = child.join("nested");
    crate::os::private_directory(&nested).unwrap();
    let shallow_a = codex::Project::new("parent-a".into(), vec![parent.clone()]);
    let shallow_b = codex::Project::new("parent-b".into(), vec![parent.clone()]);
    let deep = codex::Project::new("child".into(), vec![child.clone()]);
    for projects in [
        vec![shallow_a.clone(), shallow_b.clone(), deep.clone()],
        vec![deep.clone(), shallow_a, shallow_b],
    ] {
        mock_codex_projects(&fixture, &mut starts, Ok(projects));
        let offers = starts.offers_for(&[json!({
            "source": "codex",
            "cwd": nested,
            "parentId": null
        })]);
        let offer = offers
            .iter()
            .find(|offer| offer.provider == Provider::Codex)
            .unwrap();
        assert_eq!(offer.folders, ["~/project/child/nested", "~/project/child"]);
        assert!(offer.without_folder);
        let request = StartRequest {
            provider: Provider::Codex,
            folder: starts.written(&nested),
            ..fixture.request()
        };
        assert_eq!(
            starts
                .codex_start_project(&nested, &request)
                .unwrap()
                .as_deref(),
            Some("child")
        );
        let parent_request = StartRequest {
            folder: starts.written(&parent),
            ..request
        };
        assert!(matches!(
            starts.codex_start_project(&parent, &parent_request),
            Err(Failure::Unavailable(reason)) if reason.contains("More than one Codex Desktop project")
        ));
    }
}

#[test]
fn stale_project_offers_and_explicit_models_are_refused_before_recording_a_start() {
    let fixture = StartFixture::new();
    let mut starts = fixture.starts();
    fixture.install("ChatGPT.app", false, true);
    let folder = fixture.home().join("project");
    let known = codex::Project::new("project".into(), vec![folder.clone()]);
    mock_codex_projects(&fixture, &mut starts, Ok(vec![known]));
    let offers = starts.offers_for(&[]);
    let request = StartRequest {
        provider: Provider::Codex,
        model: Some("gpt-6".into()),
        ..fixture.request()
    };
    assert!(matches!(
        starts.start_with(request.clone(), &offers),
        Err(Failure::Unsupported(_))
    ));
    // The project is gone since the offer: the start reads the catalog again
    // and goes ahead with no project rather than the old one.
    starts.codex_projects.set_fixture(Ok(Vec::new()));
    let unprojected = StartRequest {
        model: None,
        folder: starts.written(&folder),
        ..request.clone()
    };
    assert_eq!(starts.codex_start_project(&folder, &unprojected), Ok(None));
    starts
        .codex_projects
        .set_fixture(Err(Failure::Unavailable("catalog unavailable".into())));
    assert!(matches!(
        starts.start_with(
            StartRequest { model: None, ..request.clone() },
            &offers
        ),
        Err(Failure::Unavailable(reason)) if reason.contains("catalog unavailable")
    ));
    let independent = StartRequest {
        model: None,
        folder: String::new(),
        ..request
    };
    assert_eq!(starts.codex_start_project(&folder, &independent), Ok(None));
    let offers = starts.offers_for(&[]);
    let codex = offers
        .iter()
        .find(|offer| offer.provider == Provider::Codex)
        .unwrap();
    assert!(codex.folders.is_empty());
    assert!(codex.without_folder);
    assert_eq!(fs::read_dir(fixture.receipts()).unwrap().count(), 0);
}

#[test]
fn a_kept_folder_is_offered_to_codex_with_or_without_a_desktop_project() {
    let fixture = StartFixture::new();
    let mut starts = fixture.starts();
    fixture.install("ChatGPT.app", false, true);
    let home = fixture.home();
    let covered = home.join("project/inner");
    let loose = home.join("loose");
    crate::os::private_directory(&covered).unwrap();
    crate::os::private_directory(&loose).unwrap();
    let project = codex::Project::new("project".into(), vec![home.join("project")]);
    mock_codex_projects(&fixture, &mut starts, Ok(vec![project]));
    let kept = ["~/project/inner".to_owned(), "~/loose".to_owned()];
    let offers = starts.offers_kept(&[], By::Agent, &kept);
    let offer = offers
        .iter()
        .find(|offer| offer.provider == Provider::Codex)
        .unwrap();
    // The project's own root, then the kept folders: the one inside it and
    // the one no project covers, where Codex starts with no project (#237).
    assert_eq!(offer.folders, ["~/project", "~/project/inner", "~/loose"]);
    assert_eq!(starts.kept_refusal(Provider::Codex, &kept, "~/loose"), None);
}

#[test]
fn a_folder_codex_ran_in_starts_with_no_project_where_none_covers_it() {
    // #237: Codex Desktop lists only ChatGPT project mirrors, none of which
    // covers the checkout its sessions ran in.
    let fixture = StartFixture::new();
    let mut starts = fixture.starts();
    fixture.install("ChatGPT.app", false, true);
    let home = fixture.home();
    let checkout = fixture.root.join("repo");
    let mirror = home.join(".codex/.chatgpt-projects/g-p-1");
    crate::os::private_directory(&checkout).unwrap();
    crate::os::private_directory(&mirror).unwrap();
    let chatgpt = codex::Project::new("g-p-1".into(), vec![mirror.clone()]);
    mock_codex_projects(&fixture, &mut starts, Ok(vec![chatgpt]));
    let offers = starts.offers_for(&[json!({
        "source": "codex",
        "cwd": checkout,
        "parentId": null
    })]);
    let offer = offers
        .iter()
        .find(|offer| offer.provider == Provider::Codex)
        .unwrap();
    let written = starts.written(&checkout);
    assert_eq!(
        offer.folders,
        [
            written.clone(),
            "~/.codex/.chatgpt-projects/g-p-1".to_owned()
        ]
    );
    let request = StartRequest {
        provider: Provider::Codex,
        folder: written,
        ..fixture.request()
    };
    // No project: `thread/start` gets only the folder as `cwd`.
    assert_eq!(starts.codex_start_project(&checkout, &request), Ok(None));
    // The mirror itself still starts in its project.
    let in_mirror = StartRequest {
        folder: starts.written(&mirror),
        ..request
    };
    assert_eq!(
        starts
            .codex_start_project(&mirror, &in_mirror)
            .unwrap()
            .as_deref(),
        Some("g-p-1")
    );
}

#[test]
fn a_folder_two_projects_cover_alike_is_not_offered_to_codex() {
    let fixture = StartFixture::new();
    let mut starts = fixture.starts();
    fixture.install("ChatGPT.app", false, true);
    let shared = fixture.home().join("shared");
    crate::os::private_directory(&shared).unwrap();
    let a = codex::Project::new("a".into(), vec![shared.clone()]);
    let b = codex::Project::new("b".into(), vec![shared.clone()]);
    mock_codex_projects(&fixture, &mut starts, Ok(vec![a, b]));
    let offers = starts.offers_for(&[json!({
        "source": "codex",
        "cwd": shared,
        "parentId": null
    })]);
    let offer = offers
        .iter()
        .find(|offer| offer.provider == Provider::Codex)
        .unwrap();
    assert!(offer.folders.is_empty());
}

fn write_mock_codex_launcher(fixture: &StartFixture, delay_ms: u64, thread_id: &str) -> PathBuf {
    let bin = fixture.root.join("bin");
    crate::os::private_directory(&bin).unwrap();
    let script = bin.join("mock_codex.mjs");
    fs::write(
        &script,
        format!(
            r#"import {{ appendFileSync }} from "node:fs";
import {{ createInterface }} from "node:readline";
const delayMs = {delay_ms};
const threadId = {thread_id:?};
const logPath = process.env.AGENT_HUD_TEST_CODEX_LOG;
const rootPath = process.env.AGENT_HUD_TEST_CODEX_ROOT;
const rl = createInterface({{ input: process.stdin, crlfDelay: Infinity }});
for await (const line of rl) {{
  if (!line.trim()) continue;
  const msg = JSON.parse(line);
  appendFileSync(logPath, JSON.stringify(msg) + "\n");
  if (!("id" in msg)) continue;
  if (delayMs > 0 && msg.method === "initialize") {{
    await new Promise((r) => setTimeout(r, delayMs));
  }}
  let reply;
  if (msg.method === "initialize") reply = {{ id: msg.id, result: {{}} }};
  else if (msg.method === "project/list")
    reply = {{ id: msg.id, result: {{ data: [{{ id: "proj-codex-1", roots: [{{ path: rootPath }}] }}], nextCursor: null }} }};
  else if (msg.method === "thread/start")
    reply = {{ id: msg.id, result: {{ thread: {{ id: threadId }} }} }};
  else if (msg.method === "thread/name/set" || msg.method === "thread/settings/update")
    reply = {{ id: msg.id, result: {{}} }};
  else if (msg.method === "thread/queue/add")
    reply = {{ id: msg.id, result: {{ queuedSubmission: {{ id: "sub-1" }} }} }};
  else reply = {{ id: msg.id, error: {{ message: "unexpected: " + msg.method }} }};
  process.stdout.write(JSON.stringify(reply) + "\n");
}}
"#
        ),
    )
    .unwrap();
    let launcher = bin.join("codex.cmd");
    fs::write(
        &launcher,
        "@echo off\r\nnode \"%~dp0mock_codex.mjs\" %*\r\n",
    )
    .unwrap();
    launcher
}

#[test]
fn a_codex_start_reuses_one_app_server_for_projects_start_and_queue() {
    const THREAD_ID: &str = "11111111-2222-4333-8444-555555555555";
    let fixture = StartFixture::new();
    fixture.install("ChatGPT.app", false, true);
    let log = fixture.root.join("codex-calls.jsonl");
    let project = fixture.home().join("project");
    let launcher = write_mock_codex_launcher(&fixture, 0, THREAD_ID);
    let mut config = fixture.config();
    config.codex_executable = Some(launcher);
    config.environment.insert(
        "AGENT_HUD_TEST_CODEX_LOG".into(),
        log.to_string_lossy().into_owned(),
    );
    config.environment.insert(
        "AGENT_HUD_TEST_CODEX_ROOT".into(),
        project.to_string_lossy().into_owned(),
    );
    let mut starts =
        SessionStarts::with_runner(config, fixture.receipts(), fixture.fake.clone()).unwrap();
    starts.set_application_folders(vec![
        fixture.root.join("Applications"),
        fixture.home().join("Applications"),
    ]);
    let offers = vec![StartOffer {
        provider: Provider::Codex,
        app: "desktop".into(),
        folders: vec!["~/project".into()],
        without_folder: true,
        apps: vec!["desktop".into()],
    }];
    let request = StartRequest {
        provider: Provider::Codex,
        folder: "~/project".into(),
        title: Some("Reuse check".into()),
        ..fixture.request()
    };
    let receipt = starts.start_with(request, &offers).unwrap();
    assert_eq!(receipt.state, "started", "{receipt:?}");
    assert_eq!(receipt.thread_id.as_deref(), Some(THREAD_ID));
    assert_eq!(
        fixture.fake.opened(),
        vec![format!("codex://threads/wake/{THREAD_ID}")]
    );

    let recorded: Vec<Value> = fs::read_to_string(&log)
        .unwrap()
        .lines()
        .map(|line| serde_json::from_str::<Value>(line).unwrap())
        .collect();
    let methods: Vec<&str> = recorded
        .iter()
        .filter_map(|item| item["method"].as_str())
        .collect();
    assert_eq!(
        methods,
        [
            "initialize",
            "initialized",
            "project/list",
            "thread/start",
            "thread/name/set",
            // Queuing must happen on a fresh app-server after the thread/start
            // process has exited; otherwise the creating server still holds the
            // new thread, pops the queued turn itself, and aborts it on exit.
            "initialize",
            "initialized",
            "thread/queue/add",
        ]
    );
    let started = recorded
        .iter()
        .find(|item| item["method"] == "thread/start")
        .unwrap();
    assert_eq!(started["params"]["projectId"], "proj-codex-1");
}

#[test]
fn offer_folders_refreshes_codex_projects_without_blocking() {
    let fixture = StartFixture::new();
    fixture.install("ChatGPT.app", false, true);
    let log = fixture.root.join("async-projects.jsonl");
    let extra = fixture.home().join("fresh-project");
    crate::os::private_directory(&extra).unwrap();
    let launcher =
        write_mock_codex_launcher(&fixture, 3000, "22222222-3333-4444-8555-666666666666");
    let mut config = fixture.config();
    config.codex_executable = Some(launcher);
    config.environment.insert(
        "AGENT_HUD_TEST_CODEX_LOG".into(),
        log.to_string_lossy().into_owned(),
    );
    config.environment.insert(
        "AGENT_HUD_TEST_CODEX_ROOT".into(),
        extra.to_string_lossy().into_owned(),
    );
    let mut starts =
        SessionStarts::with_runner(config, fixture.receipts(), fixture.fake.clone()).unwrap();
    starts.set_application_folders(vec![
        fixture.root.join("Applications"),
        fixture.home().join("Applications"),
    ]);

    let began = std::time::Instant::now();
    let initial = starts.offers_for(&[]);
    assert!(
        began.elapsed() < Duration::from_millis(2500),
        "offer_folders must return before 3s mock app-server: {:?}",
        began.elapsed()
    );
    let initial_codex = initial
        .iter()
        .find(|offer| offer.provider == Provider::Codex)
        .unwrap();
    assert!(initial_codex.folders.is_empty());

    let deadline = std::time::Instant::now() + Duration::from_secs(10);
    let mut populated = false;
    while std::time::Instant::now() < deadline {
        let offers = starts.offers_for(&[]);
        if offers
            .iter()
            .find(|offer| offer.provider == Provider::Codex)
            .is_some_and(|offer| {
                offer
                    .folders
                    .iter()
                    .any(|folder| folder == "~/fresh-project")
            })
        {
            populated = true;
            break;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    assert!(
        populated,
        "background refresh should populate ~/fresh-project within 10s; log={:?}",
        fs::read_to_string(&log)
    );
}
