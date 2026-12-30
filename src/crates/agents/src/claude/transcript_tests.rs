use super::*;
use crate::sessions::{Link, There};
use crate::{transcript::metering, LiveLog, Log};
use std::{fs, path::Path};

fn write_desktop_tab(
    base: &Path,
    folder: &str,
    stem: &str,
    cli_id: &str,
    archived: bool,
    spawn: Option<Value>,
) {
    let account = base.join(folder).join("org/acct");
    fs::create_dir_all(&account).unwrap();
    let mut metadata = json!({
        "sessionId": stem,
        "cliSessionId": cli_id,
        "isArchived": archived
    });
    if let Some(spawn) = spawn {
        metadata["remoteControlSpawn"] = spawn;
    }
    fs::write(account.join(format!("{stem}.json")), metadata.to_string()).unwrap();
}

fn assistant(id: Option<&str>, request: Option<&str>, model: &str, usage: Value) -> Value {
    let mut message = json!({"role":"assistant","model":model,"usage":usage,"content":[{"type":"text","text":"ok"}]});
    if let Some(id) = id {
        message["id"] = json!(id);
    }
    let mut line = json!({"type":"assistant","sessionId":"s1","timestamp":"2026-10-21T08:00:00Z","message":message});
    if let Some(request) = request {
        line["requestId"] = json!(request);
    }
    line
}

#[test]
fn a_managed_project_wake_does_not_become_the_session_title() {
    let mut log = Log::new("s1.jsonl".into(), "claude");
    let line = json!({
        "type":"user",
        "sessionId":"s1",
        "timestamp":"2026-11-03T08:00:00Z",
        "projectsUserTurn":true,
        "textNotTyped":true,
        "promptSource":"sdk",
        "entrypoint":"claude-desktop",
        "isSidechain":false,
        "message":{"role":"user","content":"<wake><project id=\"chan_abcdef123456\" type=\"project\"><thread ts=\"cmsg_abcdef123456_789\">"}
    });
    log.parse_claude(&line);

    assert_eq!(log.title(), "Claude Code");
    assert_eq!(log.meter_marks.len(), 1, "the wake still marks real work");
}

#[test]
fn thinking_tokens_count_as_reasoning_within_the_output() {
    let mut log = Log::new("s1.jsonl".into(), "claude");
    log.parse(&assistant(Some("m1"), None, "claude-fable-5", json!({"input_tokens":2,"output_tokens":448,"cache_read_input_tokens":100,"output_tokens_details":{"thinking_tokens":295}})));
    assert_eq!(log.usage.output, 153);
    assert_eq!(log.usage.reasoning, 295);
    assert_eq!(log.usage.total(), 2 + 448 + 100);
    let event = log.meter_events.values().next().unwrap();
    assert_eq!((event.usage.output, event.usage.reasoning), (153, 295));
    assert_eq!(
        log.turns[0]["output"], 448,
        "a turn's output keeps its thinking"
    );
}

#[test]
fn a_response_counts_its_whole_output_when_earlier_lines_had_part_of_it() {
    // Builds before about 2026-09 wrote the first blocks' lines with the
    // output counted so far; only the last line holds the whole count.
    let mut log = Log::new("s1.jsonl".into(), "claude");
    let line = |output, thinking: Option<u64>| {
        let mut usage = json!({"input_tokens":2,"output_tokens":output,"cache_read_input_tokens":57680,"cache_creation_input_tokens":4412});
        if let Some(thinking) = thinking {
            usage["output_tokens_details"] = json!({"thinking_tokens":thinking});
        }
        assistant(Some("m1"), Some("req_1"), "claude-fable-5", usage)
    };
    log.parse(&line(9, None));
    log.parse(&line(9, None));
    log.parse(&line(448, Some(295)));
    assert_eq!(log.usage.output + log.usage.reasoning, 448);
    assert_eq!(log.usage.total(), 2 + 448 + 57680 + 4412);
    // A first line that reported more than the final non-thinking share
    // still counts the response's output once.
    let mut log = Log::new("s1.jsonl".into(), "claude");
    log.parse(&line(300, None));
    log.parse(&line(448, Some(295)));
    assert_eq!((log.usage.output, log.usage.reasoning), (153, 295));
}

