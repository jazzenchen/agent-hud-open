//! Independent native reads and lifecycle notifications.
use super::*;
use crate::conversation_feed::{Batch, ConversationSink, Fact, Kind, Role};
use std::sync::{Arc, Mutex};

#[derive(Default)]
struct Store {
    batches: Mutex<Vec<Batch>>,
    positions: Mutex<HashMap<PathBuf, u64>>,
}
impl ConversationSink for Store {
    fn deliver(&self, batch: Batch) -> Result<(), String> {
        let mut positions = self.positions.lock().unwrap();
        let known = positions.entry(batch.path.clone()).or_insert(0);
        *known = (*known).max(batch.end_offset);
        self.batches.lock().unwrap().push(batch);
        Ok(())
    }
    fn positions(&self) -> Result<HashMap<PathBuf, u64>, String> {
        Ok(self.positions.lock().unwrap().clone())
    }
}
impl Store {
    fn facts(&self) -> Vec<Fact> {
        self.batches
            .lock()
            .unwrap()
            .iter()
            .flat_map(|batch| batch.facts.clone())
            .collect()
    }
    fn take(&self) -> Vec<Fact> {
        let facts = self.facts();
        self.batches.lock().unwrap().clear();
        facts
    }
}

const ID: &str = "11111111-2222-3333-4444-cccccccccccc";

fn claude_log() -> (tempfile::TempDir, PathBuf) {
    let home = tempfile::tempdir().unwrap();
    let root = home.path().join(".claude/projects/p");
    std::fs::create_dir_all(&root).unwrap();
    (home, root.join(format!("{ID}.jsonl")))
}

fn iso(at: i64) -> String {
    chrono::DateTime::<Utc>::from_timestamp_millis(at)
        .unwrap()
        .to_rfc3339()
}
fn prompt(at: i64, id: &str, words: &str) -> Value {
    json!({"type":"user","sessionId":ID,"timestamp":iso(at),"uuid":format!("u{at}"),"promptId":id,"message":{"role":"user","content":words}})
}
fn said(at: i64, content: Value, stop: Option<&str>) -> Value {
    json!({"type":"assistant","sessionId":ID,"timestamp":iso(at),"uuid":format!("a{at}"),"message":{"id":format!("m{at}"),"model":"claude-opus-4-5","role":"assistant","stop_reason":stop,"content":content,"usage":{"input_tokens":10,"output_tokens":20}}})
}
fn result(at: i64, call: &str) -> Value {
    json!({"type":"user","sessionId":ID,"timestamp":iso(at),"uuid":format!("r{at}"),"message":{"role":"user","content":[{"type":"tool_result","tool_use_id":call,"content":"ok"}]}})
}
fn queued(at: i64, words: &str) -> Value {
    json!({"type":"attachment","sessionId":ID,"timestamp":iso(at),"uuid":format!("q{at}"),"attachment":{"type":"queued_command","prompt":words}})
}
fn write(path: &Path, rows: &[Value], append: bool) {
    use std::io::Write;
    let mut file = std::fs::OpenOptions::new()
        .create(true)
        .append(append)
        .write(true)
        .truncate(!append)
        .open(path)
        .unwrap();
    for row in rows {
        writeln!(file, "{row}").unwrap();
    }
}
fn texts(facts: &[Fact]) -> Vec<(Role, Kind, String, Option<String>)> {
    facts
        .iter()
        .filter_map(|fact| match fact {
            Fact::Item(item) => Some((item.role, item.kind, item.text.clone(), item.turn.clone())),
            _ => None,
        })
        .collect()
}

