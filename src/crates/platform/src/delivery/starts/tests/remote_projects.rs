use super::kept::{folders, kept};
use super::*;

fn project_starts(fixture: &StartFixture) -> SessionStarts {
    let mut starts = fixture.starts();
    fixture.install("ChatGPT.app", false, true);
    mock_empty_codex_projects(fixture, &mut starts);
    starts
}

#[test]
fn remote_shares_all_tracked_folders_without_expanding_agent_or_local_offers() {
    let fixture = StartFixture::new();
    let starts = project_starts(&fixture);
    let home = fixture.home();
    let mut rows = (1..=14).map(|n| {
        let path = home.join(format!("p{n:02}"));
        crate::os::private_directory(&path).unwrap();
        json!({"source":"claude","cwd":path,"updatedAt":format!("2026-12-{n:02}"),"agentProject":n==1})
    }).collect::<Vec<_>>();
    for name in ["listed", "cwd", "kept", "授权 项目", "only-folder"] {
        crate::os::private_directory(&home.join(name)).unwrap();
    }
    rows.push(json!({"source":"copilot","folder":"~/listed","cwd":"~/cwd","agentProject":true,"updatedAt":"2026-12-15"}));
    rows.push(json!({"source":"cursor","folder":"~/only-folder"}));
    rows.push(json!({"source":"claude","cwd":"~/p14/","updatedAt":"2025-12-15"}));
    let here = starts.offers_kept(&rows, By::Here, &kept(&["~/kept"]));
    let agent = starts.offers_by(&rows, By::Agent);
    assert_eq!(folders(&agent, Provider::Claude).len(), 10);
    assert!(folders(&agent, Provider::Codex).is_empty());
    assert_eq!(folders(&here, Provider::Claude).len(), 11);
    let projects = vec![
        "~/授权 项目/".to_owned(),
        home.join("授权 项目").to_string_lossy().into_owned(),
        "~/gone".into(),
        "relative".into(),
        "~/.claude.json".into(),
        "~/p14".into(),
    ];
    let offers = starts.remote_offers_with_projects(&rows, Some(&here), &projects);
    let all = folders(&offers, Provider::Codex);
    assert_eq!(all, folders(&offers, Provider::Claude));
    assert_eq!(&all[..4], ["~/listed", "~/p01", "~/cwd", "~/p14"]);
    assert_eq!(all.len(), 19, "{all:?}");
    for name in ["~/p02", "~/kept", "~/授权 项目", "~/only-folder"] {
        assert!(all.iter().any(|f| f == name));
    }
    assert_eq!(
        folders(&starts.remote_offers(&rows, None), Provider::Codex).len(),
        17
    );
    let request = StartRequest {
        folder: "~/授权 项目".into(),
        ..fixture.request()
    };
    assert!(starts.start_as(request.clone(), &agent, By::Agent).is_err());
    assert_eq!(
        starts.start_as(request, &offers, By::Remote).unwrap().state,
        "started"
    );
}

#[test]
fn remote_matches_exact_worktrees_never_the_repository_or_a_missing_child() {
    let fixture = StartFixture::new();
    let starts = project_starts(&fixture);
    let worktree = "project/.claude/worktrees/feature";
    let path = fixture.home().join(worktree);
    crate::os::private_directory(&path).unwrap();
    let expected = format!("~/{worktree}");
    let written = starts.offered_folder(path.to_str().unwrap()).unwrap();
    assert_eq!(written, expected);
    let rows = [json!({"source":"claude","cwd":path})];
    let local = starts.offers_by(&rows, By::Here);
    for offers in [
        starts.remote_offers(&rows, Some(&local)),
        starts.remote_offers_with_projects(&[], None, std::slice::from_ref(&written)),
        starts.remote_offers(&rows, None),
    ] {
        assert_eq!(
            folders(&offers, Provider::Claude),
            std::slice::from_ref(&expected)
        );
    }
    let parent = starts.remote_offers(&fixture.sessions(), None);
    let request = StartRequest {
        folder: expected.clone(),
        ..fixture.request()
    };
    assert!(starts
        .start_as(request.clone(), &parent, By::Remote)
        .is_err());
    assert!(starts
        .offered_named(&expected, &["~/project".into()])
        .is_none());
    let offers = starts.remote_offers(&rows, None);
    fs::remove_dir(&path).unwrap();
    assert_eq!(starts.offered_folder(&expected), None);
    assert!(starts.start_as(request, &offers, By::Remote).is_err());
    assert!(folders(&starts.remote_offers(&rows, Some(&local)), Provider::Claude).is_empty());
    assert!(fixture.fake.calls.lock().unwrap().is_empty());
}

#[test]
fn projects_respect_trust_at_listing_and_launch_and_gemini_has_no_folder() {
    let fixture = StartFixture::new();
    let starts = project_starts(&fixture);
    let outside = fixture.root.join("outside");
    crate::os::private_directory(&outside).unwrap();
    let mut local = starts.offers_by(&[], By::Here);
    local.push(StartOffer {
        provider: Provider::Gemini,
        ..local[0].clone()
    });
    let projects = vec!["~/project".into(), outside.to_string_lossy().into_owned()];
    let offers = starts.remote_offers_with_projects(&[], Some(&local), &projects);
    assert_eq!(folders(&offers, Provider::Claude), ["~/project"]);
    assert_eq!(folders(&offers, Provider::Codex).len(), 2);
    assert!(offers
        .iter()
        .any(|o| o.provider == Provider::Gemini && o.without_folder && o.folders.is_empty()));
    fs::write(fixture.home().join(".claude.json"), "{}").unwrap();
    assert!(starts
        .start_as(fixture.request(), &offers, By::Remote)
        .is_err());
    assert!(fixture.fake.calls.lock().unwrap().is_empty());
}