#[test]
fn a_response_without_a_message_id_counts_once_by_request_or_by_line() {
    let mut log = Log::new("s1.jsonl".into(), "claude");
    let usage = json!({"input_tokens":10,"output_tokens":3});
    log.parse(&assistant(
        None,
        Some("req_1"),
        "claude-fable-5",
        usage.clone(),
    ));
    log.parse(&assistant(
        None,
        Some("req_1"),
        "claude-fable-5",
        usage.clone(),
    ));
    assert_eq!(log.usage.total(), 13, "lines of one request count once");
    log.meter_line_start = 900;
    log.parse(&assistant(None, None, "claude-fable-5", usage.clone()));
    log.meter_line_start = 1200;
    log.parse(&assistant(None, None, "claude-fable-5", usage));
    assert_eq!(
        log.usage.total(),
        39,
        "a line with neither id counts by its place in the log"
    );
    let mut keys = log.meter_events.keys().cloned().collect::<Vec<_>>();
    keys.sort();
    let mut expected = ["r:req_1", "o:900", "o:1200"]
        .map(metering::event_key)
        .to_vec();
    expected.sort();
    assert_eq!(keys, expected);
}

#[test]
fn the_session_model_is_the_one_that_wrote_the_most_output() {
    let mut log = Log::new("s1.jsonl".into(), "claude");
    log.parse(&assistant(
        Some("m1"),
        None,
        "claude-opus-5",
        json!({"input_tokens":1,"output_tokens":900}),
    ));
    log.parse(&assistant(
        Some("m2"),
        None,
        "claude-fable-5",
        json!({"input_tokens":1,"output_tokens":100}),
    ));
    log.parse(&assistant(
        Some("m3"),
        None,
        "<synthetic>",
        json!({"input_tokens":1,"output_tokens":5000}),
    ));
    assert_eq!(
        log.model, "claude-opus-5",
        "the latest line does not name the session's model; a synthetic line never does"
    );
    let synthetic = log.meter_events.get(&metering::event_key("m:m3")).unwrap();
    assert_eq!(
        synthetic.model, "",
        "a synthetic line's call has no model (Unknown)"
    );
    let mut only = Log::new("s2.jsonl".into(), "claude");
    only.parse(&assistant(
        Some("m1"),
        None,
        "<synthetic>",
        json!({"input_tokens":0,"output_tokens":0}),
    ));
    assert_eq!(only.model, "Unknown");
}

#[test]
fn a_limit_reset_reads_seconds_or_milliseconds() {
    let reset = |at: Value| {
        let mut live = LiveLog::default();
        live.claude(&json!({"type":"user","timestamp":"2026-10-21T08:00:00Z","message":{"role":"user","content":"go"}}));
        live.claude(&json!({"type":"assistant","timestamp":"2026-10-21T08:00:05Z","isApiErrorMessage":true,"error":"rate_limit","quotaLimits":{"resetsAt":at},"message":{"role":"assistant","model":"<synthetic>","content":[]}}));
        live.turns.back().unwrap().limited_until
    };
    assert_eq!(reset(json!(1_792_000_000)), Some(1_792_000_000_000));
    assert_eq!(reset(json!(1_792_000_000_000_i64)), Some(1_792_000_000_000));
}

/// A message Agent HUD's plugin steered into a turn is logged in the plugin's
/// name, as the person's words or an agent's: both show as said to the agent.
#[test]
fn words_a_plugin_put_into_a_running_turn_show_as_those_typed_into_it() {
    for origin in [
        json!({"kind":"plugin","name":"agent-hud","asUser":true}),
        json!({"kind":"plugin","name":"agent-hud"}),
    ] {
        let line = json!({"type":"attachment","uuid":"q1","timestamp":"2026-12-13T06:37:48Z","renderedRole":"system",
            "attachment":{"type":"queued_command","prompt":"use v2","commandMode":"prompt","origin":origin,"sentAs":"system"}});
        let said = (ITEMS.read)(&line, 0);
        assert_eq!(said.len(), 1, "{said:?}");
        assert!(said[0].is_prompt);
        assert_eq!(said[0].role, items::LineRole::User);
        assert_eq!(said[0].text.as_deref(), Some("use v2"));
    }
    let taken = json!({"type":"queue-operation","operation":"remove","timestamp":"2026-12-13T06:38:00Z","content":"use v2","reason":"absorbed_mid_turn"});
    assert!((ITEMS.read)(&taken, 0).is_empty(), "told once");
}

