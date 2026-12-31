use super::*;
use crate::{archive::Archive, AgentHudCore, Log, LogHead, SourceRoot};
use agent_hud_agents::naming::surfaces::Surface;
use serde_json::{json, Value};
use std::fs;

const DAY: i64 = 86_400_000;

/// A session's id, told apart by its last digits.
fn id(n: u32) -> String {
    format!("5e55105e-0000-4000-8000-{n:012}")
}

struct Home {
    temp: tempfile::TempDir,
    now: i64,
}

impl Home {
    fn new() -> Self {
        Self {
            temp: tempfile::tempdir().unwrap(),
            now: chrono::Utc::now().timestamp_millis(),
        }
    }

    fn core(&self) -> AgentHudCore {
        let home = self.temp.path();
        let roots = [
            (home.join(".claude/projects"), "claude"),
            (home.join(".codex/sessions"), "codex"),
            (home.join(".codex/archived_sessions"), "codex"),
        ];
        let roots = roots.map(|(path, provider)| SourceRoot { path, provider });
        let mut core = AgentHudCore::new(roots.into(), home.join("app"));
        core.set_claude_desktop_bases(vec![home.join("Claude")]);
        core
    }

    /// One turn of a Claude session, `days` ago, in the desktop app or the
    /// command line; `parent` makes it that session's sub-agent.
    fn claude(&self, n: u32, days: i64, client: &str, parent: Option<u32>) {
        let at = self.now - days * DAY;
        let folder = self.temp.path().join(".claude/projects/p");
        let (file, session, side) = match parent {
            None => (folder.join(format!("{}.jsonl", id(n))), id(n), false),
            Some(parent) => {
                let folder = folder.join(id(parent)).join("subagents");
                (folder.join(format!("agent-{n}.jsonl")), id(parent), true)
            }
        };
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        let line = |kind: &str, at: i64, message: Value| {
            json!({"sessionId":session,"agentId":side.then(|| n.to_string()),"isSidechain":side,
                "type":kind,"uuid":format!("{kind}{n}"),"timestamp":crate::iso(at),
                "entrypoint":client,"cwd":"/w/app","message":message})
            .to_string()
        };
        let text = [
            line(
                "user",
                at,
                json!({"role":"user","content":format!("Task {n}")}),
            ),
            line(
                "assistant",
                at + 1_000,
                json!({"id":format!("m{n}"),"role":"assistant","model":"claude-fable-5","stop_reason":"end_turn",
                    "content":[{"type":"text","text":"Done"}],"usage":{"input_tokens":1,"output_tokens":1}}),
            ),
        ];
        fs::write(file, text.join("\n") + "\n").unwrap();
    }

    /// The desktop app's record of a session: open in a tab, or archived.
    fn tab(&self, n: u32, archived: bool, started_by: Option<u32>) {
        let tab = |n: u32| format!("local_{}", id(n + 1_000));
        let mut meta = json!({"sessionId":tab(n),"cliSessionId":id(n),"isArchived":archived});
        if archived {
            meta["archiveSetAtMs"] = json!(self.now);
        }
        if let Some(by) = started_by {
            meta["spawnedFrom"] = json!({"sessionId":tab(by)});
        }
        let folder = self
            .temp
            .path()
            .join("Claude/claude-code-sessions/org/acct");
        fs::create_dir_all(&folder).unwrap();
        fs::write(folder.join(format!("{}.json", tab(n))), meta.to_string()).unwrap();
    }
}

fn read(core: &mut AgentHudCore, params: Value) -> (Vec<String>, Value) {
    core.request("snapshot", json!({})).unwrap();
    let page = core.request("session_directory", params).unwrap();
    let rows = page["sessions"].as_array().unwrap();
    let ids = rows
        .iter()
        .map(|row| row["id"].as_str().unwrap().to_owned());
    (ids.collect(), page)
}

