use super::*;
use crate::{Log, ALL};
use serde_json::json;
use std::{fs, path::Path};

/// Every agent whose sessions are read answers for each question, and every
/// "no" and "cannot tell" says why in words of its own.
#[test]
fn every_agent_with_sessions_answers_each_question() {
    for agent in ALL {
        let reads = !agent.sources.macos.value().is_none_or(|all| all.is_empty());
        let Some(sessions) = agent.sessions else {
            continue;
        };
        assert!(reads, "{}: answers for sessions nobody reads", agent.id);
        for answer in [sessions.archived, sessions.deleted, sessions.parent] {
            let (Answer::Log(words)
            | Answer::List(words)
            | Answer::Never(words)
            | Answer::CannotTell(words)) = answer;
            assert!(words.len() > 10, "{}: {answer:?}", agent.id);
        }
        // What a list leaves out is said only by an agent that keeps one.
        if sessions.unnamed.is_some() {
            assert!(
                matches!(sessions.archived, Answer::List(_)),
                "{}: a list it does not keep",
                agent.id
            );
        }
    }
}

#[test]
fn a_log_keeps_the_three_states_apart() {
    let mut log = Log::new("/logs/x.jsonl".into(), "zcode");
    for there in [
        There::Listed,
        There::Archived(None),
        There::Archived(Some(7)),
        There::Deleted,
    ] {
        log.set_there(there);
        assert_eq!(log.there(), there);
        // A build from before `deleted` lists neither.
        assert_eq!(log.archived, there != There::Listed);
    }
}

#[test]
fn an_openclaw_log_says_by_its_name_what_became_of_its_session() {
    let there = |name: &str| {
        let mut log = Log::new(Path::new("/agents/main/sessions").join(name), "openclaw");
        log.openclaw(&json!({"type":"session"}));
        assert_eq!(log.id, "openclaw:abc", "{name}");
        log.there()
    };
    assert_eq!(there("abc.jsonl"), There::Listed);
    assert_eq!(
        there("abc.jsonl.reset.2026-12-01T10-20-30.500Z"),
        There::Archived(Some(1_796_120_430_500))
    );
    assert_eq!(there("abc.jsonl.reset.soon"), There::Archived(None));
    assert_eq!(
        there("abc.jsonl.deleted.2026-12-01T10-20-30.500Z"),
        There::Deleted
    );
    assert_eq!(
        there("abc.jsonl.bak.2026-12-01T10-20-30.500Z"),
        There::Deleted
    );
}

/// The Claude app's word on a session goes over its log's; one it leaves out
/// is told only where the app never had it.
#[test]
fn the_claude_apps_list_tells_listed_archived_and_unknown_sessions_apart() {
    let temp = tempfile::tempdir().unwrap();
    let base = temp.path().join("Claude");
    let account = base.join("claude-code-sessions/org/acct");
    fs::create_dir_all(&account).unwrap();
    let id = |n: u8| format!("aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaaa{n}");
    let mut lists = OwnLists::default();
    lists.claude.set_bases(vec![base]);
    lists.refresh(&[]);
    let tab = |n: u8, session: &str, more: serde_json::Value| {
        let tab = format!("local_11111111-1111-4111-8111-11111111111{n}");
        let mut meta = json!({"sessionId":tab,"cliSessionId":session});
        for (key, value) in more.as_object().unwrap() {
            meta[key] = value.clone();
        }
        fs::write(account.join(format!("{tab}.json")), meta.to_string()).unwrap();
    };
    tab(1, &id(1), json!({"isArchived":false}));
    tab(2, &id(2), json!({"isArchived":true,"archiveSetAtMs":7}));
    // Archived from two tabs, at two times; and from one while open in another.
    tab(3, &id(3), json!({"isArchived":true,"archiveSetAtMs":8}));
    tab(4, &id(3), json!({"isArchived":true,"archiveSetAtMs":9}));
    tab(5, &id(4), json!({"isArchived":true,"archiveSetAtMs":9}));
    tab(6, &id(4), json!({"isArchived":false}));
    assert!(lists.refresh(&[]));
    assert!(!lists.refresh(&[]), "nothing changed since");
    let there = |n: u8, client: &str| {
        let unnamed = || lists.unnamed("claude", Some(client));
        lists.named("claude", &id(n)).or_else(unnamed)
    };
    assert_eq!(there(1, "claude-desktop"), Some(There::Listed));
    assert_eq!(there(2, "claude-desktop"), Some(There::Archived(Some(7))));
    assert_eq!(there(3, "cli"), Some(There::Archived(Some(9))));
    assert_eq!(there(4, "claude-desktop"), Some(There::Listed));
    assert_eq!(there(9, "claude-desktop"), Some(There::CannotTell));
    assert_eq!(there(9, "cli"), Some(There::Listed));
    assert_eq!(lists.unnamed("codex", None), None, "its log says");
}

/// Without the app's list there is nothing to hold a session against: its
/// log says, as for a Claude Code used alone.
#[test]
fn a_list_that_was_not_found_says_nothing() {
    let lists = OwnLists::default();
    assert_eq!(lists.unnamed("claude", Some("claude-desktop")), None);
}

#[test]
fn harness_archives_are_read_from_its_workspace_file() {
    let temp = tempfile::tempdir().unwrap();
    let home = temp.path();
    fs::create_dir_all(home.join("storages")).unwrap();
    let file = home.join("storages/workspace.json");
    let roots = [(home.join("sessions"), "deepseek")];
    let mut lists = OwnLists::default();
    assert!(!lists.deepseek.refresh(&roots), "no file yet");
    fs::write(
        &file,
        json!({"global":{"archivedSessionIds":["session-a"]}}).to_string(),
    )
    .unwrap();
    assert!(lists.deepseek.refresh(&roots));
    assert!(!lists.deepseek.refresh(&roots));
    let there = |lists: &OwnLists, id: &str| {
        lists
            .named("deepseek", id)
            .or_else(|| lists.unnamed("deepseek", None))
    };
    assert_eq!(
        there(&lists, "deepseek:session-a"),
        Some(There::Archived(None))
    );
    assert_eq!(there(&lists, "deepseek:session-b"), None, "its log says");
    // Being written: what was read stays.
    fs::write(&file, "{").unwrap();
    assert!(!lists.deepseek.refresh(&roots));
    assert_eq!(
        there(&lists, "deepseek:session-a"),
        Some(There::Archived(None))
    );
    fs::write(
        &file,
        json!({"global":{"archivedSessionIds":[]}}).to_string(),
    )
    .unwrap();
    assert!(lists.deepseek.refresh(&roots), "restored");
    assert_eq!(there(&lists, "deepseek:session-a"), None);
}