#[test]
fn words_typed_into_a_running_turn_show_with_or_without_a_picture() {
    let line = |prompt: Value| json!({"type":"attachment","uuid":"q1","timestamp":"2026-12-04T10:56:52Z","attachment":{"type":"queued_command","prompt":prompt,"origin":{"kind":"human"}}});
    let picture =
        json!({"type":"image","source":{"type":"base64","media_type":"image/webp","data":"UklG"}});
    for prompt in [
        json!("these are his settings"),
        json!([picture, {"type":"text","text":"these are his settings"}]),
    ] {
        let said = (ITEMS.read)(&line(prompt), 0);
        assert_eq!(said.len(), 1, "{said:?}");
        assert!(said[0].is_prompt);
        assert_eq!(said[0].role, items::LineRole::User);
        assert_eq!(said[0].text.as_deref(), Some("these are his settings"));
    }
    assert!(
        (ITEMS.read)(&line(json!([picture])), 0).is_empty(),
        "a picture alone has no words to show"
    );
}

#[test]
fn a_narration_is_an_item_of_the_agents_text() {
    use base64::Engine;
    let message = |kind: &str| {
        let inner = [&[0x42, kind.len() as u8][..], kind.as_bytes()].concat();
        let middle = [&[0x0a, inner.len() as u8][..], &inner].concat();
        [&[0x12, middle.len() as u8][..], &middle].concat()
    };
    let signature =
        |kind: &str| base64::engine::general_purpose::STANDARD_NO_PAD.encode(message(kind));
    let line = |kind: &str, words: &str| json!({"type":"assistant","uuid":"a1","timestamp":"2026-10-25T14:48:37Z","message":{"role":"assistant","id":"m1","content":[{"type":"thinking","thinking":words,"signature":signature(kind)}]}});
    let said = (ITEMS.read)(
        &line("narration", "I've pulled up the last seven turns."),
        0,
    );
    assert_eq!(said.len(), 1, "{said:?}");
    assert_eq!(said[0].role, items::LineRole::Assistant);
    assert_eq!(said[0].kind, items::LineKind::Text);
    assert_eq!(
        said[0].text.as_deref(),
        Some("I've pulled up the last seven turns.")
    );
    assert!(
        (ITEMS.read)(&line("thinking", "private reasoning"), 0).is_empty(),
        "reasoning is no text"
    );
}

#[test]
fn a_narration_is_the_agents_words_not_its_thinking() {
    use base64::Engine;
    // field 2 { field 1 { field 8 "narration" } }
    let message = |kind: &str| {
        let inner = [&[0x42, kind.len() as u8][..], kind.as_bytes()].concat();
        let middle = [&[0x0a, inner.len() as u8][..], &inner].concat();
        [&[0x12, middle.len() as u8][..], &middle].concat()
    };
    let signature =
        |kind: &str| base64::engine::general_purpose::STANDARD_NO_PAD.encode(message(kind));
    assert_eq!(
        signature_kind(&signature("narration")).as_deref(),
        Some("narration")
    );
    assert_eq!(signature_kind("not base64!"), None);
    let mut live = LiveLog::new(Path::new("s1.jsonl"), "claude");
    live.claude(&json!({"type":"user","timestamp":"2026-10-21T08:00:00Z","message":{"role":"user","content":"go"}}));
    live.claude(&json!({"type":"assistant","timestamp":"2026-10-21T08:00:05Z","message":{"role":"assistant","model":"claude-fable-5","id":"m1","content":[{"type":"thinking","thinking":"Reading the build log now.","signature":signature("narration")}]}}));
    assert_eq!(
        live.activity.as_ref().unwrap().line.as_deref(),
        Some("text")
    );
    assert_eq!(
        live.turns.back().unwrap().message.as_deref(),
        Some("Reading the build log now.")
    );
    live.claude(&json!({"type":"assistant","timestamp":"2026-10-21T08:00:06Z","message":{"role":"assistant","model":"claude-fable-5","id":"m2","content":[{"type":"thinking","thinking":"private reasoning","signature":signature("thinking")}]}}));
    assert_eq!(
        live.activity.as_ref().unwrap().line.as_deref(),
        Some("thinking")
    );
    assert_eq!(
        live.turns.back().unwrap().message.as_deref(),
        Some("Reading the build log now.")
    );
}

