use crate::{AgentHudCore, SourceRoot};
use serde_json::{json, Value};
use std::{fmt::Write as _, fs, path::Path};

const ID: &str = "5e55105e-0000-4000-8000-000000000001";

/// `turns` turns of a Claude session in September, each with `padding` bytes
/// of a tool's output in it, as one log.
fn log(home: &Path, turns: usize, padding: usize) -> std::path::PathBuf {
    let folder = home.join(".claude/projects/p");
    fs::create_dir_all(&folder).unwrap();
    let mut text = String::new();
    for n in 0..turns {
        let at = format!("2026-09-02T{:02}:{:02}:00Z", n / 60, n % 60);
        let prompt = json!({"sessionId":ID,"type":"user","uuid":format!("u{n}"),"promptId":format!("p{n}"),"timestamp":at,
            "entrypoint":"claude-desktop","cwd":"/w/app","message":{"role":"user","content":format!("Ask {n}")}});
        let output = json!({"sessionId":ID,"type":"user","uuid":format!("r{n}"),"timestamp":at,
            "message":{"role":"user","content":[{"type":"tool_result","tool_use_id":"t","content":"x".repeat(padding)}]}});
        let answer = json!({"sessionId":ID,"type":"assistant","uuid":format!("a{n}"),"timestamp":at,
            "message":{"id":format!("m{n}"),"role":"assistant","model":"claude-fable-5","stop_reason":"end_turn",
                "content":[{"type":"text","text":format!("Answer {n}")}],"usage":{"input_tokens":1,"output_tokens":1}}});
        writeln!(text, "{prompt}\n{output}\n{answer}").unwrap();
    }
    let file = folder.join(format!("{ID}.jsonl"));
    fs::write(&file, text).unwrap();
    file
}

fn core(home: &Path) -> AgentHudCore {
    let root = SourceRoot {
        path: home.join(".claude/projects"),
        provider: "claude",
    };
    let mut core = AgentHudCore::new(vec![root], home.join("app"));
    core.request("snapshot", json!({})).unwrap();
    core
}

fn read(core: &mut AgentHudCore, before: &Value) -> Value {
    let asked = json!({"source":"claude","id":ID,"before":before});
    core.request("session_transcript", asked).unwrap()
}

/// The words of a stretch, in order.
fn words(stretch: &Value) -> Vec<String> {
    let facts = stretch["facts"].as_array().unwrap().iter();
    let words = facts.filter_map(|fact| {
        let said = &fact["TurnStarted"]["prompt"];
        said.as_str().or(fact["Item"]["text"].as_str())
    });
    words.map(str::to_owned).collect()
}

#[test]
fn a_session_from_september_opens_with_what_was_said() {
    let home = tempfile::tempdir().unwrap();
    log(home.path(), 2, 10);
    let mut core = core(home.path());
    let read = read(&mut core, &Value::Null);
    assert_eq!(read["text"], "here");
    assert_eq!(words(&read), ["Ask 0", "Answer 0", "Ask 1", "Answer 1"]);
    assert_eq!(read["before"], Value::Null, "nothing came before");
    let unknown = core.request("session_transcript", json!({"id":"nobody"}));
    assert_eq!(unknown.unwrap(), Value::Null);
}

#[test]
fn a_long_session_is_read_back_a_stretch_at_a_time_and_whole() {
    let home = tempfile::tempdir().unwrap();
    log(home.path(), 12, 600 * 1024);
    let mut core = core(home.path());
    let excerpt = core
        .request("session_excerpt", json!({"source":"claude","id":ID}))
        .unwrap();
    assert_eq!(
        excerpt,
        json!({
            "first":"Ask 0", "lastUser":"Ask 11","last":"Answer 11","role":"assistant","truncated":false
        })
    );
    let mut all = Vec::<String>::new();
    let mut before = Value::Null;
    let mut stretches = 0;
    loop {
        let stretch = read(&mut core, &before);
        let mut said = words(&stretch);
        assert!(said[0].starts_with("Ask"), "each begins with a turn");
        said.append(&mut all);
        all = said;
        before = stretch["before"].clone();
        stretches += 1;
        if before.is_null() {
            break;
        }
    }
    assert!(stretches > 2, "{stretches}");
    let turns = (0..12).flat_map(|n| [format!("Ask {n}"), format!("Answer {n}")]);
    assert_eq!(all, turns.collect::<Vec<_>>());
}

#[test]
fn codex_pages_split_a_long_turn_at_a_named_row_without_replaying_its_start() {
    let home = tempfile::tempdir().unwrap();
    let path = home.path().join("rollout.jsonl");
    let message = |id: &str, text: &str| {
        json!({"type":"response_item","payload":{"type":"message","role":"assistant",
            "id":id,"content":[{"type":"output_text","text":text}]}})
    };
    let mut log = String::new();
    writeln!(
        log,
        "{}",
        json!({"timestamp":"2027-01-01T21:05:00Z","type":"event_msg",
        "payload":{"type":"task_started","turn_id":"long"}})
    )
    .unwrap();
    writeln!(log, "{}", message("one", "early")).unwrap();
    writeln!(log, "{}", "x".repeat(super::SPAN as usize + 50)).unwrap();
    let boundary = log.len() as u64;
    writeln!(
        log,
        "{}",
        json!({"type":"turn_context","payload":{"turn_id":"long"}})
    )
    .unwrap();
    writeln!(log, "{}", message("two", "late")).unwrap();
    fs::write(&path, log).unwrap();
    let latest = super::file(&path, u64::MAX, "codex", None).unwrap();
    assert_eq!(latest.first, Some(boundary));
    assert_eq!(words(&json!({"facts":latest.facts})), ["late"]);
    let previous = super::file(&path, boundary, "codex", None).unwrap();
    assert_eq!(previous.first, None);
    assert_eq!(words(&json!({"facts":previous.facts})), ["early"]);
}

#[test]
fn a_log_its_agent_took_away_is_said_to_be_gone() {
    let home = tempfile::tempdir().unwrap();
    let file = log(home.path(), 2, 10);
    let mut core = core(home.path());
    fs::remove_file(file).unwrap();
    // Before a pass has noticed, and after.
    assert_eq!(read(&mut core, &Value::Null)["text"], "gone");
    core.file_changes(None);
    core.request("snapshot", json!({})).unwrap();
    assert_eq!(
        read(&mut core, &Value::Null),
        json!({"text":"gone","facts":[]})
    );
}