#[test]
fn desktop_roots_apply_across_clients_before_index_paging() {
    let home = Home::new();
    home.claude(1, 0, "cli", None);
    home.claude(2, 2, "cli", None);
    let file = home
        .temp
        .path()
        .join(format!(".claude/projects/p/{}.jsonl", id(1)));
    let contents = fs::read_to_string(&file)
        .unwrap()
        .replace("/w/app", "/w/app/tmp");
    fs::write(file, contents).unwrap();
    let codex = home.temp.path().join(".codex");
    fs::create_dir_all(&codex).unwrap();
    fs::write(
        codex.join(".codex-global-state.json"),
        json!({"local-projects":{"saved":{"rootPaths":["/w/elsewhere","/w/app/"]}}}).to_string(),
    )
    .unwrap();
    let mut core = home.core();
    let (_, page) = read(&mut core, json!({}));
    assert_eq!(page["sessions"][0]["agentProject"], false);
    assert_eq!(page["sessions"][1]["agentProject"], true);
    let (matches, _) = read(&mut core, json!({"search":"Task","limit":1}));
    assert_eq!(matches, [id(2)]);
    for (prioritize, offset, expected) in [(true, 0, 2), (true, 1, 1), (false, 0, 1)] {
        let page = core
            .request(
                "sessions",
                json!({"scope":"all","agentPrioritized":prioritize,"limit":1,"offset":offset}),
            )
            .unwrap();
        assert_eq!(page["items"][0]["id"], id(expected));
        assert_eq!(page["items"][0]["agentProject"], expected == 2);
    }
}

#[test]
fn claude_3p_tabs_supply_both_listed_and_archived_states() {
    let home = Home::new();
    for n in 1..=2 {
        home.claude(n, 1, "claude-desktop-3p", None);
        home.tab(n, n == 2, None);
    }
    let support = home.temp.path().join("Library/Application Support");
    fs::create_dir_all(&support).unwrap();
    fs::rename(home.temp.path().join("Claude"), support.join("Claude-3p")).unwrap();
    let mut core = home.core();
    let (rows, page) = read(&mut core, json!({}));
    assert_eq!(rows, [id(1)]);
    assert!(page["sessions"][0].get("state").is_none());
    let entry = core.request("session_entry", json!({"id":id(2)})).unwrap();
    assert_eq!(entry["state"], "archived");
}

#[test]
fn every_listed_session_is_there_whatever_its_age() {
    let home = Home::new();
    home.claude(1, 0, "claude-desktop", None);
    home.claude(2, 90, "claude-desktop", None);
    home.claude(3, 60, "claude-desktop", None);
    home.claude(4, 30, "cli", None);
    // Their logs say the app had them; the app's list no longer does.
    home.claude(5, 40, "claude-desktop", None);
    home.claude(6, 1, "claude-desktop", None);
    home.tab(1, false, None);
    home.tab(2, false, None);
    home.tab(3, true, None);
    let mut core = home.core();
    let (all, page) = read(&mut core, json!({}));
    assert_eq!(all, [id(1), id(6), id(4), id(5), id(2)], "the latest first");
    assert_eq!(page["total"], 5);

    // A reader with the last days from elsewhere takes the rest, and hears
    // which sessions the client omits.
    let week = json!({"before":home.now - 7 * DAY});
    let (older, page) = read(&mut core, week);
    assert_eq!(older, [id(4), id(5), id(2)]);
    assert_eq!(page["unlisted"], json!([{"source":"claude","id":id(6)}]));

    // A search finds those the app's list leaves out, and says so; never an
    // archived one.
    let (found, page) = read(&mut core, json!({"search":"task"}));
    assert_eq!(found, [id(1), id(6), id(4), id(5), id(2)]);
    assert_eq!(page["sessions"][1]["state"], "unlisted");
    assert_eq!(page["sessions"][0].get("state"), None);

    // The lists of the last days go on showing it.
    let recent = core.request("sessions", json!({})).unwrap();
    let recent = recent["items"].as_array().unwrap();
    assert!(recent.iter().any(|row| row["id"] == id(6)));
}

#[test]
fn a_page_goes_on_where_the_last_one_ended() {
    let home = Home::new();
    for n in 1..=5 {
        home.claude(n, i64::from(n), "cli", None);
    }
    let mut core = home.core();
    let (first, page) = read(&mut core, json!({"limit":2}));
    assert_eq!(page["nextOffset"], 2);
    let (second, _) = read(&mut core, json!({"limit":2,"offset":2}));
    let (last, page) = read(&mut core, json!({"limit":2,"offset":4}));
    assert_eq!(page["nextOffset"], Value::Null);
    assert_eq!(
        [first, second, last].concat(),
        (1..=5).map(id).collect::<Vec<_>>()
    );
}