#[test]
fn the_next_step_box_keeps_the_buttons_the_app_draws() {
    let ask = |actions: Value| {
        let input = json!({"recap":"Done.","ask":"Commit it?","actions":actions});
        claude_desktop_ask("mcp__ccd_turn__wrap_up", &input, "t1", None, 0).map(|ask| {
            ask.options
                .into_iter()
                .map(|option| (option.label, option.message))
                .collect::<Vec<_>>()
        })
    };
    let commit = ("Commit".to_owned(), None);
    // Unknown actions are left out before the first two are taken.
    assert_eq!(
        ask(
            json!([{"action":"commit","label":"Ship"},{"action":"bogus"},{"label":"Run tests","message":"Run the tests"}])
        ),
        Some(vec![
            commit.clone(),
            ("Run tests".into(), Some("Run the tests".into()))
        ]),
    );
    // A session offered as an action takes a place but draws no button.
    assert_eq!(
        ask(json!([{"action":"commit"},{"action":"new_session"},{"label":"Run"}])),
        Some(vec![commit.clone()])
    );
    // A reply that would mention, run a command or hide its words is dropped.
    assert_eq!(
        ask(json!([{"action":"commit"},{"label":"Ping @bob"},{"label":"Go","message":"/deploy"}])),
        Some(vec![commit.clone()]),
    );
    // Control characters and runs of spaces are cleaned from what is shown.
    assert_eq!(
        ask(json!([{"label":"Run\u{0007}   now"}])),
        Some(vec![("Run now".into(), None)]),
    );
    // A box whose first button cannot be drawn shows only when blocked.
    assert_eq!(ask(json!([{"action":"bogus"},{"action":"commit"}])), None);
    let offer = claude_desktop_ask(
        "mcp__ccd_session__start_session",
        &json!({"initiation":"offer","title":"Split the parser","initial_message":"Work on it"}),
        "t2",
        None,
        0,
    )
    .unwrap();
    assert!(
        offer.recap.is_none(),
        "an offer card shows its title and buttons only"
    );
}

#[test]
fn the_desktop_index_only_reads_selected_homes_and_keeps_their_third_party_tabs() {
    let temp = tempfile::tempdir().unwrap();
    let support = temp.path().join("Library/Application Support");
    let cli = "66666666-6666-4666-8666-666666666666";
    write_desktop_tab(
        &support.join("Claude-3p"),
        "claude-code-sessions",
        "local_88888888-8888-4888-8888-888888888888",
        cli,
        false,
        None,
    );
    let mut index = ClaudeDesktopIndex::default();
    index.refresh(&[]);
    assert!(index.targets.is_empty());
    // A custom CLAUDE_CONFIG_DIR can put the projects outside the computer's home.
    index.set_bases(vec![support.join("Claude")]);
    index.refresh(&[]);
    assert!(index.targets.contains_key(cli));
    index.set_bases(vec![]);
    index.refresh(&[]);
    assert!(index.targets.is_empty());
    index.refresh(&[(temp.path().join(".claude/projects"), "claude")]);
    assert!(index.targets.contains_key(cli));
}

#[test]
fn the_desktop_index_also_reads_the_folders_the_platform_names() {
    let temp = tempfile::tempdir().unwrap();
    let base = temp.path().join("AppData/Roaming/Claude");
    let account = base.join("claude-code-sessions/org/acct");
    fs::create_dir_all(&account).unwrap();
    let cli = "66666666-6666-4666-8666-666666666666";
    let tab = "local_88888888-8888-4888-8888-888888888888";
    fs::write(
        account.join(format!("{tab}.json")),
        json!({"sessionId":tab,"cliSessionId":cli,"isArchived":false}).to_string(),
    )
    .unwrap();
    let mut index = ClaudeDesktopIndex::default();
    index.set_bases(vec![base]);
    assert!(index.refresh(&[]));
    assert_eq!(
        index.targets.get(cli),
        Some(&json!({"kind":"claude-desktop","id":tab}))
    );
}