#[test]
fn a_read_hands_the_store_its_turn_items_and_end_once() {
    let (home, path) = claude_log();
    let t = Utc::now().timestamp_millis() - 600_000;
    write(
        &path,
        &[
            prompt(t, "prompt-1", "Fix the build"),
            said(t + 1_000, json!([{"type":"text","text":"Looking."}]), None),
            said(
                t + 2_000,
                json!([{"type":"tool_use","id":"tu1","name":"Bash","input":{}}]),
                Some("tool_use"),
            ),
            result(t + 3_000, "tu1"),
            // What a client hands the model as a user line is no user's words.
            json!({"type":"user","isMeta":true,"sessionId":ID,"timestamp":iso(t + 3_200),"uuid":"meta","message":{"role":"user","content":"Base directory for this skill"}}),
            queued(t + 3_500, "also run the tests"),
        ],
        false,
    );
    let store = Arc::new(Store::default());
    let mut core = fixture(home.path());
    let mut reader = ConversationFeed::default();
    core.request("snapshot", json!({})).unwrap();
    reader.poll(
        core.conversation_sources(),
        &(store.clone() as crate::conversation_feed::Sink),
    );
    let facts = store.take();
    assert!(
        matches!(&facts[0], Fact::TurnStarted { turn, prompt: Some(words), .. } if turn == "prompt-1" && words == "Fix the build"),
        "{facts:#?}"
    );
    let turn = Some("prompt-1".to_owned());
    assert_eq!(
        texts(&facts),
        vec![
            (Role::Assistant, Kind::Text, "Looking.".into(), turn.clone()),
            (Role::Assistant, Kind::Tool, "Bash".into(), turn.clone()),
            (
                Role::User,
                Kind::Text,
                "also run the tests".into(),
                turn.clone()
            ),
        ],
        "a tool's result is no item; words typed into the turn are the user's"
    );
    assert!(!facts.iter().any(|f| matches!(f, Fact::TurnEnded { .. })));

    // The next lines reach the store alone, with the turn's end.
    write(
        &path,
        &[said(
            t + 5_000,
            json!([{"type":"text","text":"Done."}]),
            Some("end_turn"),
        )],
        true,
    );
    core.request("snapshot", json!({})).unwrap();
    reader.poll(
        core.conversation_sources(),
        &(store.clone() as crate::conversation_feed::Sink),
    );
    let facts = store.take();
    assert_eq!(
        texts(&facts),
        vec![(Role::Assistant, Kind::Text, "Done.".into(), turn.clone())]
    );
    assert!(
        facts
            .iter()
            .any(|f| matches!(f, Fact::TurnEnded { turn, .. } if turn == "prompt-1")),
        "{facts:#?}"
    );
    let length = std::fs::metadata(&path).unwrap().len();
    assert_eq!(store.positions().unwrap().get(&path), Some(&length));
}

/// A message Agent HUD's plugin steered into the turn, as Claude Code
/// 2.1.346 logs it: no user line, but a queued command in the plugin's name
/// among the records of its queue, written once the tool call under way ended
/// with the time it was handed over. It is the user's words in that turn,
/// once, and begins none.
#[test]
fn a_message_steered_into_a_claude_turn_is_the_users_words_in_it_once() {
    let (home, path) = claude_log();
    let t = Utc::now().timestamp_millis() - 600_000;
    let words = "also run the tests";
    let queue = |at: i64, operation: &str| json!({"type":"queue-operation","operation":operation,"timestamp":iso(at),"sessionId":ID,"content":words});
    let mut removed = queue(t + 9_100, "remove");
    removed["reason"] = json!("absorbed_mid_turn");
    write(
        &path,
        &[
            prompt(t, "prompt-1", "Fix the build"),
            said(
                t + 1_000,
                json!([{"type":"tool_use","id":"tu1","name":"Bash","input":{}}]),
                Some("tool_use"),
            ),
            queue(t + 2_000, "enqueue"),
            result(t + 9_000, "tu1"),
            json!({"type":"attachment","isSidechain":false,"sessionId":ID,"timestamp":iso(t + 2_000),"uuid":"q1","renderedRole":"system",
                "attachment":{"type":"queued_command","prompt":words,"source_uuid":"c1","delivery_id":"d1","commandMode":"prompt",
                    "origin":{"kind":"plugin","name":"agent-hud","asUser":true},"timestamp":iso(t + 2_000),"sentAs":"system"},
                "rendered":[{"content":format!("<system-reminder>\nThe user sent a new message while you were working:\n{words}\n</system-reminder>")}]}),
            removed,
        ],
        false,
    );
    let store = Arc::new(Store::default());
    let mut core = fixture(home.path());
    let mut reader = ConversationFeed::default();
    core.request("snapshot", json!({})).unwrap();
    reader.poll(
        core.conversation_sources(),
        &(store.clone() as crate::conversation_feed::Sink),
    );
    let facts = store.take();
    let turn = Some("prompt-1".to_owned());
    assert_eq!(
        texts(&facts),
        vec![
            (Role::Assistant, Kind::Tool, "Bash".into(), turn.clone()),
            (Role::User, Kind::Text, words.into(), turn),
        ]
    );
    let began = facts
        .iter()
        .filter(|fact| matches!(fact, Fact::TurnStarted { .. }))
        .count();
    assert_eq!(began, 1, "{facts:#?}");
    assert!(!facts.iter().any(|f| matches!(f, Fact::TurnEnded { .. })));
}

