//! What a stop hook hands over, and what it holds back in a turn Agent HUD's
//! ACP helper runs, from its own entry point: the processes above it, its
//! environment and its home are made up.
use super::completion::claim_prompt;
use super::entry::{handle_around, Around};
use super::{handed_event, note_turn, now_ms, record_event, standing};
use crate::claude_plugin::{ClaudeChannel, PromptState};
use crate::delivery::{hook_session_key, Provider};
use crate::os::ProcessAncestor;
use agent_hud_agents::acp::standing::{Event, Hook, Prompted, Runner};
use agent_hud_agents::HookEvent;
use serde_json::{json, Value};
use std::{
    collections::HashMap,
    env::consts::EXE_SUFFIX,
    path::{Path, PathBuf},
    time::{Duration, SystemTime},
};

pub(super) const KIMI: (&str, &str) = ("kimi", "kimi:session_1:main");
pub(super) const KEY: &str = "kimi--session_1";

/// The helper of this copy of Agent HUD, or another's, as this system names
/// its programs.
pub(super) fn helper(folder: &str) -> String {
    format!("{folder}/agent-hud-acp{EXE_SUFFIX}")
}

/// A computer of its own: Agent HUD's data and an empty home.
pub(super) struct Computer {
    root: tempfile::TempDir,
}

impl Computer {
    pub fn new() -> Self {
        let root = tempfile::tempdir().unwrap();
        std::fs::create_dir(root.path().join("home")).unwrap(); // plain directory
        Self { root }
    }
    pub fn data(&self) -> PathBuf {
        self.root.path().join("data")
    }
    pub(super) fn channel(&self) -> ClaudeChannel {
        ClaudeChannel::new(self.data().join("hook-channel"))
    }
    /// Leaves messages of these words for the session `key`, oldest first;
    /// each one's id is its words.
    pub fn leave(&self, key: &str, messages: &[&str]) {
        for (later, text) in messages.iter().enumerate() {
            let sent = SystemTime::now() - Duration::from_secs((messages.len() - later) as u64);
            self.channel().leave(key, text, text, true, sent).unwrap();
        }
    }
    pub fn state(&self, id: &str) -> PromptState {
        let state = self.channel().state(KEY, id, SystemTime::now()).unwrap();
        state.unwrap().0
    }
    /// Runs `source`'s completion hook for `payload`, with programs of these
    /// paths above it, nearest first, and returns what it answers.
    pub fn completion(&self, source: &str, payload: Value, above: &[&str]) -> Value {
        let parents = || {
            let parent = |path: &&str| ProcessAncestor {
                pid: Some(std::process::id()),
                executable: path.into(),
                arguments: vec!["renamed".into()],
                bundle: None,
            };
            above.iter().map(parent).collect()
        };
        let around = Around {
            env: HashMap::new(),
            home: Some(self.root.path().join("home")),
            parents: &parents,
        };
        let arguments = ["agent-hud", "--completion-hook", source].map(str::to_owned);
        let (input, mut output) = (payload.to_string(), Vec::new());
        let data = self.data();
        assert_eq!(
            handle_around(&arguments, &data, input.as_bytes(), &mut output, around),
            0
        );
        serde_json::from_slice(&output).unwrap()
    }
    /// The words Kimi's stop hook hands over, with these programs above it.
    pub fn stop(&self, above: &[&str]) -> Option<String> {
        let payload = json!({"hook_event_name":"Stop","session_id":"session_1","cwd":"/w","stop_hook_active":false});
        let reply = self.completion(KIMI.0, payload, above);
        let words = &reply["hookSpecificOutput"]["permissionDecisionReason"];
        words.as_str().map(str::to_owned)
    }
    /// The completions the inbox keeps, oldest first.
    pub(super) fn completions(&self) -> Vec<HookEvent> {
        let records = std::fs::read_dir(self.data().join("hooks/inbox")).unwrap();
        let mut completions = records
            .flatten()
            .filter_map(|entry| std::fs::read(entry.path()).ok())
            .filter_map(|bytes| serde_json::from_slice::<HookEvent>(&bytes).ok())
            .filter(|event| event.kind == "completion")
            .collect::<Vec<_>>();
        completions.sort_by_key(|event| event.at_ms);
        completions
    }
}

/// Notes a turn of the session's that `runner` ran, as its stop hook does.
fn ran(data: &Path, runner: Option<Runner>) {
    let turn = Event::Ended(Hook {
        id: None,
        runner,
        process: None,
    });
    note_turn(data, KIMI, turn, now_ms()).unwrap();
}