#[test]
fn membership_pages_include_recent_roots_and_follow_identity_across_activity() {
    let home = Home::new();
    home.claude(1, 90, "cli", None);
    home.claude(2, 0, "cli", None);
    home.claude(3, 1, "cli", None);
    home.claude(4, 1, "cli", Some(3));
    home.claude(5, 1, "claude-desktop", None);
    home.tab(5, true, None);
    let mut core = home.core();
    let (ordinary, page) = read(&mut core, json!({}));
    assert_eq!(ordinary, [id(2), id(3), id(1)]);
    assert!(page.get("revision").is_none());
    let page = |core: &mut AgentHudCore, offset| {
        core.session_directory(&json!({"membership":true,"limit":2,"offset":offset}))
            .unwrap()
    };
    let first = page(&mut core, 0);
    assert_eq!(first["total"], 3);
    assert_eq!(first["nextOffset"], 2);
    assert_eq!(first["sessions"][0]["id"], id(1));
    assert_eq!(first["sessions"][1]["id"], id(2));
    assert!(first["sessions"][0]["firstAt"].as_i64().unwrap() > 0);
    assert!(first["sessions"][0]["firstAt"].as_i64() <= first["sessions"][0]["at"].as_i64());
    assert!(first["revision"].is_string());

    let path = home
        .temp
        .path()
        .join(format!(".claude/projects/p/{}.jsonl", id(3)));
    let head = core.logs.get_mut(&path).unwrap();
    head.updated = crate::iso(home.now + 10_000).as_str().unwrap().to_owned();
    head.title = "New title".into();
    let last = page(&mut core, 2);
    assert_eq!(last["revision"], first["revision"]);
    assert_eq!(last["offset"], 2);
    assert_eq!(last["sessions"][0]["id"], id(3));
    assert_eq!(last["nextOffset"], Value::Null);

    // The first page still has the same rows, but the membership of a
    // folder on the next page has changed.
    core.logs.get_mut(&path).unwrap().cwd = Some("/w/other".into());
    let changed = page(&mut core, 0);
    assert_eq!(first["sessions"], changed["sessions"]);
    assert_ne!(first["revision"], changed["revision"]);
}

#[test]
fn excerpts_require_visible_roots_and_follow_transcript_stamps_not_membership_changes() {
    let home = Home::new();
    home.claude(1, 90, "cli", None);
    home.claude(2, 90, "claude-desktop", None);
    home.tab(2, true, None);
    home.claude(3, 90, "cli", Some(1));
    let mut core = home.core();
    let (_, ordinary) = read(&mut core, json!({}));
    assert!(ordinary["sessions"][0].get("stamp").is_none());
    let (_, page) = read(&mut core, json!({"membership":true}));
    assert_eq!(page["total"], 1);
    let row = &page["sessions"][0];
    assert!(row["stamp"].is_string());
    let excerpt =
        |core: &mut AgentHudCore, params| core.request("session_excerpt", params).unwrap();
    assert_eq!(
        excerpt(&mut core, row.clone()),
        json!({
            "first":"Task 1", "lastUser":"Task 1", "last":"Done", "role":"assistant", "truncated":false
        })
    );
    let child = core
        .logs
        .values()
        .find(|log| log.live.is_subagent)
        .unwrap()
        .id
        .clone();
    for hidden in [
        json!({"source":"claude","id":id(2)}),
        json!({"source":"claude","id":child}),
        json!({"source":"codex","id":id(1)}),
    ] {
        assert_eq!(excerpt(&mut core, hidden), Value::Null);
    }
    let path = home
        .temp
        .path()
        .join(format!(".claude/projects/p/{}.jsonl", id(1)));
    let mut lines = fs::read_to_string(&path).unwrap();
    let tool = json!([{"type":"tool_result","tool_use_id":"t","content":"irrelevant"}]);
    let rows = std::iter::once(json!("Please verify"))
        .chain(std::iter::repeat_n(tool, 220))
        .chain([json!("[Request interrupted by user]")]);
    for (i, content) in rows.enumerate() {
        let line = json!({"sessionId":id(1),"type":"user","uuid":format!("u{i}"),
                       "timestamp":crate::iso(home.now-90*DAY+1_000),
                       "message":{"role":"user","content":content}});
        lines.push_str(&format!("{line}\n"));
    }
    fs::write(&path, lines).unwrap();
    core.file_changes(None);
    let (_, changed) = read(&mut core, json!({"membership":true}));
    let updated = &changed["sessions"][0];
    assert_eq!(changed["revision"], page["revision"]);
    assert_eq!(updated["at"], row["at"]);
    assert_ne!(updated["stamp"], row["stamp"]);
    assert!(excerpt(&mut core, row.clone()).is_null());
    assert_eq!(
        excerpt(&mut core, updated.clone()),
        json!({
            "first":"Task 1", "lastUser":"Please verify", "last":"Please verify", "role":"user", "truncated":false
        })
    );
    core.request("set_provider", json!({"id":"claude","enabled":false}))
        .unwrap();
    assert!(excerpt(&mut core, updated.clone()).is_null());
}