#[test]
fn the_pictures_pasted_with_a_claude_prompt_are_kept_in_its_turn() {
    let (home, path) = claude_log();
    let t = Utc::now().timestamp_millis() - 600_000;
    let kept = "[Image: source: /tmp/s/images/1.png]";
    let mut companion = prompt(t, "prompt-1", "");
    companion["uuid"] = json!("c1");
    companion["isMeta"] = json!(true);
    companion["turnCompanion"] = json!(true);
    companion["message"]["content"] = json!([{"type":"text","text":kept}]);
    write(
        &path,
        &[prompt(t, "prompt-1", "What is this?"), companion],
        false,
    );
    let store = Arc::new(Store::default());
    let mut core = fixture(home.path());
    let mut reader = ConversationFeed::default();
    core.request("snapshot", json!({})).unwrap();
    reader.poll(
        core.conversation_sources(),
        &(store.clone() as crate::conversation_feed::Sink),
    );
    let facts = store.take();
    let turn = Some("prompt-1".to_owned());
    assert_eq!(
        texts(&facts),
        vec![(Role::User, Kind::Text, kept.into(), turn)]
    );
    let prompts: Vec<_> = facts
        .iter()
        .filter_map(|fact| match fact {
            Fact::TurnStarted { prompt, .. } => prompt.as_deref(),
            _ => None,
        })
        .collect();
    assert_eq!(prompts, ["What is this?"]);
}

#[test]
fn a_store_that_never_saw_a_log_gets_its_last_turns() {
    let (home, path) = claude_log();
    let t = Utc::now().timestamp_millis() - 600_000;
    write(
        &path,
        &[
            prompt(t, "prompt-1", "First"),
            said(
                t + 1_000,
                json!([{"type":"text","text":"One."}]),
                Some("end_turn"),
            ),
            prompt(t + 2_000, "prompt-2", "Second"),
            said(
                t + 3_000,
                json!([{"type":"text","text":"Two."}]),
                Some("end_turn"),
            ),
        ],
        false,
    );
    // The ledger read the log before the store existed.
    let mut core = fixture(home.path());
    core.request("snapshot", json!({})).unwrap();
    drop(core);
    let store = Arc::new(Store::default());
    let mut core = fixture(home.path());
    let mut reader = ConversationFeed::default();
    core.request("snapshot", json!({})).unwrap();
    reader.poll(
        core.conversation_sources(),
        &(store.clone() as crate::conversation_feed::Sink),
    );
    let facts = store.take();
    assert_eq!(
        texts(&facts),
        vec![
            (
                Role::Assistant,
                Kind::Text,
                "One.".into(),
                Some("prompt-1".into())
            ),
            (
                Role::Assistant,
                Kind::Text,
                "Two.".into(),
                Some("prompt-2".into())
            ),
        ],
        "{facts:#?}"
    );
    assert!(facts
        .iter()
        .any(|f| matches!(f, Fact::TurnEnded { turn, .. } if turn == "prompt-1")));
    assert!(facts
        .iter()
        .any(|f| matches!(f, Fact::TurnEnded { turn, .. } if turn == "prompt-2")));
    // Filled once: the next pass reads nothing again.
    core.request("snapshot", json!({})).unwrap();
    reader.poll(
        core.conversation_sources(),
        &(store.clone() as crate::conversation_feed::Sink),
    );
    assert!(texts(&store.take()).is_empty());
}

#[test]
fn a_store_left_behind_gets_only_the_span_it_lacks() {
    let (home, path) = claude_log();
    let t = Utc::now().timestamp_millis() - 600_000;
    write(
        &path,
        &[
            prompt(t, "prompt-1", "First"),
            said(t + 1_000, json!([{"type":"text","text":"One."}]), None),
        ],
        false,
    );
    let first = std::fs::metadata(&path).unwrap().len();
    write(
        &path,
        &[said(
            t + 2_000,
            json!([{"type":"text","text":"Two."}]),
            Some("end_turn"),
        )],
        true,
    );
    // The ledger has the whole log; the store only its first part, as after a
    // crash between the two writes.
    let mut core = fixture(home.path());
    core.request("snapshot", json!({})).unwrap();
    drop(core);
    let store = Arc::new(Store::default());
    store.positions.lock().unwrap().insert(path.clone(), first);
    let mut core = fixture(home.path());
    let mut reader = ConversationFeed::default();
    core.request("snapshot", json!({})).unwrap();
    reader.poll(
        core.conversation_sources(),
        &(store.clone() as crate::conversation_feed::Sink),
    );
    let facts = store.take();
    let items = texts(&facts);
    assert!(
        items.contains(&(
            Role::Assistant,
            Kind::Text,
            "Two.".into(),
            Some("prompt-1".into())
        )),
        "the missing text, in the turn that began before the span: {facts:#?}"
    );
    assert_eq!(
        store.positions().unwrap().get(&path),
        Some(&std::fs::metadata(&path).unwrap().len())
    );
}