#[test]
fn the_desktop_index_names_the_session_that_started_another() {
    let temp = tempfile::tempdir().unwrap();
    let base = temp.path().join("AppData/Roaming/Claude");
    let account = base.join("claude-code-sessions/org/acct");
    fs::create_dir_all(&account).unwrap();
    let starter = (
        "local_11111111-1111-4111-8111-111111111111",
        "aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaaaa",
    );
    let started = (
        "local_22222222-2222-4222-8222-222222222222",
        "bbbbbbbb-bbbb-4bbb-8bbb-bbbbbbbbbbbb",
    );
    let orphan = (
        "local_33333333-3333-4333-8333-333333333333",
        "cccccccc-cccc-4ccc-8ccc-cccccccccccc",
    );
    let write = |tab: (&str, &str), from: Option<&str>| {
        let mut meta = json!({"sessionId":tab.0,"cliSessionId":tab.1,"isArchived":false});
        if let Some(from) = from {
            meta["spawnedFrom"] = json!({"sessionId":from,"title":"x"});
        }
        fs::write(account.join(format!("{}.json", tab.0)), meta.to_string()).unwrap();
    };
    write(starter, None);
    write(started, Some(starter.0));
    // A side chat (the app's "btw") branches off a session; that session did not start it.
    let aside = (
        "local_55555555-5555-4555-8555-555555555555",
        "dddddddd-dddd-4ddd-8ddd-dddddddddddd",
    );
    fs::write(
        account.join(format!("{}.json", aside.0)),
        json!({"sessionId":aside.0,"cliSessionId":aside.1,"isArchived":false,
            "spawnedFrom":{"sessionId":starter.0,"sideSession":true,"userFork":true,"btw":true}})
        .to_string(),
    )
    .unwrap();
    // A starter the app no longer has a tab for names no one.
    write(orphan, Some("local_44444444-4444-4444-8444-444444444444"));
    let mut index = ClaudeDesktopIndex::default();
    index.set_bases(vec![base]);
    assert!(index.refresh(&[]));
    let above = |id: &str| {
        let above = index.list.named[id].above.as_ref()?;
        Some((above.id.as_str(), above.link))
    };
    assert_eq!(above(started.1), Some((starter.1, Link::Started)));
    assert_eq!(above(aside.1), Some((starter.1, Link::SideChat)));
    assert_eq!(above(orphan.1), None);
    assert_eq!(above(starter.1), None);
}

#[test]
fn project_child_metadata_distinguishes_standalone_invalid_archived_and_cowork_tabs() {
    let temp = tempfile::tempdir().unwrap();
    let base = temp.path().join("AppData/Roaming/Claude");
    let standalone = "66666666-6666-4666-8666-666666666661";
    let valid = "66666666-6666-4666-8666-666666666662";
    let invalid = "66666666-6666-4666-8666-666666666663";
    let missing = "66666666-6666-4666-8666-666666666664";
    let archived = "66666666-6666-4666-8666-666666666665";
    let cowork = "66666666-6666-4666-8666-666666666666";
    write_desktop_tab(
        &base,
        "claude-code-sessions",
        "local_88888888-8888-4888-8888-888888888881",
        standalone,
        false,
        None,
    );
    write_desktop_tab(
        &base,
        "claude-code-sessions",
        "local_88888888-8888-4888-8888-888888888882",
        valid,
        false,
        Some(json!({"projectThreadChild":true,"ccrSessionId":"cse_synthetic01"})),
    );
    write_desktop_tab(
        &base,
        "claude-code-sessions",
        "local_88888888-8888-4888-8888-888888888883",
        invalid,
        false,
        Some(json!({"projectThreadChild":true,"ccrSessionId":"local_synthetic01"})),
    );
    write_desktop_tab(
        &base,
        "claude-code-sessions",
        "local_88888888-8888-4888-8888-888888888884",
        missing,
        false,
        Some(json!({"projectThreadChild":true})),
    );
    write_desktop_tab(
        &base,
        "claude-code-sessions",
        "local_88888888-8888-4888-8888-888888888885",
        archived,
        true,
        Some(json!({"projectThreadChild":true,"ccrSessionId":"cse_synthetic02"})),
    );
    write_desktop_tab(
        &base,
        "local-agent-mode-sessions",
        "local_88888888-8888-4888-8888-888888888886",
        cowork,
        false,
        Some(json!({"projectThreadChild":true,"ccrSessionId":"cse_synthetic03"})),
    );

    let mut index = ClaudeDesktopIndex::default();
    index.set_bases(vec![base]);
    assert!(index.refresh(&[]));
    assert!(!index.project_workers.contains_key(standalone));
    assert_eq!(
        index.project_workers.get(valid),
        Some(&ClaudeDesktopProjectWorker::Identified {
            ccr_session_id: "cse_synthetic01".into()
        })
    );
    assert_eq!(
        index.project_workers.get(invalid),
        Some(&ClaudeDesktopProjectWorker::Unknown)
    );
    assert_eq!(
        index.project_workers.get(missing),
        Some(&ClaudeDesktopProjectWorker::Unknown)
    );
    assert!(!index.project_workers.contains_key(archived));
    assert_eq!(
        index.list.named[archived].there,
        There::Archived(None),
        "an archived tab, with no time"
    );
    assert!(!index.project_workers.contains_key(cowork));
}