#[test]
fn excerpts_prefer_the_full_antigravity_transcript_and_bound_unicode_text() {
    let home = Home::new();
    let mut core = home.core();
    let brain = home.temp.path().join(".gemini/antigravity/brain");
    let folder = brain.join(id(1)).join(".system_generated/logs");
    fs::create_dir_all(&folder).unwrap();
    core.provider_roots.push((brain, "antigravity"));
    let write = |file, text: &str| {
        let at = crate::iso(home.now);
        let lines = [
            json!({"step_index":0,"type":"USER_INPUT","source":"SYSTEM","created_at":at,"content":"ignore"}),
            json!({"step_index":1,"type":"USER_INPUT","source":"USER_EXPLICIT","created_at":at,"content":"Explore"}),
            json!({"step_index":2,"type":"PLANNER_RESPONSE","source":"MODEL","created_at":at,"content":text}),
            json!({"step_index":3,"type":"PLANNER_RESPONSE","source":"MODEL","created_at":at,"thinking":"hidden"}),
        ];
        fs::write(
            folder.join(file),
            lines.map(|line| line.to_string()).join("\n") + "\n",
        )
        .unwrap();
    };
    write("transcript.jsonl", "before <truncated 500 bytes> after");
    let (_, compact) = read(&mut core, json!({"membership":true}));
    let request = |core: &mut AgentHudCore, page: &Value| {
        core.request("session_excerpt", page["sessions"][0].clone())
            .unwrap()
    };
    let fallback = request(&mut core, &compact);
    assert_eq!(fallback["last"], "before <truncated 500 bytes> after");
    assert_eq!(fallback["truncated"], true);
    write(
        "transcript_full.jsonl",
        &format!("完整{}结论", "文".repeat(4000)),
    );
    core.file_changes(None);
    let (_, full) = read(&mut core, json!({"membership":true}));
    assert_ne!(
        full["sessions"][0]["stamp"],
        compact["sessions"][0]["stamp"]
    );
    let got = request(&mut core, &full);
    assert_eq!(got["first"], "Explore");
    assert_eq!(got["role"], "assistant");
    assert_eq!(got["truncated"], true);
    let last = got["last"].as_str().unwrap();
    assert!(last.starts_with("完整") && last.ends_with("结论"));
    assert_eq!(last.chars().count(), 768);
}

#[test]
fn membership_waits_for_a_complete_index_including_paused_reads() {
    let home = Home::new();
    home.claude(1, 0, "cli", None);
    let mut core = home.core();
    let page =
        |core: &mut AgentHudCore| core.session_directory(&json!({"membership":true})).unwrap();
    assert!(page(&mut core).is_null());
    core.request("snapshot", json!({})).unwrap();
    assert_eq!(page(&mut core)["total"], 1);
    let mut core = home.core();
    assert!(page(&mut core).is_null(), "even with a ledger at launch");
    assert!(core
        .session_excerpt(&json!({"source":"claude","id":id(1)}))
        .is_err());
    core.request("snapshot", json!({})).unwrap();
    assert_eq!(page(&mut core)["total"], 1);

    let pending = home.temp.path().join("waiting.jsonl");
    core.reads.pending.insert(pending.clone());
    assert!(page(&mut core).is_null());
    core.reads
        .failed
        .failed(&pending, "unread".into(), home.now);
    assert!(!core.indexing());
    assert!(page(&mut core).is_null());
    assert_eq!(core.session_directory(&json!({})).unwrap()["total"], 1);
    core.reads.pending.clear();
    core.indexing_run = Some(crate::data_version::Run::Again);
    assert!(page(&mut core).is_null());
    core.indexing_run = None;
    core.storage_issue = Some("unavailable".into());
    assert!(page(&mut core).is_null());
    core.storage_issue = None;
    core.database = None;
    assert!(page(&mut core).is_null());
}