/// Whether the session is proven, its latest prompt logged at `at`.
pub(super) fn proven_at(data: &Path, at: i64) -> bool {
    standing(data, KIMI).proven(&Prompted {
        at: Some(at),
        desktop_at: None,
    })
}

/// The same, its latest prompt as old as can be.
fn proven(data: &Path) -> bool {
    proven_at(data, 1)
}

/// Wherever the helper is above the hook, and whoever its rule says ran it,
/// the message is left as it was, the hook notes what it always does, and
/// the first stop outside the helper takes it, once.
#[test]
fn a_stop_in_a_turn_the_helper_runs_holds_the_message_back() {
    let (own, other) = (helper("/Agent HUD/Resources"), helper("/other/Resources"));
    // As Linux names it once an update replaced it.
    let replaced = format!("{own} (deleted)");
    let kimi = "/me/.kimi-code/bin/kimi";
    for (above, what) in [
        (vec![kimi, &*own], "right above kimi"),
        (vec!["/bin/sh", kimi, &*own, "/Agent HUD"], "past a shell"),
        (vec![kimi, "/bin/node", "/bin/zsh", &*own], "further up"),
        (
            vec![kimi, "/bin/zsh", "/bin/a", kimi, &*own],
            "a kimi in its turn",
        ),
        (
            vec!["/me/npm/bin/node", &*own],
            "no kimi: nobody is known to run it",
        ),
        (vec![kimi, &*other], "another copy's"),
        (vec![kimi, &*replaced], "replaced while it runs"),
        (vec![&*own], "alone"),
    ] {
        let computer = Computer::new();
        let data = computer.data();
        computer.leave(KEY, &["First", "Second"]);
        let chain = data.join("hook-channel/chains/kimi--session_1.json");
        std::fs::create_dir_all(chain.parent().unwrap()).unwrap(); // plain directory
        std::fs::write(&chain, r#"{"count":1,"at":1,"source":"kimi"}"#).unwrap();
        let before = std::fs::read(&chain).unwrap();
        ran(&data, Some(Runner::Cli));
        assert!(proven(&data));

        assert_eq!(computer.stop(&above), None, "{what}");
        for id in ["First", "Second"] {
            assert_eq!(computer.state(id), PromptState::Waiting, "{what}");
        }
        assert_eq!(std::fs::read(&chain).unwrap(), before, "{what}");
        let kept = computer.completions().len();
        assert_eq!(kept, 1, "{what}: the turn's end is kept");
        assert!(!proven(&data), "{what}: and that nobody is known to run it");

        assert_eq!(computer.stop(&[kimi]).as_deref(), Some("First"), "{what}");
        assert_eq!(computer.state("Second"), PromptState::Waiting, "{what}");
        assert_eq!(computer.stop(&above), None, "{what}");
        assert_eq!(computer.stop(&[kimi]).as_deref(), Some("Second"), "{what}");
        assert_eq!(computer.stop(&[kimi]), None, "{what}");
    }
}

/// The command line, the desktop app, one nobody knows and one whose
/// processes cannot be read take a message as they always did, whoever the
/// session was proven to be; so does one below a program that is only named
/// like the helper.
#[test]
fn a_stop_outside_the_helper_hands_a_message_over_whoever_has_the_session() {
    let kimi = "/me/.kimi-code/bin/kimi";
    let like = |name: &str| format!("/Resources/{name}");
    let named = [
        like("agent-hud-acp2"),
        like("my-agent-hud-acp"),
        like("agent-hud-acp.old"),
        like("agent-hud-acpd"),
        like("AGENT-HUD-ACP"),
        like("agent-hud"),
        like("agent-hud-mcp"),
        format!("{}/kimi", helper("/Resources")),
        format!("{}.bak", helper("/Resources")),
        // Another system's name for it.
        like(match EXE_SUFFIX {
            "" => "agent-hud-acp.exe",
            _ => "agent-hud-acp",
        }),
    ];
    let mut callers = vec![
        vec![],
        vec![kimi, "/bin/zsh", "/Terminal"],
        vec!["/Applications/Kimi Code.app/Contents/MacOS/Kimi Code"],
        vec!["/me/npm/bin/node"],
    ];
    callers.extend(named.iter().map(|name| vec![kimi, &**name]));
    for above in callers {
        for runner in [Some(Runner::Cli), Some(Runner::Other), None] {
            let computer = Computer::new();
            ran(&computer.data(), runner);
            computer.leave(KEY, &["First", "Second"]);
            let what = format!("{above:?} {runner:?}");
            assert_eq!(computer.stop(&above).as_deref(), Some("First"), "{what}");
            assert_eq!(computer.stop(&above).as_deref(), Some("Second"), "{what}");
            assert_eq!(computer.stop(&above), None, "{what}");
        }
    }
}

/// A completion of `source`'s session as its hook reports it, with `data`
/// besides.
pub(super) fn completion(source: &str, session: &str, data: Value) -> HookEvent {
    let mut event = HookEvent {
        source: source.into(),
        session_id: session.into(),
        at_ms: now_ms(),
        kind: "completion".into(),
        data: json!({"turnId":"t-1","stopHookActive":false}),
    };
    let fields = event.data.as_object_mut().unwrap();
    fields.extend(data.as_object().unwrap().clone());
    event
}

/// Only a mark that says the helper is not above the hook lets a message go
/// to a client with an ACP definition. It is read as the app reads an event
/// a hook handed it, from its JSON, which both the Unix and the Windows
/// server do with `handed_event`.
#[test]
fn a_client_driven_over_acp_takes_nothing_without_a_mark_that_clears_it() {
    let mark = |value: Value| json!({ "underAcpHelper": value });
    for (data, takes) in [
        (json!({}), false),
        (mark(json!(true)), false),
        (mark(Value::Null), false),
        (mark(json!("false")), false),
        (mark(json!(0)), false),
        (mark(json!({})), false),
        (mark(json!([false])), false),
        (mark(json!(false)), true),
    ] {
        let computer = Computer::new();
        computer.leave(KEY, &["First"]);
        let event = completion(KIMI.0, KIMI.1, data.clone());
        let handed = json!({"transcript_path":null,"event":event}).to_string();
        let handed = serde_json::from_str::<Value>(&handed).unwrap();
        let event = handed_event(KIMI.0, &handed).unwrap();
        let claimed = claim_prompt(&computer.data(), &event);
        assert_eq!(claimed.is_some(), takes, "{data}");
        let waits = computer.state("First") == PromptState::Waiting;
        assert_eq!(waits, !takes, "{data}");
    }
}

/// A client with no ACP definition never needs the mark, has none put on its
/// events, and takes a message whatever is above its hook.
#[test]
fn no_other_client_needs_the_mark_or_is_held_back() {
    for (source, session) in [
        ("cursor", "cursor:c1"),
        ("trae", "trae:c1"),
        ("trae-cn", "trae-cn:c1"),
        ("workbuddy", "workbuddy:c1"),
        ("codebuddy", "codebuddy:c1"),
        ("zcode", "zcode:c1"),
        ("qoder", "qoder:c1"),
        ("qoder-cn", "qoder-cn:c1"),
        ("qoder-work", "qoder-work:c1"),
    ] {
        let key = hook_session_key(Provider::parse(source).unwrap(), session).unwrap();
        for data in [json!({}), json!({"underAcpHelper":true})] {
            let computer = Computer::new();
            computer.leave(&key, &["First"]);
            let event = completion(source, session, data);
            assert!(
                claim_prompt(&computer.data(), &event).is_some(),
                "{source} {:?}",
                event.data
            );
        }
        let computer = Computer::new();
        computer.leave(&key, &["First"]);
        let payload = json!({"session_id":"c1","conversation_id":"c1","generation_id":"g1","status":"completed","cwd":"/w","workspace_roots":["/w"],
            "hook_event_name":if source == "cursor" { "stop" } else { "Stop" }});
        let own = helper("/Resources");
        let reply = computer.completion(source, payload, &["/bin/client", &own]);
        assert!(reply.to_string().contains("First"), "{source}: {reply}");
        let records = std::fs::read_dir(computer.data().join("hooks/inbox")).unwrap();
        for entry in records.flatten() {
            let record = std::fs::read_to_string(entry.path()).unwrap_or_default();
            for own in ["underAcpHelper", "stopId", "standing"] {
                assert!(!record.contains(own), "{source}: {record}");
            }
        }
    }
}

/// What is put on an event before it is kept is kept with it: the mark, and
/// an id of every run of the hook, whatever the time.
#[test]
fn a_kept_stop_says_what_is_above_its_hook_and_has_an_id_of_its_own() {
    let own = helper("/Resources");
    let mut ids = std::collections::HashSet::new();
    for (above, expected) in [
        (vec!["/bin/kimi", &*own], true),
        (vec!["/bin/kimi"], false),
        (vec![], false),
    ] {
        let computer = Computer::new();
        assert_eq!(computer.stop(&above), None);
        let kept = computer.completions().pop().unwrap();
        assert_eq!(kept.data["underAcpHelper"], expected);
        assert!(ids.insert(kept.data["stopId"].as_str().unwrap().to_owned()));
    }
}

/// From the hook itself, with a real claim: the message begins a turn no
/// hook runs for, and the session is still the command line's after it.
/// What proved the turn is its first hook; its last proves nothing itself,
/// but the same process ran it, which nothing tells on Windows.
#[test]
fn a_message_handed_over_leaves_the_session_the_command_lines() {
    let Some(process) = crate::os::process_stamp(std::process::id()) else {
        return;
    };
    let computer = Computer::new();
    let (data, kimi) = (computer.data(), "/me/.kimi-code/bin/kimi");
    let begins = || {
        let begun = Event::Began(Hook {
            id: None,
            runner: Some(Runner::Cli),
            process: Some(process.clone()),
        });
        note_turn(&data, KIMI, begun, now_ms()).unwrap();
    };
    for message in [Some("First"), Some("Second"), None] {
        begins();
        computer.leave(KEY, message.as_slice());
        assert_eq!(computer.stop(&[kimi]).as_deref(), message);
        let stop = computer.completions().pop().unwrap().at_ms;
        assert!(proven_at(&data, stop), "{message:?}");
        // Only a message's prompt follows its stop, and that at once.
        let notified = stop + 300;
        assert_eq!(proven_at(&data, notified), message.is_some());
        assert_eq!(proven_at(&data, stop + 5_000), message.is_some());
        assert!(!proven_at(&data, stop + 5_001));
        let marked = Prompted {
            at: Some(notified),
            desktop_at: Some(notified),
        };
        assert!(!standing(&data, KIMI).proven(&marked));
        std::thread::sleep(Duration::from_millis(2));
    }
    // Another client's stop hands over as ever, and proves nothing.
    for runner in [Some(Runner::Other), None] {
        ran(&data, runner);
        computer.leave(KEY, &[if runner.is_some() { "Third" } else { "Fourth" }]);
        assert!(computer.stop(&[kimi]).is_some());
        assert!(!proven(&data), "{runner:?}");
    }
}

/// The steps by which a hand-over could hide a prompt nothing saw. The
/// command line is proven; another client's turn follows, its prompt not
/// marked and neither of its hooks noted; `claim` has the message claimed at
/// its stop; and the session must be as unproven as before.
pub(super) fn hides_no_prompt(claim: impl FnOnce(&Computer, &HookEvent) -> Option<Value>) {
    let computer = Computer::new();
    let (data, now) = (computer.data(), now_ms());
    let (cli, unseen) = (now - 60_000, now - 30_000);
    let proof = Event::Ended(Hook {
        id: Some("the command line's".into()),
        runner: Some(Runner::Cli),
        process: None,
    });
    note_turn(&data, KIMI, proof, cli).unwrap();
    assert!(proven_at(&data, cli) && !proven_at(&data, unseen));
    computer.leave(KEY, &["First"]);
    let stop = completion(
        KIMI.0,
        KIMI.1,
        json!({"underAcpHelper":false,"stopId":"another's"}),
    );
    let before = standing(&data, KIMI);
    let reply = claim(&computer, &stop).unwrap();
    assert!(reply.to_string().contains("First"), "{reply}");
    assert_eq!(computer.state("First"), PromptState::Started);
    for prompt in [unseen, stop.at_ms, stop.at_ms + 300] {
        assert!(!proven_at(&data, prompt));
    }
    assert_eq!(standing(&data, KIMI), before);
}

/// In the hook's own process, where the turn's end was not noted and then
/// its event could be kept.
#[test]
fn a_hook_that_noted_no_stop_hides_no_prompt_with_its_hand_over() {
    hides_no_prompt(|computer, stop| {
        record_event(&computer.data(), stop).unwrap();
        claim_prompt(&computer.data(), stop)
    });
}

/// What both the Unix and the Windows server do with an event a hook handed
/// over: the app keeps it, claims for it and notes no turn of its.
#[test]
fn an_app_that_noted_no_stop_hides_no_prompt_with_its_hand_over() {
    hides_no_prompt(|computer, stop| {
        let handed = json!({"transcript_path":null,"event":stop}).to_string();
        let handed = serde_json::from_str::<Value>(&handed).unwrap();
        let event = handed_event(KIMI.0, &handed).unwrap();
        record_event(&computer.data(), &event).unwrap();
        claim_prompt(&computer.data(), &event)
    });
}