#[test]
fn conflicting_active_project_child_records_are_unknown() {
    let temp = tempfile::tempdir().unwrap();
    let base = temp.path().join("AppData/Roaming/Claude");
    let cli = "66666666-6666-4666-8666-666666666677";
    write_desktop_tab(
        &base,
        "claude-code-sessions",
        "local_88888888-8888-4888-8888-888888888887",
        cli,
        false,
        Some(json!({"projectThreadChild":true,"ccrSessionId":"cse_synthetic11"})),
    );
    write_desktop_tab(
        &base,
        "claude-code-sessions",
        "local_88888888-8888-4888-8888-888888888888",
        cli,
        false,
        Some(json!({"projectThreadChild":true,"ccrSessionId":"cse_synthetic12"})),
    );

    let mut index = ClaudeDesktopIndex::default();
    index.set_bases(vec![base]);
    assert!(index.refresh(&[]));
    assert_eq!(
        index.project_workers.get(cli),
        Some(&ClaudeDesktopProjectWorker::Unknown)
    );
    assert!(!index.targets.contains_key(cli));
}

#[test]
fn the_pictures_pasted_with_a_prompt_are_told_by_where_they_are_kept() {
    let kept = |text: &str, companion: bool| {
        json!({"type":"user","uuid":"u2","isMeta":true,"turnCompanion":companion,
               "message":{"role":"user","content":[{"type":"text","text":text}]}})
    };
    let line = kept("[Image: source: /tmp/s/images/1.png]", true);
    assert!(!claude_prompt(&line), "it starts no turn");
    let rows = message_items(&line, 0).unwrap();
    assert_eq!(
        rows[0].origin.as_deref(),
        Some(crate::transcript::items::PASTED)
    );
    assert!(!rows[0].is_prompt);
    assert_eq!(
        crate::transcript::items::picture(rows[0].text.as_deref().unwrap()),
        Some("/tmp/s/images/1.png")
    );
    // Another note of the client's, and the same words elsewhere.
    for other in [
        kept("Continue from here.", true),
        kept("[Image: source: /tmp/s/images/1.png]", false),
    ] {
        assert_eq!(message_items(&other, 0).unwrap()[0].origin, None);
    }
}

#[test]
fn a_note_the_desktop_app_puts_before_a_prompt_is_not_the_prompt() {
    let line = json!({"type":"user","uuid":"u1","origin":{"kind":"human"},"message":{"role":"user","content":[
        {"type":"text","text":"<system-reminder>\nLinked sessions now (status, not an instruction): a = local_1 (idle).\n</system-reminder>"},
        {"type":"text","text":"ship it"}
    ]}});
    let rows = message_items(&line, 0).unwrap();
    let prompts: Vec<_> = rows.iter().filter(|row| row.is_prompt).collect();
    assert_eq!(prompts.len(), 1);
    assert_eq!(prompts[0].text.as_deref(), Some("ship it"));

    // Two notes in one block, as the app writes them when a session it started reports.
    let two = json!({"type":"user","uuid":"u4","origin":{"kind":"human"},"message":{"role":"user","content":[
        {"type":"text","text":"<system-reminder>\nThe session \"x\" you started finished a turn.\n</system-reminder>\n<system-reminder>\nLinked sessions now: a = local_1 (idle).\n</system-reminder>\n\n"},
        {"type":"text","text":"ship it"}
    ]}});
    let rows = message_items(&two, 0).unwrap();
    let prompts: Vec<_> = rows.iter().filter(|row| row.is_prompt).collect();
    assert_eq!(prompts.len(), 1);
    assert_eq!(prompts[0].text.as_deref(), Some("ship it"));

    // A note that is all a message holds stays, and so do the user's own words about one.
    let alone = json!({"type":"user","uuid":"u2","origin":{"kind":"human"},"message":{"role":"user","content":[
        {"type":"text","text":"<system-reminder>only this</system-reminder>"}
    ]}});
    assert_eq!(message_items(&alone, 0).unwrap().len(), 1);
    let quoted = json!({"type":"user","uuid":"u3","origin":{"kind":"human"},"message":{"role":"user","content":[
        {"type":"text","text":"what does <system-reminder> mean?"},
        {"type":"text","text":"and this"}
    ]}});
    assert_eq!(message_items(&quoted, 0).unwrap().len(), 2);
}