#[test]
fn a_store_first_meeting_a_log_through_new_lines_still_gets_its_earlier_turns() {
    let (home, path) = claude_log();
    let t = Utc::now().timestamp_millis() - 600_000;
    write(
        &path,
        &[
            prompt(t, "prompt-1", "First"),
            said(
                t + 1_000,
                json!([{"type":"text","text":"One."}]),
                Some("end_turn"),
            ),
        ],
        false,
    );
    let mut core = fixture(home.path());
    core.request("snapshot", json!({})).unwrap();
    drop(core);
    // The session goes on while the app is new to the store.
    write(
        &path,
        &[
            prompt(t + 2_000, "prompt-2", "Second"),
            said(t + 3_000, json!([{"type":"text","text":"Two."}]), None),
        ],
        true,
    );
    let store = Arc::new(Store::default());
    let mut core = fixture(home.path());
    let mut reader = ConversationFeed::default();
    core.request("snapshot", json!({})).unwrap();
    reader.poll(
        core.conversation_sources(),
        &(store.clone() as crate::conversation_feed::Sink),
    );
    let items = texts(&store.take());
    assert!(
        items.contains(&(
            Role::Assistant,
            Kind::Text,
            "One.".into(),
            Some("prompt-1".into())
        )),
        "{items:#?}"
    );
    assert!(
        items.contains(&(
            Role::Assistant,
            Kind::Text,
            "Two.".into(),
            Some("prompt-2".into())
        )),
        "{items:#?}"
    );
}

#[test]
fn a_codex_turn_takes_the_prompt_that_follows_its_start() {
    let home = tempfile::tempdir().unwrap();
    let root = home.path().join(".codex/sessions/2026/10/25");
    std::fs::create_dir_all(&root).unwrap();
    let thread = "44444444-4444-4444-8444-444444444444";
    let path = root.join(format!("rollout-2026-10-25T10-00-00-{thread}.jsonl"));
    let t = Utc::now().timestamp_millis() - 600_000;
    let user = |at: i64, words: &str| json!({"timestamp":iso(at),"type":"response_item","payload":{"type":"message","role":"user","content":[{"type":"input_text","text":words}]}});
    write(
        &path,
        &[
            json!({"timestamp":iso(t),"type":"session_meta","payload":{"id":thread,"timestamp":iso(t),"cwd":"/w/repo","source":"cli","originator":"codex_cli_rs"}}),
            json!({"timestamp":iso(t),"type":"turn_context","payload":{"model":"gpt-5","turn_id":"t1"}}),
            // Codex starts the turn before it writes the prompt; this read
            // ends between the two.
            json!({"timestamp":iso(t + 100),"type":"event_msg","payload":{"type":"task_started","turn_id":"t1"}}),
        ],
        false,
    );
    let store = Arc::new(Store::default());
    let mut core = fixture(home.path());
    let mut reader = ConversationFeed::default();
    core.request("snapshot", json!({})).unwrap();
    reader.poll(
        core.conversation_sources(),
        &(store.clone() as crate::conversation_feed::Sink),
    );
    let first = store.take();
    write(
        &path,
        &[
            user(t + 200, "Fix the build"),
            json!({"timestamp":iso(t + 1_000),"type":"response_item","payload":{"type":"message","role":"assistant","content":[{"type":"output_text","text":"Looking."}]}}),
            // A steer: the user's words added to the running turn.
            user(t + 2_000, "also run the tests"),
        ],
        true,
    );
    core.request("snapshot", json!({})).unwrap();
    reader.poll(
        core.conversation_sources(),
        &(store.clone() as crate::conversation_feed::Sink),
    );
    let facts = [first, store.take()].concat();
    let prompts = facts
        .iter()
        .filter_map(|fact| match fact {
            Fact::TurnStarted { turn, prompt, .. } if turn == "t1" => prompt.clone(),
            _ => None,
        })
        .collect::<Vec<_>>();
    assert_eq!(prompts, vec!["Fix the build".to_owned()], "{facts:#?}");
    assert_eq!(
        texts(&facts)
            .into_iter()
            .map(|(role, _, text, _)| (role, text))
            .collect::<Vec<_>>(),
        vec![
            (Role::Assistant, "Looking.".to_owned()),
            (Role::User, "also run the tests".to_owned()),
        ],
        "the prompt is the turn's, not an item; a steer is the user's words"
    );
}