#[test]
fn a_parent_has_its_children_of_any_age() {
    let home = Home::new();
    home.claude(1, 0, "claude-desktop", None);
    home.tab(1, false, None);
    for (n, days) in [(11, 2), (12, 20), (13, 80)] {
        home.claude(n, days, "claude-desktop", Some(1));
    }
    // Archived with its sub-agents, and one that another session started.
    home.claude(2, 3, "claude-desktop", None);
    home.claude(21, 3, "claude-desktop", Some(2));
    home.tab(2, true, None);
    home.claude(3, 30, "claude-desktop", None);
    home.tab(3, false, Some(1));
    let mut core = home.core();
    let (all, page) = read(&mut core, json!({}));
    assert_eq!(all, [id(1), id(3)], "a child is no row of its own");
    assert_eq!(page["sessions"][0]["children"], 3);
    assert_eq!(page["sessions"][1]["startedBy"], id(1));

    let entry = core
        .request("session_entry", json!({"source":"claude","id":id(1)}))
        .unwrap();
    assert_eq!(entry["state"], "listed");
    assert_eq!(entry["session"]["id"], id(1));
    let children = entry["children"].as_array().unwrap();
    assert_eq!(children.len(), 3, "{children:?}");
    assert!(children.iter().all(|child| child["parentId"] == id(1)));
    let archived = core.request("session_entry", json!({"id":id(2)})).unwrap();
    assert_eq!(archived["state"], "archived");
    assert_eq!(archived["archivedAt"], crate::iso(home.now));
    assert_eq!(archived["can"]["restore"], true, "the app is asked");
    let unknown = core.request("session_entry", json!({"id":"nobody"}));
    assert_eq!(unknown.unwrap(), Value::Null);
}

#[test]
fn a_session_whose_agent_cleared_its_log_stays_while_the_agent_lists_it() {
    let home = Home::new();
    home.claude(1, 40, "claude-desktop", None);
    home.claude(2, 40, "cli", None);
    home.tab(1, false, None);
    let mut core = home.core();
    assert_eq!(read(&mut core, json!({})).0.len(), 2);
    let logs = home.temp.path().join(".claude/projects/p");
    for n in [1, 2] {
        fs::remove_file(logs.join(format!("{}.jsonl", id(n)))).unwrap();
    }
    core.file_changes(None);
    let (left, page) = read(&mut core, json!({}));
    assert_eq!(left, [id(1)], "the command line's went with its log");
    assert_eq!(page["sessions"][0]["text"], "gone");
    let entry = core.request("session_entry", json!({"id":id(1)})).unwrap();
    assert_eq!(entry["text"], "gone");
    assert_eq!(entry["state"], "listed");
}

#[test]
fn one_put_away_here_comes_back_at_the_persons_word() {
    let home = Home::new();
    home.claude(1, 20, "cli", None);
    let mut core = home.core();
    assert_eq!(read(&mut core, json!({})).0, [id(1)]);
    let one = json!({"sessions":[{"source":"claude","id":id(1)}]});
    core.request("archive_sessions", one.clone()).unwrap();
    assert!(read(&mut core, json!({})).0.is_empty());
    assert!(read(&mut core, json!({"search":"task"})).0.is_empty());
    let entry = core.request("session_entry", json!({"id":id(1)})).unwrap();
    assert_eq!(entry["state"], "archived");
    assert_eq!(
        entry["can"],
        json!({"archive":null,"restore":true,"take":false})
    );
    core.request("restore_sessions", one).unwrap();
    assert_eq!(read(&mut core, json!({})).0, [id(1)]);
}