#[test]
fn a_box_the_app_drew_itself_asks_what_a_wrap_up_call_would() {
    let after = "8b0db660-aaaa-4aaa-8aaa-aaaaaaaaaaaa";
    let content = json!({"afterUuid":after,"recap":"Checked the clip.","ask":"Keep that moment?",
                         "actions":[{"label":"Cut it"},{"label":"Keep it"}]});
    let boxed = |content: &Value| ClaudeAnswerBox {
        after: after.into(),
        content: content.clone(),
    };
    let ask = boxed(&content).ask(7).unwrap();
    // No call asks it: the answer it stands under names it.
    assert_eq!(ask.id, format!("answer-box:{after}"));
    assert_eq!(ask.kind, "next_step");
    assert_eq!(ask.question, "Keep that moment?");
    assert_eq!(ask.recap.as_deref(), Some("Checked the clip."));
    assert_eq!(
        ask.options
            .iter()
            .map(|option| (option.label.as_str(), option.message.as_deref()))
            .collect::<Vec<_>>(),
        [("Cut it", None), ("Keep it", None)]
    );
    assert_eq!((ask.at, ask.offset), (7, None));
    // The same buttons as the call's: an app action has the app's own words.
    let commit = json!({"ask":"Commit it?","actions":[{"action":"commit"},{"label":"Not yet"}]});
    let ask = boxed(&commit).ask(0).unwrap();
    assert_eq!(ask.recap, None);
    assert_eq!(
        ask.options
            .iter()
            .map(|option| option.label.as_str())
            .collect::<Vec<_>>(),
        ["Commit", "Not yet"]
    );
    // A box that only recaps the turn, or draws no button, asks nothing.
    assert!(boxed(&json!({"recap":"Done."})).ask(0).is_none());
    assert!(boxed(&json!({"recap":"Done.","ask":"Go on?"}))
        .ask(0)
        .is_none());
}

#[test]
fn the_answer_a_turn_ended_with_is_named_until_something_follows_it() {
    let mut live = LiveLog::new(Path::new("s1.jsonl"), "claude");
    let said = |uuid: &str, at: &str, stop: &str, content: Value| {
        json!({"type":"assistant","uuid":uuid,"timestamp":at,
               "message":{"role":"assistant","model":"claude-opus-5-5","id":format!("m-{uuid}"),
                          "stop_reason":stop,"content":content}})
    };
    live.ingest("claude", &json!({"type":"user","uuid":"u1","timestamp":"2026-12-04T19:00:00Z","message":{"role":"user","content":"Check the clip"}}));
    assert_eq!(live.answer_uuid, None);
    live.ingest(
        "claude",
        &said(
            "a1",
            "2026-12-04T19:00:05Z",
            "tool_use",
            json!([{"type":"tool_use","id":"t1","name":"Bash","input":{}}]),
        ),
    );
    live.ingest("claude", &json!({"type":"user","uuid":"r1","timestamp":"2026-12-04T19:00:06Z","message":{"role":"user","content":[{"type":"tool_result","tool_use_id":"t1","content":"ok"}]}}));
    assert_eq!(live.answer_uuid, None);
    live.ingest(
        "claude",
        &said(
            "a2",
            "2026-12-04T19:00:32Z",
            "end_turn",
            json!([{"type":"text","text":"One moment needs your call.\n\nKeep that moment?"}]),
        ),
    );
    assert_eq!(live.answer_uuid.as_deref(), Some("a2"));
    // What the turn's end writes after the answer leaves it standing.
    live.ingest("claude", &json!({"type":"system","subtype":"stop_hook_summary","uuid":"h1","timestamp":"2026-12-04T19:00:33Z"}));
    assert_eq!(live.answer_uuid.as_deref(), Some("a2"));
    // A checkpoint keeps it, so the box still has its answer after a restart.
    let kept: LiveLog = serde_json::from_value(serde_json::to_value(&live).unwrap()).unwrap();
    assert_eq!(kept.answer_uuid.as_deref(), Some("a2"));
    // The next prompt is its answer: the box no longer stands.
    live.ingest("claude", &json!({"type":"user","uuid":"u2","timestamp":"2026-12-04T19:15:03Z","message":{"role":"user","content":"Cut it"}}));
    assert_eq!(live.answer_uuid, None);
    // So does the agent going on with no prompt between.
    live.ingest(
        "claude",
        &said(
            "a3",
            "2026-12-04T19:15:20Z",
            "end_turn",
            json!([{"type":"text","text":"Done."}]),
        ),
    );
    assert_eq!(live.answer_uuid.as_deref(), Some("a3"));
    live.ingest(
        "claude",
        &said(
            "a4",
            "2026-12-04T19:15:40Z",
            "tool_use",
            json!([{"type":"tool_use","id":"t2","name":"Bash","input":{}}]),
        ),
    );
    assert_eq!(live.answer_uuid, None);
}