#[test]
fn a_command_and_an_edit_carry_their_actions_and_a_later_read_their_results() {
    let (home, path) = claude_log();
    let t = Utc::now().timestamp_millis() - 600_000;
    write(
        &path,
        &[
            prompt(t, "prompt-1", "Fix the build"),
            said(
                t + 1_000,
                json!([{"type":"tool_use","id":"tu1","name":"Bash","input":{"command":"cargo build"}}]),
                Some("tool_use"),
            ),
            said(
                t + 1_500,
                json!([{"type":"tool_use","id":"tu2","name":"Grep","input":{"pattern":"fn main"}}]),
                Some("tool_use"),
            ),
            result(t + 1_600, "tu2"),
        ],
        false,
    );
    let store = Arc::new(Store::default());
    let mut core = fixture(home.path());
    let mut reader = ConversationFeed::default();
    core.request("snapshot", json!({})).unwrap();
    reader.poll(
        core.conversation_sources(),
        &(store.clone() as crate::conversation_feed::Sink),
    );
    let details = |facts: &[Fact]| {
        facts
            .iter()
            .filter_map(|fact| match fact {
                Fact::Item(item) if item.kind == Kind::Tool => Some((
                    item.text.clone(),
                    item.detail
                        .as_deref()
                        .map(|detail| serde_json::from_str::<Value>(detail).unwrap()),
                )),
                _ => None,
            })
            .collect::<Vec<_>>()
    };
    assert_eq!(
        details(&store.take()),
        vec![
            (
                "Bash".to_owned(),
                Some(json!({"call":"tu1","actions":[{"command":"cargo build"}]}))
            ),
            // A tool of no kind keeps its name alone, and its result nothing.
            ("Grep".to_owned(), None),
        ]
    );

    // The command's result comes in a later read, and is still its own.
    let failed = json!({"type":"user","sessionId":ID,"timestamp":iso(t + 4_000),"uuid":"r1","message":{"role":"user","content":[{"type":"tool_result","tool_use_id":"tu1","is_error":true,"content":"error[E0425]: cannot find value"}]}});
    write(&path, &[failed], true);
    core.request("snapshot", json!({})).unwrap();
    reader.poll(
        core.conversation_sources(),
        &(store.clone() as crate::conversation_feed::Sink),
    );
    assert_eq!(
        details(&store.take()),
        vec![(
            String::new(),
            Some(
                json!({"result":{"call":"tu1","failed":true,"output":"error[E0425]: cannot find value"}})
            )
        )]
    );
}