/// A `claude -p` a session of the app ran in its shell names the app as its
/// entry point and is in no list of the app's. Its log says whose it was.
#[test]
fn a_run_from_the_apps_shell_is_listed_under_the_session_that_ran_it() {
    let home = Home::new();
    home.claude(1, 0, "claude-desktop", None);
    home.tab(1, false, None);
    home.claude(2, 1, "claude-desktop", None);
    home.claude(3, 1, "claude-desktop", None);
    let file = |n: u32| {
        let folder = home.temp.path().join(".claude/projects/p");
        folder.join(format!("{}.jsonl", id(n)))
    };
    let from = json!({"type":"derived-from","sessionId":id(2),"sessions":[
        {"type":"claude_code_session","id":id(1),"via":"subprocess"}]});
    let run = fs::read_to_string(file(2)).unwrap();
    let run = run.replacen(
        r#""type":"user""#,
        r#""entrypointInherited":true,"promptSource":"sdk","type":"user""#,
        1,
    );
    assert!(run.contains("entrypointInherited"));
    fs::write(file(2), format!("{from}\n{run}")).unwrap();
    let mut core = home.core();
    let (all, page) = read(&mut core, json!({}));
    assert_eq!(all, [id(1), id(2), id(3)]);
    assert_eq!(page["sessions"][1]["startedBy"], id(1));
    let later = json!({"before":home.now - 5 * DAY});
    let (_, page) = read(&mut core, later);
    assert_eq!(page["unlisted"], json!([{"source":"claude","id":id(3)}]));
    // Its agent took the log away: the run went with it.
    fs::remove_file(file(2)).unwrap();
    core.file_changes(None);
    assert_eq!(read(&mut core, json!({})).0, [id(1), id(3)]);
}

/// Codex lists what a person talks to: its rollouts say on their first line
/// what started them, and one it archived is archived whatever that was.
#[test]
fn codex_exec_runs_keep_their_unlisted_label_in_history() {
    let home = Home::new();
    let rollout = |n: u32, days: i64, source: Value, archived: bool, compressed: bool| {
        let at = home.now - days * DAY;
        let folder = home.temp.path().join(".codex").join(match archived {
            true => "archived_sessions",
            false => "sessions",
        });
        fs::create_dir_all(&folder).unwrap();
        let line = |kind: &str, at: i64, payload: Value| {
            json!({"timestamp":crate::iso(at),"type":kind,"payload":payload}).to_string() + "\n"
        };
        let text = [
            line(
                "session_meta",
                at,
                json!({"id":id(n),"timestamp":crate::iso(at),"cwd":"/w/app",
                "originator":"codex_cli_rs","source":source}),
            ),
            line(
                "event_msg",
                at,
                json!({"type":"task_started","turn_id":"t"}),
            ),
            line(
                "event_msg",
                at,
                json!({"type":"user_message","message":format!("Task {n}")}),
            ),
            line(
                "event_msg",
                at + 1_000,
                json!({"type":"token_count","info":{"last_token_usage":
                {"input_tokens":1,"output_tokens":1,"total_tokens":2}}}),
            ),
            line(
                "event_msg",
                at + 1_000,
                json!({"type":"task_complete","turn_id":"t"}),
            ),
        ]
        .concat();
        let file = folder.join(format!("rollout-2026-01-01T00-00-00-{}.jsonl", id(n)));
        match compressed {
            false => fs::write(file, text).unwrap(),
            true => {
                let bytes = zstd::encode_all(text.as_bytes(), 1).unwrap();
                fs::write(file.with_extension("jsonl.zst"), bytes).unwrap();
            }
        }
    };
    rollout(1, 1, json!("cli"), false, false);
    rollout(2, 2, json!("exec"), false, false);
    rollout(3, 6, json!("exec"), false, false);
    rollout(4, 40, json!("unknown"), false, true);
    rollout(5, 50, json!("vscode"), false, true);
    rollout(6, 60, json!("exec"), true, false);
    let mut core = home.core();
    assert_eq!(
        read(&mut core, json!({})).0,
        [id(1), id(2), id(3), id(4), id(5)]
    );
    let (found, page) = read(&mut core, json!({"search":"task"}));
    assert_eq!(found, [id(1), id(2), id(3), id(4), id(5)]);
    let states = page["sessions"].as_array().unwrap().iter();
    let states = states.map(|row| row["state"].as_str().unwrap_or("listed"));
    assert_eq!(
        states.collect::<Vec<_>>(),
        ["listed", "unlisted", "unlisted", "unlisted", "listed"]
    );
    let entry = core.request("session_entry", json!({"id":id(6)})).unwrap();
    assert_eq!(entry["state"], "archived");
    let entry = core.request("session_entry", json!({"id":id(2)})).unwrap();
    assert_eq!(entry["can"]["archive"], "agent", "Codex archives it too");

    // A reader with the last seven days from elsewhere, and older ones from
    // here, hears of each such run among its own.
    let older = json!({"before":home.now - 5 * DAY,"held":home.now - 8 * DAY});
    let (older, page) = read(&mut core, older);
    assert_eq!(older, [id(3), id(4), id(5)]);
    let named = [2, 3].map(|n| json!({"source":"codex","id":id(n)}));
    assert_eq!(page["unlisted"], json!(named));

    // The lists of the last days show the runs as they did.
    let recent = core.request("sessions", json!({})).unwrap();
    let recent = recent["items"].as_array().unwrap();
    for n in [1, 2, 3] {
        assert!(recent.iter().any(|row| row["id"] == id(n)), "{n}");
    }
}