#[test]
fn harness_only_registers_a_remote_project_start() {
    let fixture = StartFixture::new();
    let channel = fixture.root.join("deepseek-channel");
    let host = harness_host(
        &channel,
        None,
        json!({"takenAt":1,"sessionId":HARNESS_SESSION,"startedAt":2}),
    );
    let starts =
        project_starts(&fixture).with_deepseek_channel(Some(DeepSeekChannel::new(channel)));
    let offers = starts.remote_offers_with_projects(&[], None, &kept(&["~/project"]));
    let receipt = starts
        .start_as(harness_request(&fixture), &offers, By::Remote)
        .unwrap();
    assert_eq!(receipt.state, "started");
    let asked = host.join().unwrap();
    assert_eq!(asked["registerWorkspace"], true);
    assert_eq!(asked["cwd"], json!(fixture.home().join("project")));
}

#[test]
fn native_roots_without_sessions_are_shared_and_inactive_entries_are_skipped() {
    let fixture = StartFixture::new();
    let mut starts = project_starts(&fixture);
    let home = fixture.home();
    let data = home.join("data");
    let kimi = home.join(".kimi-code");
    let agy = home.join(".gemini/config/projects");
    let dsh = home.join(".dsh/storages");
    for dir in [&kimi, &agy, &dsh, &data.join("opencode")] {
        crate::os::private_directory(dir).unwrap();
    }
    for (key, path) in [
        ("KIMI_CODE_HOME", &kimi),
        ("DSH_HOME", &home.join(".dsh")),
        ("GEMINI_CLI_HOME", &home.join(".gemini")),
        ("XDG_DATA_HOME", &data),
    ] {
        starts
            .config
            .environment
            .insert(key.into(), path.to_str().unwrap().into());
    }
    for dir in ["old", "kimi", "active", "archived", "harness", "open"] {
        crate::os::private_directory(&home.join(dir)).unwrap();
    }
    fs::write(
        kimi.join("workspaces.json"),
        json!({"workspaces":{"wd":{"root":home.join("old")}}}).to_string(),
    )
    .unwrap();
    fs::write(
        kimi.join("projects.json"),
        json!({"projects":{"id":{"root":home.join("kimi")}}}).to_string(),
    )
    .unwrap();
    fs::write(
        dsh.join("workspace.json"),
        json!({"global":{"workspaceIds":["w"]},
      "tables":{"workspaces":{"w":{"path":home.join("harness")}}}})
        .to_string(),
    )
    .unwrap();
    for name in ["active", "archived"] {
        let uri = reqwest::Url::from_file_path(home.join(name)).unwrap();
        fs::write(
            agy.join(format!("{name}.json")),
            json!({"id":name,"archived":name=="archived",
           "projectResources":{"resources":[{"folderUri":uri.as_str()}]}})
            .to_string(),
        )
        .unwrap();
    }
    let db = rusqlite::Connection::open(data.join("opencode/opencode.db")).unwrap();
    db.execute("CREATE TABLE project(id TEXT, worktree TEXT)", [])
        .unwrap();
    db.execute(
        "INSERT INTO project VALUES ('global',?1),('repo',?2)",
        [home.to_str().unwrap(), home.join("open").to_str().unwrap()],
    )
    .unwrap();
    let offers = starts.remote_offers(&[], None);
    assert_eq!(
        folders(&offers, Provider::Claude),
        ["~/active", "~/harness", "~/kimi", "~/open"]
    );
    assert!(folders(&starts.offers_for(&[]), Provider::Claude).is_empty());
}

#[test]
fn hidden_sources_cannot_seed_other_clients_even_when_local_offers_are_reused() {
    let fixture = StartFixture::new();
    let mut starts = project_starts(&fixture);
    let home = fixture.home();
    let dsh = home.join(".dsh");
    starts
        .config
        .environment
        .insert("DSH_HOME".into(), dsh.to_str().unwrap().into());
    crate::os::private_directory(&dsh.join("storages")).unwrap();
    for name in [
        "hidden-root",
        "hidden-listed",
        "hidden-cwd",
        "kept",
        "visible",
    ] {
        crate::os::private_directory(&home.join(name)).unwrap();
    }
    fs::write(
        dsh.join("storages/workspace.json"),
        json!({"global":{"workspaceIds":["x"]},
        "tables":{"workspaces":{"x":{"path":home.join("hidden-root")}}}})
        .to_string(),
    )
    .unwrap();
    let sessions = [
        json!({"source":"copilot","folder":"~/visible"}),
        json!({"source":"codex","cwd":"~/hidden-cwd","folder":"~/hidden-listed","agentProject":true}),
    ];
    let mut here = starts.offers_by(&sessions, By::Here);
    here.iter_mut()
        .find(|o| o.provider == Provider::Codex)
        .unwrap()
        .folders
        .push("~/kept".into());
    let visible = |source: &str| matches!(source, "claude" | "copilot");
    for cached in [Some(here.as_slice()), None] {
        let offers =
            starts.remote_offers_for_sources(&sessions, cached, &kept(&["~/project"]), visible);
        assert_eq!(offers.len(), 1);
        assert_eq!(
            folders(&offers, Provider::Claude),
            ["~/project", "~/visible"]
        );
    }
    let all = starts.remote_offers(&sessions, Some(&here));
    let all = folders(&all, Provider::Claude);
    for name in ["~/hidden-root", "~/hidden-cwd", "~/hidden-listed", "~/kept"] {
        assert!(all.iter().any(|folder| folder == name), "{all:?}");
    }
}