#[test]
fn antigravity_switches_existing_sessions_without_losing_calls_or_replaying_compact_text() {
    let home = tempfile::tempdir().unwrap();
    let brain = home.path().join(".gemini/antigravity-agent-hud/brain");
    let dir = brain.join(ID).join(".system_generated/logs");
    std::fs::create_dir_all(&dir).unwrap();
    let compact = dir.join("transcript.jsonl");
    let full = dir.join("transcript_full.jsonl");
    let now = Utc::now().to_rfc3339();
    let rows = |content: &str, input: u64| {
        [
            json!({"step_index":110, "type":"USER_INPUT", "source":"USER_EXPLICIT",
               "created_at":now, "status":"DONE", "content":"Explore"}),
            json!({"step_index":111, "type":"PLANNER_RESPONSE", "source":"MODEL", "status":"DONE",
               "created_at":now, "input_tokens":input, "output_tokens":20, "content":content}),
        ]
    };
    let open = || {
        let mut core = fixture(home.path());
        core.provider_roots = vec![(brain.clone(), "antigravity")];
        core
    };
    write(&compact, &rows("<truncated 20564 bytes>", 100), false);
    assert_eq!(
        open().request("snapshot", json!({})).unwrap()["totals"]["total"],
        120
    );
    // The client's separate database already supplied metadata and usage.
    let db = rusqlite::Connection::open(home.path().join("app/ingestion.sqlite")).unwrap();
    db.execute(
        "UPDATE ingestion_logs SET payload=json_set(payload, '$.cwd','/project',
         '$.archived',json('true'),'$.source_state.hasInference',json('true'))",
        [],
    )
    .unwrap();
    drop(db);
    let answer = "项目进度".repeat(2200);
    write(&full, &rows(&answer, 800), false);
    let mut core = open();
    assert_eq!(core.conversation_sources()[0].path, full);
    core.reads.time = Some(std::time::Duration::ZERO);
    core.request("refresh", json!({})).unwrap();
    assert!(!core.logs[&compact].gone);
    assert_eq!(core.conversation_sources()[0].path, full);
    core.reads.time = None;
    let key = ("antigravity".to_owned(), format!("antigravity:{ID}"));
    let check = |core: &AgentHudCore, path: &Path| {
        assert_eq!(core.session_map[&key], path);
        assert_eq!(core.selected().len(), 1);
        assert_eq!(core.logs.len(), 1);
        let head = &core.logs[path];
        assert_eq!(head.cwd.as_deref(), Some("/project"));
        assert!(head.archived && !head.gone);
        assert_eq!(head.usage.total(), 120);
        let db = core.database.as_ref().unwrap();
        let calls: (i64, String) = db
            .query_row(
                "SELECT count(*),min(contribution) FROM usage_meter_event",
                [],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .unwrap();
        assert_eq!(calls.0, 1);
        assert_eq!(Path::new(&calls.1), path);
    };
    assert_eq!(
        core.request("refresh", json!({})).unwrap()["totals"]["total"],
        120
    );
    check(&core, &full);
    let store = Arc::new(Store::default());
    ConversationFeed::default().poll(
        core.conversation_sources(),
        &(store.clone() as crate::conversation_feed::Sink),
    );
    let facts = store.take();
    assert!(
        matches!(&facts[0], Fact::TurnStarted { turn, prompt: Some(prompt), .. }
        if turn == "step-110" && prompt == "Explore")
    );
    let items = texts(&facts);
    assert_eq!(items.len(), 1);
    assert_eq!(items[0].2, answer);
    assert_eq!(items[0].3.as_deref(), Some("step-110"));

    // Hooks can point to either name before the file watcher sees the change.
    std::fs::remove_file(&full).unwrap();
    assert_eq!(core.remind_paths(vec![full.clone()]), 1);
    core.read_reminded_logs();
    check(&core, &compact);
    write(&full, &rows(&answer, 800), false);
    assert_eq!(core.remind_paths(vec![compact, full.clone()]), 1);
    core.read_reminded_logs();
    check(&core, &full);
    drop(core);
    let mut core = open();
    // An unchanged JSONL checkpoint already accounts for this session.
    // The directory must be ready even before a budget to read logs again.
    core.reads.time = Some(std::time::Duration::ZERO);
    core.request("snapshot", json!({})).unwrap();
    assert!(!core.reads.pending.contains(&full));
    check(&core, &full);
}