fn head(source: &'static str, there: There) -> LogHead {
    let mut log = Log::new(format!("/logs/{source}.jsonl").into(), source);
    log.id = format!("{source}:a");
    log.set_there(there);
    LogHead::from_log(&log)
}

#[test]
fn archived_and_deleted_stand_apart_and_neither_is_listed() {
    let heads = [
        head("zcode", There::Deleted),
        head("openclaw", There::Archived(Some(7))),
        head("opencode", There::Listed),
    ];
    let folder = tempfile::tempdir().unwrap();
    let archive = Archive::load(folder.path().join("archived.json"));
    let logs = heads.iter().collect::<Vec<_>>();
    let directory = Directory::new(&logs, &OwnLists::default(), &archive);
    let states = logs.iter().map(|head| directory.state(&head.path));
    assert_eq!(
        states.collect::<Vec<_>>(),
        [State::Deleted, State::Archived(Some(7)), State::Listed]
    );
    let listed = logs.iter().map(|head| directory.lists(head));
    assert_eq!(listed.collect::<Vec<_>>(), [false, false, true]);
    // An older build reads the one word it knows: neither is listed.
    let kept = serde_json::to_value(&heads[0]).unwrap();
    assert_eq!(kept["archived"], true);
    let read = LogHead::decode(&kept.to_string()).unwrap();
    assert_eq!(read.there(), There::Deleted);
}

#[test]
fn what_can_be_done_follows_the_agents_own_word() {
    assert_eq!(
        can("codex", State::Listed, false, "codex"),
        json!({"archive":"agent","restore":false,"take":true})
    );
    assert_eq!(
        can("codex", State::Archived(None), false, "codex")["restore"],
        true
    );
    // Antigravity's app archives its own, and not its command line's.
    for (client, archive, restore) in [
        ("antigravity", "agent", true),
        ("antigravity-cli", "here", false),
        ("antigravity-ide", "here", false),
    ] {
        assert_eq!(
            can("antigravity", State::Listed, false, client),
            json!({"archive":archive,"restore":false,"take":false})
        );
        assert_eq!(
            can("antigravity", State::Archived(None), false, client)["restore"],
            restore
        );
    }
    assert_eq!(
        can("zcode", State::Deleted, false, "zcode"),
        json!({"archive":null,"restore":false,"take":false})
    );
    let processes = agent_hud_agents::claude::processes::ClaudeProcesses::default();
    assert_eq!(opened("codex", "x", &processes), Opened::Ask);
    assert_eq!(opened("claude", "x", &processes), Opened::CannotTell);
    assert_eq!(opened("kimi", "x", &processes), Opened::CannotTell);
    let by = Opened::By(Surface::parse("cli:iterm").unwrap());
    assert_eq!(by.json(), json!({"state":"open","by":"cli:iterm"}));
}

