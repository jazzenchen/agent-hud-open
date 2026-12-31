//! A Harness workspace is offered as its sidebar has it, and a start lands
//! in that folder: a worktree stays the worktree, Codex's own included.
use super::*;

#[test]
fn harness_offers_only_the_main_directory_of_each_default_environment() {
    let fixture = StartFixture::new();
    let channel = fixture.root.join("deepseek-channel");
    crate::os::private_directory(&channel.join("hosts")).unwrap();
    fixture.install("DeepSeek Harness.app", false, true);
    let home = fixture.home();
    for folder in ["project", "主目录", "secondary", "other", ".dsh/storages"] {
        fs::create_dir_all(home.join(folder)).unwrap(); // plain directory
    }
    let dir = |name: &str| json!({"kind": "dir", "path": home.join(name)});
    fs::write(
        home.join(".dsh/storages/workspace.json"),
        json!({
            "unit": {"name": "workspace", "version": 3},
            "global": {"workspaceIds": ["missing", "a", "b", "empty", "file", "c", "d"]},
            "tables": {
                "workspaces": {
                    "missing": {"defaultEnvironmentId": "gone"},
                    "a": {"defaultEnvironmentId": "main"},
                    "b": {"defaultEnvironmentId": "recent"},
                    "empty": {"defaultEnvironmentId": "empty"},
                    "file": {"defaultEnvironmentId": "invalid"},
                    "c": {"defaultEnvironmentId": "third"},
                    "d": {"defaultEnvironmentId": "same"}
                },
                "environments": {
                    "main": {"resources": [dir("主目录"), dir("secondary")]},
                    "recent": {"resources": [dir("project")]},
                    "empty": {"resources": []},
                    "invalid": {"resources": [{"kind": "file", "path": home.join("secondary")}]},
                    "third": {"resources": [dir("other")]},
                    "same": {"resources": [dir("主目录")]}
                }
            }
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
    assert_eq!(offer.folders, ["~/project", "~/主目录", "~/other"]);
}

/// A Harness host with `workspace` (under home) in its sidebar, the offers
/// it leads to, and what the host was asked when a start named `folder`.
fn started_in(workspace: &str, folder: impl Fn(&StartFixture, &[String]) -> String) -> Value {
    let fixture = StartFixture::new();
    let channel = fixture.root.join("deepseek-channel");
    crate::os::private_directory(&channel.join("hosts")).unwrap();
    fixture.install("DeepSeek Harness.app", false, true);
    let home = fixture.home();
    fs::create_dir_all(home.join(workspace)).unwrap(); // plain directory
    let storages = home.join(".dsh").join("storages");
    fs::create_dir_all(&storages).unwrap(); // plain directory
    fs::write(
        storages.join("workspace.json"),
        json!({
            "global": {"workspaceIds": ["w"]},
            "tables": {"workspaces": {"w": {"path": home.join(workspace)}}}
        })
        .to_string(),
    )
    .unwrap();
    let mut starts = fixture
        .starts()
        .with_deepseek_channel(Some(DeepSeekChannel::new(channel.clone())));
    let offer = starts
        .update_offers(&harness_sessions(&fixture))
        .into_iter()
        .find(|offer| offer.provider == Provider::DeepSeek)
        .unwrap();
    assert_eq!(
        offer.folders,
        ["~/project".to_owned(), format!("~/{workspace}")]
    );
    let host = harness_host(
        &channel,
        None,
        json!({"takenAt":1,"sessionId":HARNESS_SESSION,"startedAt":2}),
    );
    let mut request = harness_request(&fixture);
    request.folder = folder(&fixture, &offer.folders);
    let receipt = starts.start(request).unwrap();
    assert_eq!(receipt.state, "started", "{:?}", receipt.reason);
    let asked = host.join().unwrap();
    assert_eq!(asked["cwd"], json!(home.join(workspace)));
    asked
}

#[test]
fn a_workspace_among_codexs_worktrees_starts_as_it_is_offered() {
    started_in(".codex/worktrees/repro/demo", |_, folders| {
        folders[1].clone()
    });
}

#[test]
fn a_workspace_among_codexs_worktrees_starts_by_its_full_path_too() {
    started_in(".codex/worktrees/repro/demo", |fixture, _| {
        fixture
            .home()
            .join(".codex/worktrees/repro/demo")
            .to_string_lossy()
            .into_owned()
    });
}

/// The project of a Claude Code worktree is what a session's folder offers;
/// the worktree itself, kept as a workspace, starts in the worktree.
#[test]
fn a_workspace_that_is_a_claude_worktree_starts_in_the_worktree() {
    started_in("project/.claude/worktrees/task", |_, folders| {
        folders[1].clone()
    });
}

/// Naming the exact directory for the remote picker does not add the
/// worktree to an agent's own offers.
#[test]
fn a_session_among_codexs_worktrees_offers_no_folder() {
    let fixture = StartFixture::new();
    let starts = fixture.starts();
    let worktree = fixture.home().join(".codex/worktrees/task");
    fs::create_dir_all(&worktree).unwrap(); // plain directory
    assert_eq!(
        starts
            .offered_folder(&worktree.to_string_lossy())
            .as_deref(),
        Some("~/.codex/worktrees/task")
    );
    let own = starts.offers_for(&[json!({"source":"claude","cwd":worktree})]);
    assert!(kept::folders(&own, Provider::Claude).is_empty());
    assert_eq!(
        starts.offered_named(&worktree.to_string_lossy(), &["~/project".to_owned()]),
        None
    );
}
