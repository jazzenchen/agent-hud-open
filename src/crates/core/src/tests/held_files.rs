//! A file of the Claude app's that can't be read for a while, as its writer
//! holds it (`agents::claude::read_file`).
use agent_hud_agents::claude::{processes::ClaudeProcesses, transcript::ClaudeDesktopIndex};
use agent_hud_agents::sessions::There;
use serde_json::json;
use std::{fs, path::Path};

#[cfg(unix)]
#[path = "held_files_unix.rs"]
mod host;
#[cfg(windows)]
#[path = "held_files_windows.rs"]
mod host;

const SESSION: &str = "aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaaaa";
const TAB: &str = "local_11111111-1111-4111-8111-111111111111";

fn write(file: &Path, says: &serde_json::Value) {
    fs::create_dir_all(file.parent().unwrap()).unwrap();
    fs::write(file, says.to_string()).unwrap();
}
fn tab(archived: bool) -> serde_json::Value {
    json!({"sessionId":TAB,"cliSessionId":SESSION,"isArchived":archived})
}

#[test]
fn a_session_the_app_holds_is_read_once_it_lets_go() {
    let temp = tempfile::tempdir().unwrap();
    let file = temp
        .path()
        .join(format!("claude-code-sessions/org/acct/{TAB}.json"));
    write(&file, &tab(false));
    let mut index = ClaudeDesktopIndex::default();
    index.set_bases(vec![temp.path().to_owned()]);
    let Some(held) = host::hold(&file) else {
        return;
    };
    index.refresh(&[]);
    assert!(!index.list.named.contains_key(SESSION));
    drop(held);
    // The file is as it was: only the look is new.
    assert!(index.refresh(&[]));
    assert_eq!(index.list.named[SESSION].there, There::Listed);

    // Known before, it stays known while the change can't be read.
    write(&file, &tab(true));
    let held = host::hold(&file);
    assert!(!index.refresh(&[]));
    assert_eq!(index.list.named[SESSION].there, There::Listed);
    drop(held);
    assert!(index.refresh(&[]));
    assert_eq!(index.list.named[SESSION].there, There::Archived(None));
}

#[test]
fn a_worktree_is_known_once_the_apps_list_can_be_read() {
    let temp = tempfile::tempdir().unwrap();
    let tabs = temp
        .path()
        .join(format!("claude-code-sessions/org/acct/{TAB}.json"));
    write(&tabs, &tab(false));
    let list = temp.path().join("git-worktrees.json");
    write(&list, &json!({"worktrees":{"/w/a":{"leasedBy":TAB}}}));
    let mut index = ClaudeDesktopIndex::default();
    index.set_bases(vec![temp.path().to_owned()]);
    let worktree = |index: &ClaudeDesktopIndex| {
        let entry = index.list.named[SESSION].entry.as_ref();
        entry.unwrap().worktree
    };
    let Some(held) = host::hold(&list) else {
        return;
    };
    index.refresh(&[]);
    assert!(!worktree(&index));
    drop(held);
    index.refresh(&[]);
    assert!(worktree(&index));
}

#[test]
fn a_running_session_stays_one_while_its_registry_file_is_held() {
    let temp = tempfile::tempdir().unwrap();
    let roots = [(temp.path().join(".claude/projects"), "claude")];
    let file = temp.path().join(".claude/sessions/42.json");
    let says = |status: &str| json!({"sessionId":SESSION,"kind":"interactive","entrypoint":"cli","status":status});
    write(&file, &says("idle"));
    let mut processes = ClaudeProcesses::default();
    processes.refresh(&roots, 1);
    assert_eq!(processes.client(SESSION), Some("cli"));
    write(&file, &says("waiting"));
    let Some(held) = host::hold(&file) else {
        return;
    };
    processes.refresh(&roots, 2);
    assert_eq!(processes.client(SESSION), Some("cli"));
    drop(held);
    assert!(processes.refresh(&roots, 3), "now read as waiting");
}