/// The Claude app archives its own sessions alone, and more than the one
/// asked about: what that is stands in its list.
#[test]
fn what_the_app_archives_along_is_known_before() {
    let home = Home::new();
    for n in 1..=7 {
        home.claude(n, 1, "claude-desktop", None);
    }
    home.claude(8, 1, "cli", None);
    home.tab(1, false, None);
    home.tab(2, false, Some(1));
    home.tab(3, false, Some(2));
    home.tab(4, false, Some(1));
    home.tab(5, false, Some(1));
    home.tab(6, true, Some(1));
    let folder = home
        .temp
        .path()
        .join("Claude/claude-code-sessions/org/acct");
    let edit = |n: u32, change: fn(&mut Value)| {
        let file = folder.join(format!("local_{}.json", id(n + 1_000)));
        let mut meta = serde_json::from_slice(&fs::read(&file).unwrap()).unwrap();
        change(&mut meta);
        fs::write(file, meta.to_string()).unwrap();
    };
    // One of its own making, with a worktree; the rest were started from it.
    edit(1, |meta| {
        meta["worktreePath"] = json!("/w/.claude/worktrees/a")
    });
    for n in [2, 3, 4, 5, 6] {
        edit(n, |meta| meta["spawnedFrom"]["sideSession"] = json!(true));
    }
    edit(4, |meta| meta["lineageDetached"] = json!(true));
    edit(5, |meta| meta["isStarred"] = json!(true));
    let mut core = home.core();
    core.request("refresh", json!({})).unwrap();
    let mut entry = |n: u32| {
        core.request("session_entry", json!({"source":"claude","id":id(n)}))
            .unwrap()
    };
    let app = entry(1);
    assert_eq!(app["can"]["archive"], "agent");
    assert_eq!(app["asked"]["listedAs"], format!("local_{}", id(1_001)));
    assert_eq!(
        app["asked"]["below"],
        json!([id(2), id(3), id(4), id(5), id(6)]),
        "none of them is asked to archive it"
    );
    assert_eq!(app["takes"]["worktree"], true);
    let along = app["takes"]["sessions"].as_array().unwrap();
    let along = along
        .iter()
        .map(|one| one["id"].clone())
        .collect::<Vec<_>>();
    assert_eq!(
        along,
        [json!(id(2)), json!(id(3))],
        "not one moved to the top level, pinned or archived already"
    );
    assert_eq!(app["takes"]["sessions"][0]["title"], "Task 2");
    assert_eq!(entry(3)["takes"], Value::Null, "nothing more");
    let archived = entry(6);
    assert_eq!(archived["inClient"], "archived");
    assert_eq!(archived["can"]["restore"], true);
    // The app's own list of the worktrees it made names one too, but not one
    // that works in its starter's checkout.
    let list = json!({"schemaVersion":2,"worktrees":{
        "a":{"name":"a","path":"w/a","leasedBy":format!("local_{}", id(1_004))},
        "b":{"name":"b","path":"w/b","leasedBy":format!("local_{}", id(1_005))},
        "c":{"name":"c","path":"w/c","leasedBy":null}}});
    fs::write(
        home.temp.path().join("Claude/git-worktrees.json"),
        list.to_string(),
    )
    .unwrap();
    edit(5, |meta| {
        meta["spawnedFrom"]["sharedCheckout"] = json!(true)
    });
    core.request("refresh", json!({})).unwrap();
    let mut entry = |n: u32| {
        core.request("session_entry", json!({"source":"claude","id":id(n)}))
            .unwrap()
    };
    assert_eq!(entry(4)["takes"]["worktree"], true);
    assert_eq!(entry(5)["takes"], Value::Null);
    // One the app does not list, and the command line's, are Agent HUD's.
    for n in [7, 8] {
        let here = entry(n);
        assert_eq!(here["can"]["archive"], "here");
        assert_eq!(here["asked"]["listedAs"], Value::Null);
        assert_eq!(here["takes"], Value::Null);
    }
}

#[test]
fn missing_codex_entry_reminds_the_collector_before_reconciliation() {
    let home = Home::new();
    let mut core = home.core();
    core.request("snapshot", json!({})).unwrap();
    let day = chrono::Local::now().format("%Y/%m/%d").to_string();
    let folder = home.temp.path().join(".codex/sessions").join(day);
    fs::create_dir_all(&folder).unwrap();
    let path = folder.join(format!("rollout-2026-01-01T00-00-00-{}.jsonl", id(1)));
    let at = crate::iso(home.now);
    let meta = json!({"type":"session_meta","timestamp":at,"payload":{"id":id(1),"timestamp":at,"cwd":"/w/app","originator":"codex_cli_rs","source":"cli"}});
    let user = json!({"type":"event_msg","timestamp":at,"payload":{"type":"user_message","message":"hello"}});
    fs::write(&path, format!("{meta}\n{user}\n")).unwrap();
    let lookup = json!({"source":"codex","id":id(1)});
    core.request("session_entry", json!({"source":"codex","id":id(2)}))
        .unwrap();
    assert!(!core.has_reminded_reads());
    assert!(core
        .request("session_entry", lookup.clone())
        .unwrap()
        .is_null());
    assert!(core.has_reminded_reads());
    core.request("reminder_snapshot", json!({})).unwrap();
    let entry = core.request("session_entry", lookup).unwrap();
    assert_eq!(entry["session"]["id"], id(1));
}