/// Antigravity writes a step's time as `created_at`. A turn read from its log,
/// on the first read or a later one, starts when its prompt was written, so a
/// reader can show it before any reply.
#[test]
fn an_antigravity_turn_starts_when_its_prompt_was_written() {
    let id = "47a5948f-28f7-47b6-a90c-9ffbe58368c8";
    let t = Utc::now().timestamp_millis() / 1_000 * 1_000 - 600_000;
    let step = |index: u64, at: i64, kind: &str, extra: Value| {
        let mut row = json!({"step_index":index,"source":"MODEL","type":kind,"status":"DONE","created_at":chrono::DateTime::<Utc>::from_timestamp_millis(at).unwrap().format("%Y-%m-%dT%H:%M:%SZ").to_string()});
        row.as_object_mut()
            .unwrap()
            .extend(extra.as_object().unwrap().clone());
        row
    };
    let rows = [
        step(
            0,
            t,
            "USER_INPUT",
            json!({"source":"USER_EXPLICIT","content":"<USER_REQUEST>\nTidy up\n</USER_REQUEST>"}),
        ),
        step(
            1,
            t + 1_000,
            "PLANNER_RESPONSE",
            json!({"thinking":"Looking around"}),
        ),
    ];
    let starts = |facts: &[Fact]| {
        facts.iter().find_map(|fact| match fact {
            Fact::TurnStarted { turn, at_ms, .. } if turn == "step-0" => Some(*at_ms),
            _ => None,
        })
    };
    for first_seen_by_the_store in [false, true] {
        let home = tempfile::tempdir().unwrap();
        let dir = home.path().join(format!(
            ".gemini/antigravity/brain/{id}/.system_generated/logs"
        ));
        std::fs::create_dir_all(&dir).unwrap();
        write(&dir.join("transcript.jsonl"), &rows, false);
        let brain = vec![(home.path().join(".gemini/antigravity/brain"), "antigravity")];
        if first_seen_by_the_store {
            // The ledger read the log before the store existed.
            let mut core = fixture(home.path());
            core.provider_roots = brain.clone();
            core.request("snapshot", json!({})).unwrap();
        }
        let store = Arc::new(Store::default());
        let mut core = fixture(home.path());
        core.provider_roots = brain.clone();
        let mut reader = ConversationFeed::default();
        // The store meets the log on this pass and is given it on the next.
        core.request("snapshot", json!({})).unwrap();
        reader.poll(
            core.conversation_sources(),
            &(store.clone() as crate::conversation_feed::Sink),
        );
        core.request("snapshot", json!({})).unwrap();
        reader.poll(
            core.conversation_sources(),
            &(store.clone() as crate::conversation_feed::Sink),
        );
        let facts = store.take();
        assert_eq!(starts(&facts), Some(Some(t)), "{facts:#?}");
    }
}

#[test]
fn a_store_that_never_saw_a_compressed_harness_log_gets_its_turns() {
    let home = tempfile::tempdir().unwrap();
    let folder = home.path().join(".dsh/sessions/--w--/session-f8d6");
    std::fs::create_dir_all(&folder).unwrap();
    let at = Utc::now().timestamp_millis() - 60_000;
    let rows = [
        json!({"type":"session","version":4,"id":"session-f8d6","createdAt":at,"cwd":"/w"}),
        json!({"type":"turn/start","seq":5,"time":at + 1_000,"data":{"turn":1}}),
        json!({"type":"user/message","seq":8,"time":at + 1_010,"data":{"content":[{"type":"text","text":"Ask me one question."}],"source":{"kind":"user"},"role":"user"}}),
        json!({"type":"assistant/message","seq":25,"time":at + 2_000,"data":{"turn":1,"step":1,"message":{"role":"assistant","content":[{"type":"text","text":"Which colour?"}]}}}),
        json!({"type":"turn/end","seq":27,"time":at + 2_010,"data":{"turn":1,"reason":{"kind":"completed"}}}),
    ];
    // Every Harness log is compressed, a frame each time it writes.
    let bytes = rows
        .iter()
        .flat_map(|row| zstd::stream::encode_all(format!("{row}\n").as_bytes(), 3).unwrap())
        .collect::<Vec<_>>();
    std::fs::write(folder.join("session.v4.jsonl.zstd"), bytes).unwrap();
    let store = Arc::new(Store::default());
    let mut core = fixture(home.path());
    core.provider_roots
        .push((home.path().join(".dsh/sessions"), "deepseek"));
    let mut reader = ConversationFeed::default();
    core.request("snapshot", json!({})).unwrap();
    reader.poll(
        core.conversation_sources(),
        &(store.clone() as crate::conversation_feed::Sink),
    );
    let facts = store.take();
    let said = texts(&facts)
        .into_iter()
        .map(|(role, _, text, _)| (role, text))
        .collect::<Vec<_>>();
    assert!(
        facts
            .iter()
            .any(|f| matches!(f, Fact::TurnStarted { turn, prompt, .. }
            if turn == "1" && prompt.as_deref() == Some("Ask me one question."))),
        "{facts:#?}"
    );
    assert!(
        said.contains(&(Role::Assistant, "Which colour?".into())),
        "{facts:#?}"
    );
    // Filled once: the next pass reads nothing again.
    core.request("snapshot", json!({})).unwrap();
    reader.poll(
        core.conversation_sources(),
        &(store.clone() as crate::conversation_feed::Sink),
    );
    assert!(texts(&store.take()).is_empty());
}