#[test]
fn the_desktop_index_keeps_the_box_the_app_drew_under_an_answer() {
    let temp = tempfile::tempdir().unwrap();
    let base = temp.path().join("AppData/Roaming/Claude");
    let account = base.join("claude-code-sessions/org/acct");
    fs::create_dir_all(&account).unwrap();
    let asking = (
        "local_11111111-1111-4111-8111-111111111111",
        "aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaaaa",
    );
    let recapping = (
        "local_22222222-2222-4222-8222-222222222222",
        "bbbbbbbb-bbbb-4bbb-8bbb-bbbbbbbbbbbb",
    );
    let archived = (
        "local_33333333-3333-4333-8333-333333333333",
        "cccccccc-cccc-4ccc-8ccc-cccccccccccc",
    );
    let answer = "8b0db660-dddd-4ddd-8ddd-dddddddddddd";
    let write = |tab: (&str, &str), is_archived: bool, answer_box: Option<Value>| {
        let mut meta = json!({"sessionId":tab.0,"cliSessionId":tab.1,"isArchived":is_archived});
        if let Some(answer_box) = answer_box {
            meta["answerBox"] = answer_box;
        }
        fs::write(account.join(format!("{}.json", tab.0)), meta.to_string()).unwrap();
    };
    let asked = json!({"afterUuid":answer,"recap":"Checked the clip.","ask":"Keep that moment?",
                       "actions":[{"label":"Cut it"},{"label":"Keep it"}]});
    write(asking, false, Some(asked.clone()));
    // A box that only recaps the turn has nothing to answer.
    write(
        recapping,
        false,
        Some(json!({"afterUuid":answer,"recap":"Explained it."})),
    );
    write(archived, true, Some(asked.clone()));
    let mut index = ClaudeDesktopIndex::default();
    index.set_bases(vec![base]);
    assert!(index.refresh(&[]));
    let kept = &index.answer_boxes[asking.1];
    assert_eq!(kept.after, answer);
    assert_eq!(kept.content, asked);
    assert!(!index.answer_boxes.contains_key(recapping.1));
    assert!(!index.answer_boxes.contains_key(archived.1));
    // The app takes the box away once it is answered: that alone is a change.
    write(asking, false, None);
    assert!(index.refresh(&[]));
    assert!(!index.answer_boxes.contains_key(asking.1));
}

#[test]
fn the_desktop_index_keeps_when_each_tab_was_last_in_front_apart_from_its_changes() {
    let temp = tempfile::tempdir().unwrap();
    let base = temp.path().join("AppData/Roaming/Claude");
    let account = base.join("claude-code-sessions/org/acct");
    fs::create_dir_all(&account).unwrap();
    let one = (
        "local_11111111-1111-4111-8111-111111111111",
        "aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaaaa",
    );
    let archived = (
        "local_22222222-2222-4222-8222-222222222222",
        "bbbbbbbb-bbbb-4bbb-8bbb-bbbbbbbbbbbb",
    );
    let twice = "cccccccc-cccc-4ccc-8ccc-cccccccccccc";
    let write = |stem: &str, cli: &str, is_archived: bool, at: i64| {
        let meta = json!({"sessionId":stem,"cliSessionId":cli,"isArchived":is_archived,"lastFocusedAt":at});
        fs::write(account.join(format!("{stem}.json")), meta.to_string()).unwrap();
    };
    write(one.0, one.1, false, 1_000);
    write(archived.0, archived.1, true, 2_000);
    // One session open in two tabs has no one time.
    write(
        "local_33333333-3333-4333-8333-333333333333",
        twice,
        false,
        3_000,
    );
    write(
        "local_44444444-4444-4444-8444-444444444444",
        twice,
        false,
        4_000,
    );
    let mut index = ClaudeDesktopIndex::default();
    index.set_bases(vec![base]);
    assert!(index.refresh(&[]));
    assert_eq!(index.focused.get(one.1), Some(&1_000));
    assert!(!index.focused.contains_key(archived.1));
    assert!(!index.focused.contains_key(twice));
    // Bringing a tab to the front changes no list.
    write(one.0, one.1, false, 15_000);
    assert!(!index.refresh(&[]));
    assert_eq!(index.focused.get(one.1), Some(&15_000));
}
