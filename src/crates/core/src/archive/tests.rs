use super::*;
use crate::{AgentHudCore, SourceRoot};
use serde_json::json;
use std::path::Path;

const A: &str = "aaaaaaaa-0000-4000-8000-000000000001";
const B: &str = "bbbbbbbb-0000-4000-8000-000000000002";
const CHILD: &str = "agent-child";

fn iso(at: i64) -> String {
    chrono::DateTime::<chrono::Utc>::from_timestamp_millis(at)
        .unwrap()
        .to_rfc3339()
}

fn now() -> i64 {
    chrono::Utc::now().timestamp_millis()
}

fn core(home: &Path) -> AgentHudCore {
    let roots = [
        (home.join(".claude/projects"), "claude"),
        (home.join(".codex/sessions"), "codex"),
        (home.join(".codex/archived_sessions"), "codex"),
    ]
    .map(|(path, provider)| SourceRoot { path, provider });
    AgentHudCore::new(roots.into(), home.join("app"))
}

/// Adds a prompt, and its answer unless the turn still runs, to a Claude
/// Code session's log.
fn turn(home: &Path, id: &str, at: i64, answered: bool) {
    let folder = home.join(".claude/projects/p");
    fs::create_dir_all(&folder).unwrap();
    let file = folder.join(format!("{id}.jsonl"));
    let mut text = fs::read_to_string(&file).unwrap_or_default();
    let prompt = json!({"sessionId":id,"type":"user","uuid":format!("u{at}"),"timestamp":iso(at),"entrypoint":"cli","cwd":"/w/app","message":{"role":"user","content":format!("Work {at}")}});
    text.push_str(&format!("{prompt}\n"));
    if answered {
        text.push_str(&answer(id, at + 10));
    }
    fs::write(file, text).unwrap();
}

fn answer(id: &str, at: i64) -> String {
    let line = json!({"sessionId":id,"type":"assistant","uuid":format!("a{at}"),"timestamp":iso(at),"message":{"id":format!("m{at}"),"role":"assistant","model":"claude-fable-5","stop_reason":"end_turn","content":[{"type":"text","text":"Done"}],"usage":{"input_tokens":1,"output_tokens":1}}});
    format!("{line}\n")
}

fn listed(core: &mut AgentHudCore) -> Vec<String> {
    let snapshot = core.request("refresh", json!({})).unwrap();
    let page = core.request("sessions", json!({"scope":"all"})).unwrap();
    let ids = |rows: &Value| {
        let rows = rows.as_array().unwrap().iter();
        let mut ids = rows
            .map(|row| row["id"].as_str().unwrap().to_owned())
            .collect::<Vec<_>>();
        ids.sort();
        ids
    };
    let shown = ids(&snapshot["sessions"]);
    assert_eq!(shown, ids(&page["items"]), "both lists agree");
    shown
}

fn archive(core: &mut AgentHudCore, source: &str, id: &str, passes: bool) {
    core.request(
        "archive_sessions",
        json!({"sessions":[{"source":source,"id":id,"passes":passes}]}),
    )
    .unwrap();
}

fn away(core: &mut AgentHudCore) -> Vec<Value> {
    let answer = core.request("archived_sessions", json!({})).unwrap();
    answer["sessions"].as_array().unwrap().clone()
}

#[test]
fn a_session_put_away_leaves_every_list_until_it_is_restored() {
    let home = tempfile::tempdir().unwrap();
    let home = home.path();
    let at = now() - 60_000;
    turn(home, A, at, true);
    turn(home, B, at + 1, true);
    let mut first = core(home);
    assert_eq!(listed(&mut first), [A, B]);
    archive(&mut first, "claude", A, false);
    assert_eq!(listed(&mut first), [B]);
    let rows = away(&mut first);
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0]["id"], A);
    assert_eq!(rows[0]["cwd"], "/w/app");
    assert_eq!(rows[0]["inClient"], "no", "Claude Code is never told");
    let detail = first.request("session_detail", json!({"id":A})).unwrap();
    assert_eq!(
        detail["session"]["archived"], true,
        "it can still be read, and no sender takes it for a listed one"
    );
    drop(first);

    let mut again = core(home);
    assert_eq!(listed(&mut again), [B], "kept across a relaunch");
    let snapshot = again.request("snapshot", json!({})).unwrap();
    assert_eq!(snapshot["archived"]["total"], 1);
    again
        .request(
            "restore_sessions",
            json!({"sessions":[{"source":"claude","id":A}]}),
        )
        .unwrap();
    assert_eq!(listed(&mut again), [A, B]);
    assert!(away(&mut again).is_empty());
}

