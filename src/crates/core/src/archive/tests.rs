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
        (home.join(".dsh/sessions"), "deepseek"),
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

fn archive(core: &mut AgentHudCore, source: &str, id: &str) {
    core.request(
        "archive_sessions",
        json!({"sessions":[{"source":source,"id":id}]}),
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
    archive(&mut first, "claude", A);
    assert_eq!(away(&mut first)[0]["inClient"], "waiting");
    tell_of(&mut first, "claude", true, "unsupported");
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
    assert_eq!(detail["session"]["inClient"], "no");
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
    archive(&mut core, "claude", A);
    assert!(listed(&mut core).is_empty(), "its sub-agent is no root now");
}

#[test]
fn a_new_turn_brings_a_session_back() {
    let home = tempfile::tempdir().unwrap();
    let home = home.path();
    turn(home, A, now() - 60_000, true);
    let mut core = core(home);
    listed(&mut core);
    archive(&mut core, "claude", A);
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
    archive(&mut core, "claude", A);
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

fn tell(core: &mut AgentHudCore, archived: bool, came: &str) {
    tell_of(core, "codex", archived, came);
}

/// What came of asking `source` about A, as the drivers answer.
fn tell_of(core: &mut AgentHudCore, source: &str, archived: bool, came: &str) {
    let mut answer = match came {
        "inUse" | "notRunning" | "noAnswer" => json!({"came":"later","why":came}),
        _ => json!({"came":came}),
    };
    if matches!(came, "inUse" | "refused") {
        answer["said"] = json!("unsaved");
    }
    answer["source"] = json!(source);
    answer["id"] = json!(A);
    answer["archived"] = json!(archived);
    core.request("archive_told", json!({"sessions":[answer]}))
        .unwrap();
}

/// Codex's one thread, in `folder` alone: it moves what it archives.
fn codex(home: &Path, folder: &str) {
    for folder in ["sessions", "archived_sessions"] {
        let _ = fs::remove_dir_all(home.join(".codex").join(folder));
    }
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

/// What the file keeps.
fn kept(home: &Path) -> Vec<Value> {
    let file = fs::read(home.join("app/archived-sessions.json"));
    file.map_or_else(
        |_| Vec::new(),
        |file| serde_json::from_slice(&file).unwrap(),
    )
}

/// The person chose Agent HUD alone: its agent is never asked, and it comes
/// back by their word.
#[test]
fn one_archived_here_alone_is_not_passed_on() {
    let home = tempfile::tempdir().unwrap();
    let home = home.path();
    turn(home, A, now() - 60_000, true);
    let mut core = core(home);
    assert_eq!(listed(&mut core), [A]);
    let asked = json!({"sessions":[{"source":"claude","id":A}],"hereOnly":true});
    core.request("archive_sessions", asked).unwrap();
    assert!(listed(&mut core).is_empty());
    assert_eq!(away(&mut core)[0]["inClient"], "no");
    let owed = core.request("archive_untold", json!({})).unwrap();
    assert_eq!(owed, json!({"sessions":[],"later":null}));
    let back = json!({"sessions":[{"source":"claude","id":A}]});
    core.request("restore_sessions", back).unwrap();
    assert_eq!(listed(&mut core), [A]);
}

#[test]
fn what_an_agent_archived_is_kept_by_that_agent_alone() {
    let home = tempfile::tempdir().unwrap();
    let home = home.path();
    codex(home, "sessions");
    let mut core = core(home);
    assert_eq!(listed(&mut core), [A]);
    archive(&mut core, "codex", A);
    assert_eq!(
        untold(&mut core),
        json!([{"source":"codex","id":A,"client":"codex","listedAs":null,"folder":"/w/app","below":[]}])
    );
    assert_eq!(away(&mut core)[0]["inClient"], "waiting");
    tell(&mut core, true, "inUse");
    assert_eq!(away(&mut core)[0]["inClient"], "inUse");
    assert_eq!(untold(&mut core), json!([]), "asked again after a minute");
    let owed = core.request("archive_untold", json!({})).unwrap();
    let later = owed["later"].as_i64().unwrap();
    assert!((1..=60_000).contains(&later), "which the host waits for");
    assert_eq!(kept(home).len(), 1);

    tell(&mut core, true, "done");
    assert!(kept(home).is_empty(), "Codex keeps it now");
    assert!(listed(&mut core).is_empty(), "before its log has moved");
    assert_eq!(away(&mut core)[0]["inClient"], "archived");
    assert!(away(&mut core)[0]["archivedAt"].is_string());
    codex(home, "archived_sessions");
    assert!(listed(&mut core).is_empty());
    assert_eq!(away(&mut core).len(), 1);

    tell(&mut core, false, "noAnswer");
    assert_eq!(away(&mut core).len(), 1, "Codex did not restore it");
    tell(&mut core, false, "done");
    assert_eq!(listed(&mut core), [A], "before its log has moved back");
    codex(home, "sessions");
    assert_eq!(listed(&mut core), [A]);
    assert!(away(&mut core).is_empty());
}

#[test]
fn a_session_restored_in_its_agent_is_listed_again_though_agent_hud_was_closed() {
    let home = tempfile::tempdir().unwrap();
    let home = home.path();
    codex(home, "sessions");
    let mut first = core(home);
    listed(&mut first);
    archive(&mut first, "codex", A);
    tell(&mut first, true, "done");
    codex(home, "archived_sessions");
    assert!(listed(&mut first).is_empty());
    drop(first);
    codex(home, "sessions");
    let mut again = core(home);
    assert_eq!(listed(&mut again), [A]);
    codex(home, "archived_sessions");
    assert!(listed(&mut again).is_empty());
    codex(home, "sessions");
    assert_eq!(listed(&mut again), [A], "nor while it runs");
    assert_eq!(untold(&mut again), json!([]));
}

#[test]
fn an_agent_that_archived_it_by_itself_ends_what_is_kept_here() {
    let home = tempfile::tempdir().unwrap();
    let home = home.path();
    codex(home, "sessions");
    let mut core = core(home);
    listed(&mut core);
    archive(&mut core, "codex", A);
    tell(&mut core, true, "inUse");
    codex(home, "archived_sessions");
    assert!(listed(&mut core).is_empty());
    assert!(kept(home).is_empty());
    assert_eq!(away(&mut core)[0]["inClient"], "archived");
}

#[test]
fn a_client_that_refuses_leaves_it_put_away_here_alone() {
    let home = tempfile::tempdir().unwrap();
    let home = home.path();
    codex(home, "sessions");
    let mut core = core(home);
    listed(&mut core);
    archive(&mut core, "codex", A);
    tell(&mut core, true, "refused");
    assert_eq!(away(&mut core)[0]["inClient"], "refused");
    assert_eq!(untold(&mut core), json!([]));
    assert!(listed(&mut core).is_empty());
}

/// Before an agent's own archive was the truth, the file kept what agents
/// had archived too, and sessions on their way back.
#[test]
fn a_file_that_kept_what_agents_archived_leaves_them_to_those_agents() {
    let home = tempfile::tempdir().unwrap();
    let home = home.path();
    codex(home, "sessions");
    turn(home, B, now() - 60_000, true);
    let row = |source: &str, id: &str, client: &str, back: bool| json!({"source":source,"id":id,"atMs":now(),"doing":"idle","back":back,"client":client,"triedMs":0,"shown":{"title":"T"}});
    let rows = json!([
        row("codex", A, "archived", false),
        row("claude", B, "no", false)
    ]);
    fs::create_dir_all(home.join("app")).unwrap();
    fs::write(home.join("app/archived-sessions.json"), rows.to_string()).unwrap();
    let mut core = core(home);
    assert_eq!(listed(&mut core), [A], "restored in Codex since");
    assert_eq!(away(&mut core)[0]["id"], B);
}

fn harness(home: &Path, archived: Value) {
    let storages = home.join(".dsh/storages");
    fs::create_dir_all(&storages).unwrap();
    let text = match archived {
        Value::Array(_) => json!({"global":{"archivedSessionIds":archived}}).to_string(),
        _ => "{\"global\":{\"arch".into(),
    };
    fs::write(storages.join("workspace.json"), text).unwrap();
}

#[test]
fn harness_says_itself_what_it_has_archived() {
    let home = tempfile::tempdir().unwrap();
    let home = home.path();
    let folder = home.join(".dsh/sessions/--w--/session-f8d6");
    fs::create_dir_all(&folder).unwrap();
    let at = now() - 60_000;
    let lines = [
        json!({"type":"session","version":4,"id":"session-f8d6","createdAt":at,"cwd":"/w","isSeeded":false,"delegationDepth":0}),
        json!({"type":"turn/start","seq":1,"time":at,"data":{"turn":1}}),
        json!({"type":"user/message","seq":2,"time":at + 1,"data":{"content":[{"type":"text","text":"Sort the photos"}],"source":{"kind":"user"},"role":"user"}}),
        json!({"type":"turn/end","seq":3,"time":at + 2,"data":{"turn":1,"reason":{"kind":"completed"}}}),
    ];
    let text = lines.map(|line| format!("{line}\n")).concat();
    let bytes = zstd::stream::encode_all(text.as_bytes(), 3).unwrap();
    fs::write(folder.join("session.v4.jsonl.zstd"), bytes).unwrap();
    let mut core = core(home);
    assert_eq!(listed(&mut core), ["deepseek:session-f8d6"]);
    harness(home, json!(["session-f8d6", "session-gone"]));
    assert!(listed(&mut core).is_empty());
    let rows = away(&mut core);
    assert_eq!(rows.len(), 1, "one with no log is no session");
    assert_eq!(rows[0]["inClient"], "archived");
    assert_eq!(rows[0]["archivedAt"], Value::Null, "Harness does not say");
    harness(home, Value::Null);
    assert!(
        listed(&mut core).is_empty(),
        "a file being written says nothing"
    );
    harness(home, json!([]));
    assert_eq!(listed(&mut core), ["deepseek:session-f8d6"]);
}

/// Codex's own archive is thousands of sessions on a working computer.
#[test]
fn the_archive_is_one_list_of_both_kinds() {
    let home = tempfile::tempdir().unwrap();
    let home = home.path();
    turn(home, A, now() - 60_000, true);
    let mut core = core(home);
    listed(&mut core);
    archive(&mut core, "claude", A);
    let codex_home = home.join(".codex");
    fs::create_dir_all(&codex_home).unwrap();
    let db = rusqlite::Connection::open(codex_home.join("state_5.sqlite")).unwrap();
    db.execute_batch("BEGIN; CREATE TABLE threads(id TEXT, archived INTEGER, archived_at INTEGER)")
        .unwrap();
    const MANY: i64 = 3_000;
    let start = now() - 400 * 86_400_000;
    for n in 0..MANY {
        let id = format!("01a00000-0000-7000-8000-{n:012}");
        let path = codex_home.join(format!("archived_sessions/rollout-{id}.jsonl"));
        let mut log = crate::Log::new(path.clone(), "codex");
        log.id = id.clone();
        log.observed = true;
        log.updated = iso(start + n);
        log.naming.name(0, Some(&format!("Session {n}")));
        if n == 1 {
            log.live.parent_id = Some("01a00000-0000-7000-8000-000000000000".into());
        }
        let mut head = LogHead::from_log(&log);
        head.gone = n == 2;
        core.logs.insert(path, head);
        // The first was archived last.
        let at = (start + 86_400_000 * 300 - n * 1_000) / 1_000;
        db.execute("INSERT INTO threads VALUES (?1, 1, ?2)", (&id, at))
            .unwrap();
    }
    db.execute_batch("COMMIT").unwrap();
    core.usage_projection = None;
    let page = |core: &mut AgentHudCore, params: Value| {
        let page = core.request("archived_sessions", params).unwrap();
        let titles = page["sessions"].as_array().unwrap().iter();
        let titles = titles.map(|row| row["title"].as_str().unwrap().to_owned());
        (titles.collect::<Vec<_>>(), page["total"].clone())
    };
    let (titles, total) = page(&mut core, json!({"limit":3}));
    assert_eq!(titles[1..], ["Session 0", "Session 3"], "{titles:?}");
    assert_eq!(total, MANY - 1, "no sub-agent, and none that is gone");
    let (titles, _) = page(&mut core, json!({"limit":MANY * 2}));
    assert_eq!(titles.last().unwrap(), "Session 2999");
    let (titles, total) = page(&mut core, json!({"search":"session 12"}));
    assert_eq!(titles[0], "Session 12");
    assert_eq!(total, 111);
    let (titles, total) = page(&mut core, json!({"sources":["claude"]}));
    assert_eq!((titles.len(), total), (1, json!(1)));
    let snapshot = core.request("request_snapshot", json!({})).unwrap();
    assert_eq!(snapshot["archived"]["total"], MANY - 1);
    let revision = snapshot["archived"]["revision"].as_u64().unwrap();
    assert!(revision < 1 << 53);
}

#[test]
fn archive_hooks_follow_committed_entries_once_per_session() {
    let dir = tempfile::tempdir().unwrap();
    let home = dir.path();
    for id in [A, B] {
        turn(home, id, now() - 60_000, true);
    }
    let mut core = core(home);
    listed(&mut core);
    let (tx, rx) = std::sync::mpsc::channel();
    core.on_standard_event(move |event| {
        if event.metadata()["type"] == "session.archived" {
            tx.send(event.with_content()).unwrap();
        }
    });
    let batch = json!({"sessions":[{"id":B},{"id":A},{"id":B},{"id":"missing"}]});
    // A directory in place of the archive makes its atomic rename fail.
    fs::create_dir_all(&core.archive.file).unwrap();
    assert!(core.request("archive_sessions", batch.clone()).is_err());
    assert!(rx.try_recv().is_err());
    fs::remove_dir(&core.archive.file).unwrap();
    core.request("archive_sessions", batch.clone()).unwrap();
    let saved = rx.try_iter().collect::<Vec<_>>();
    assert_eq!(saved.len(), 2);
    assert_eq!(saved[0]["session_id"], format!("claude:{B}"));
    assert_eq!(saved[1]["native_session_id"], A);
    core.request("archive_sessions", batch).unwrap();
    tell_of(&mut core, "claude", true, "inUse");
    tell_of(&mut core, "claude", true, "done");
    core.request(
        "restore_sessions",
        json!({"sessions":[{"id":B,"source":"claude"}]}),
    )
    .unwrap();
    assert!(rx.try_recv().is_err());
    core.request(
        "archive_sessions",
        json!({"hereOnly":true,"sessions":[{"id":B}]}),
    )
    .unwrap();
    let again = rx.try_recv().unwrap();
    assert_eq!(again["native_session_id"], B);
    assert_ne!(again["event_id"], saved[0]["event_id"]);
    assert!(rx.try_recv().is_err());
}