/// Once the launch's logs are read, a new session reaches the store in the
/// pass that reads it, though another log still waits.
#[test]
fn a_new_session_reaches_the_store_while_another_log_waits() {
    let home = tempfile::tempdir().unwrap();
    let root = home.path().join(".claude/projects/p");
    std::fs::create_dir_all(&root).unwrap();
    let store = Arc::new(Store::default());
    let mut core = fixture(home.path());
    let mut reader = ConversationFeed::default();
    core.request("snapshot", json!({})).unwrap();
    reader.poll(
        core.conversation_sources(),
        &(store.clone() as crate::conversation_feed::Sink),
    );
    let at = Utc::now().timestamp_millis() - 60_000;
    for n in [1, 2] {
        let id = format!("{n}1111111-2222-3333-4444-555555555555");
        let prompt = json!({"type":"user","sessionId":id,"timestamp":iso(at),"uuid":"u","promptId":"p","message":{"role":"user","content":"hi"}});
        std::fs::write(root.join(format!("{id}.jsonl")), format!("{prompt}\n")).unwrap();
    }
    // Room for one of the two in this pass.
    core.reads.budget = Some(1);
    core.file_changes(None);
    core.request("snapshot", json!({})).unwrap();
    reader.poll(
        core.conversation_sources(),
        &(store.clone() as crate::conversation_feed::Sink),
    );
    assert_eq!(core.waiting_reads(), 1);
    assert_eq!(store.positions().unwrap().len(), 1, "the one that was read");
    core.request("snapshot", json!({})).unwrap();
    reader.poll(
        core.conversation_sources(),
        &(store.clone() as crate::conversation_feed::Sink),
    );
    assert_eq!(core.waiting_reads(), 0);
    assert_eq!(store.positions().unwrap().len(), 2);
}

#[test]
fn standard_events_reach_the_host_from_a_claude_log_without_a_conversation_store() {
    let (home, path) = claude_log();
    let mut core = fixture(home.path());
    let (tx, rx) = std::sync::mpsc::channel();
    core.on_standard_event(move |event| tx.send(event).unwrap());
    // Both lines must postdate the tracker's millisecond launch cutoff.
    std::thread::sleep(std::time::Duration::from_millis(2));
    let at = Utc::now().timestamp_millis();
    write(
        &path,
        &[
            prompt(at, "prompt-1", "Fix the build"),
            said(
                at,
                json!([{"type":"text","text":"Done."}]),
                Some("end_turn"),
            ),
        ],
        false,
    );
    for _ in 0..2 {
        core.request("snapshot", json!({})).unwrap();
    }
    let events = rx.try_iter().map(|e| e.with_content()).collect::<Vec<_>>();
    assert_eq!(events.len(), 3, "{events:#?}");
    assert_eq!(events[0]["type"], "session.created");
    let events = &events[1..];
    assert_eq!(events[0]["type"], "session.turn.started");
    assert_eq!(events[1]["type"], "session.turn.completed");
    assert_eq!(events[1]["native_session_id"], ID);
    assert_eq!(events[1]["turn_id"], "prompt-1");
    assert_eq!(events[1]["message"], "Done.");
}

#[test]
fn indexing_never_moves_the_native_cursor_and_a_partial_append_waits() {
    let (home, path) = claude_log();
    let at = Utc::now().timestamp_millis() - 10000;
    write(&path, &[prompt(at, "p", "hello")], false);
    let mut core = fixture(home.path());
    core.request("snapshot", json!({})).unwrap();
    let store = Arc::new(Store::default());
    let sink: crate::conversation_feed::Sink = store.clone();
    let mut feed = ConversationFeed::default();
    feed.poll(core.conversation_sources(), &sink);
    assert!(!store.take().is_empty());
    let log = core.logs.get_mut(&path).unwrap();
    log.offset = 0;
    log.parser_version -= 1;
    feed.poll(core.conversation_sources(), &sink);
    assert!(store.take().is_empty());
    let line = said(at + 1, json!([{"type":"text","text":"new"}]), None).to_string();
    use std::io::Write;
    let mut file = std::fs::OpenOptions::new()
        .append(true)
        .open(&path)
        .unwrap();
    file.write_all(line.as_bytes()).unwrap();
    feed.poll(core.conversation_sources(), &sink);
    assert!(store.take().is_empty());
    writeln!(file).unwrap();
    feed.poll(core.conversation_sources(), &sink);
    assert_eq!(texts(&store.take()).len(), 1);
    core.file_changes(None);
    core.request("snapshot", json!({})).unwrap();
    feed.poll(core.conversation_sources(), &sink);
    assert!(texts(&store.take()).is_empty());
}