#[test]
fn a_sub_agent_is_put_away_with_its_session_and_never_on_its_own() {
    let home = tempfile::tempdir().unwrap();
    let home = home.path();
    let at = now() - 60_000;
    turn(home, A, at, true);
    let folder = home.join(".claude/projects/p").join(A).join("subagents");
    fs::create_dir_all(&folder).unwrap();
    let line = json!({"sessionId":A,"agentId":"child","isSidechain":true,"type":"assistant","uuid":"c","timestamp":iso(at),"message":{"id":"c","role":"assistant","model":"claude-fable-5","content":[{"type":"text","text":"Found"}],"usage":{"input_tokens":1,"output_tokens":1}}});
    fs::write(folder.join(format!("{CHILD}.jsonl")), format!("{line}\n")).unwrap();
    let mut core = core(home);
    core.request("refresh", json!({})).unwrap();
    let looked = core
        .request(
            "archive_candidates",
            json!({"sessions":[{"id":CHILD},{"id":A}]}),
        )
        .unwrap();
    assert_eq!(looked["unknown"], json!([CHILD]));
    assert_eq!(looked["sessions"][0]["id"], A);
    archive(&mut core, "claude", A, false);
    assert!(listed(&mut core).is_empty(), "its sub-agent is no root now");
}

#[test]
fn a_new_turn_brings_a_session_back() {
    let home = tempfile::tempdir().unwrap();
    let home = home.path();
    turn(home, A, now() - 60_000, true);
    let mut core = core(home);
    listed(&mut core);
    archive(&mut core, "claude", A, false);
    assert!(listed(&mut core).is_empty());
    turn(home, A, now() + 1_000, false);
    assert_eq!(listed(&mut core), [A]);
    assert!(away(&mut core).is_empty());
}

#[test]
fn a_session_put_away_mid_turn_comes_back_when_that_turn_ends() {
    let home = tempfile::tempdir().unwrap();
    let home = home.path();
    turn(home, A, now() - 5_000, false);
    turn(home, B, now() - 5_000, false);
    let mut core = core(home);
    assert_eq!(listed(&mut core), [A, B]);
    core.request(
        "archive_sessions",
        json!({"sessions":[{"source":"claude","id":A},{"source":"claude","id":B,"asking":true}]}),
    )
    .unwrap();
    assert!(listed(&mut core).is_empty(), "still at work");
    for id in [A, B] {
        let file = home.join(format!(".claude/projects/p/{id}.jsonl"));
        let text = fs::read_to_string(&file).unwrap();
        fs::write(file, text + &answer(id, now() + 1_000)).unwrap();
    }
    assert_eq!(
        listed(&mut core),
        [A],
        "the one that asked to be put away ends its turn with no news"
    );
}

#[test]
fn a_request_that_waits_on_the_person_brings_its_session_back() {
    let home = tempfile::tempdir().unwrap();
    let home = home.path();
    turn(home, A, now() - 60_000, true);
    let mut core = core(home);
    listed(&mut core);
    archive(&mut core, "claude", A, false);
    let _ticket = core.requests().register_native(
        "ask".into(),
        json!({"source":"claude","sessionId":A,"kind":"question"}),
        now() + 1_000,
    );
    assert_eq!(listed(&mut core), [A]);
}

fn untold(core: &mut AgentHudCore) -> Value {
    core.request("archive_untold", json!({})).unwrap()["sessions"].clone()
}

fn tell(core: &mut AgentHudCore, archived: bool, told: &str) {
    core.request(
        "archive_told",
        json!({"sessions":[{"source":"codex","id":A,"archived":archived,"told":told}]}),
    )
    .unwrap();
}

fn codex(home: &Path, folder: &str) {
    let at = now() - 60_000;
    let lines = [
        json!({"timestamp":iso(at),"type":"session_meta","payload":{"id":A,"cwd":"/w/app","originator":"codex_cli_rs","source":"cli"}}),
        json!({"timestamp":iso(at),"type":"event_msg","payload":{"type":"task_started","turn_id":"t1"}}),
        json!({"timestamp":iso(at + 1),"type":"event_msg","payload":{"type":"user_message","message":"Tidy the docs"}}),
        json!({"timestamp":iso(at + 2),"type":"event_msg","payload":{"type":"task_complete","turn_id":"t1","last_agent_message":"Done"}}),
    ];
    let folder = home.join(".codex").join(folder);
    fs::create_dir_all(&folder).unwrap();
    let text = lines.map(|line| format!("{line}\n")).concat();
    fs::write(folder.join(format!("rollout-{A}.jsonl")), text).unwrap();
}

#[test]
fn a_client_that_can_be_told_is_told_both_ways() {
    let home = tempfile::tempdir().unwrap();
    let home = home.path();
    codex(home, "sessions");
    let mut core = core(home);
    assert_eq!(listed(&mut core), [A]);
    archive(&mut core, "codex", A, true);
    assert_eq!(
        untold(&mut core),
        json!([{"source":"codex","id":A,"archived":true}])
    );
    assert_eq!(away(&mut core)[0]["inClient"], "waiting");
    tell(&mut core, true, "inUse");
    assert_eq!(away(&mut core)[0]["inClient"], "inUse");
    assert_eq!(untold(&mut core), json!([]), "asked again after a minute");
    let owed = core.request("archive_untold", json!({})).unwrap();
    assert_eq!(owed["later"], true, "which the host waits for");
    tell(&mut core, true, "done");
    // Codex moves what it archives.
    fs::remove_dir_all(home.join(".codex/sessions")).unwrap();
    codex(home, "archived_sessions");
    assert!(listed(&mut core).is_empty());
    assert_eq!(away(&mut core)[0]["inClient"], "archived");

    core.request(
        "restore_sessions",
        json!({"sessions":[{"source":"codex","id":A}]}),
    )
    .unwrap();
    assert_eq!(
        listed(&mut core),
        [A],
        "back at once, though Codex still has it archived"
    );
    assert_eq!(
        untold(&mut core),
        json!([{"source":"codex","id":A,"archived":false}])
    );
    tell(&mut core, false, "done");
    assert_eq!(untold(&mut core), json!([]));
    assert!(
        listed(&mut core).is_empty(),
        "from here on Codex's own archive is Codex's word"
    );
}

#[test]
fn a_session_restored_in_its_own_client_comes_back_here() {
    let home = tempfile::tempdir().unwrap();
    let home = home.path();
    codex(home, "sessions");
    let mut core = core(home);
    listed(&mut core);
    archive(&mut core, "codex", A, true);
    tell(&mut core, true, "done");
    assert!(listed(&mut core).is_empty(), "its log has not moved yet");
    fs::remove_dir_all(home.join(".codex/sessions")).unwrap();
    codex(home, "archived_sessions");
    assert!(listed(&mut core).is_empty());
    fs::remove_dir_all(home.join(".codex/archived_sessions")).unwrap();
    codex(home, "sessions");
    assert_eq!(listed(&mut core), [A]);
    assert_eq!(untold(&mut core), json!([]), "Codex restored it itself");
}

#[test]
fn a_client_told_after_its_session_came_back_restores_it() {
    let home = tempfile::tempdir().unwrap();
    let home = home.path();
    codex(home, "sessions");
    let mut core = core(home);
    listed(&mut core);
    archive(&mut core, "codex", A, true);
    core.request(
        "restore_sessions",
        json!({"sessions":[{"source":"codex","id":A}]}),
    )
    .unwrap();
    tell(&mut core, true, "done");
    assert_eq!(
        untold(&mut core),
        json!([{"source":"codex","id":A,"archived":false}])
    );
    assert_eq!(listed(&mut core), [A]);
}

#[test]
fn a_client_that_refuses_leaves_it_put_away_here_alone() {
    let home = tempfile::tempdir().unwrap();
    let home = home.path();
    codex(home, "sessions");
    let mut core = core(home);
    listed(&mut core);
    archive(&mut core, "codex", A, true);
    tell(&mut core, true, "refused");
    assert_eq!(away(&mut core)[0]["inClient"], "refused");
    assert_eq!(untold(&mut core), json!([]));
    assert!(listed(&mut core).is_empty());
}
