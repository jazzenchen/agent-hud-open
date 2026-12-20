use super::asks::{self, Kind};
use super::*;
use crate::claude_plugin::{PromptState, Refusal, TakenBack};
use crate::hud_tools::{Client, Places};
use agent_hud_core::requests::Requests;
use serde_json::json;
use std::{
    collections::HashMap,
    sync::Arc,
    time::{Instant, SystemTime},
};

fn places(root: &Path) -> Places {
    let dsh = root.join("dsh");
    fs::create_dir_all(&dsh).unwrap(); // plain directory: Harness's own home
    Places::new(
        &root.join("home"),
        &HashMap::from([("DSH_HOME".to_owned(), dsh.to_string_lossy().into_owned())]),
    )
}

fn patch_text(places: &Places) -> Option<String> {
    fs::read_to_string(places.deepseek.join("cordis.patch.yml")).ok()
}

#[test]
fn a_moved_folder_gives_the_row_a_new_id() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path().join("root");
    let places = places(&root);
    let earlier = root.join("app.agenthud.next");
    let current = root.join("app.agenthud.mac");
    let file = |data: &Path| data.join("deepseek-plugin").join(file_name());
    let channel = |data: &Path| data.join("deepseek-channel");
    set_row(&places, Some((&file(&earlier), &channel(&earlier)))).unwrap();
    let id = |places: &Places| {
        patch::items(&patch_text(places).unwrap()).unwrap()[0]["insert"][0]["id"].clone()
    };
    let before = id(&places);
    assert!(!installed_as(&places, &file(&current), &channel(&current)));
    assert!(set_row(&places, Some((&file(&current), &channel(&current)))).unwrap());
    assert_ne!(id(&places), before);
    assert!(installed(&places) && installed_as(&places, &file(&current), &channel(&current)));
}

#[test]
fn the_row_is_added_and_removed_beside_hud_tools() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path().join("root");
    let places = places(&root);
    let data = root.join("Library/Agent HUD");
    let file = &data.join("deepseek-plugin/agent-hud-x.mjs");
    let channel = &data.join("deepseek-channel");
    assert!(!installed(&places));

    assert!(set_row(&places, Some((file, channel))).unwrap());
    assert!(installed(&places) && installed_as(&places, file, channel));
    assert!(
        !set_row(&places, Some((file, channel))).unwrap(),
        "nothing changes twice"
    );
    let items = patch::items(&patch_text(&places).unwrap()).unwrap();
    let row = &items[0]["insert"][0];
    assert_eq!(row["id"], row_id(channel));
    assert_eq!(row["name"], file.to_string_lossy().as_ref());
    assert_eq!(row["config"]["channel"], channel.to_string_lossy().as_ref());

    // HUD tools' block joins it; each comes out on its own.
    Client::DeepSeek
        .set_server(
            &places,
            Some(&root.join("Applications/Agent HUD.app/Contents/MacOS/Agent HUD")),
        )
        .unwrap();
    assert!(Client::DeepSeek.listed(&places) && installed(&places));
    assert!(set_row(&places, None).unwrap());
    assert!(Client::DeepSeek.listed(&places) && !installed(&places));
    assert!(set_row(&places, Some((file, channel))).unwrap());
    Client::DeepSeek.set_server(&places, None).unwrap();
    assert!(!Client::DeepSeek.listed(&places) && installed(&places));

    // The last block out takes the file Agent HUD made with it.
    assert!(set_row(&places, None).unwrap());
    assert_eq!(patch_text(&places), None);
}

#[test]
fn an_older_version_is_replaced_and_the_users_rows_are_kept() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path().join("root");
    let places = places(&root);
    let user = "# my own\n- insert:\n    - id: mine\n      name: \"@someone/plugin\"\n";
    let old = format!(
        "{user}{start}\n- insert:\n    - id: agent-hud-plugin-000000000000\n      name: \"/old/agent-hud-000000000000.mjs\"\n      config:\n        channel: \"/old/channel\"\n{end}\n",
        start = PLUGIN.start,
        end = PLUGIN.end
    );
    fs::write(places.deepseek.join("cordis.patch.yml"), &old).unwrap();
    assert!(installed(&places));
    let file = &root.join("new/agent-hud.mjs");
    let channel = &root.join("new/channel");
    assert!(!installed_as(&places, file, channel));
    assert!(set_row(&places, Some((file, channel))).unwrap());
    let text = patch_text(&places).unwrap();
    assert!(text.starts_with(user) && !text.contains("/old/"));
    assert!(installed_as(&places, file, channel));
    assert!(set_row(&places, None).unwrap());
    assert_eq!(patch_text(&places).unwrap(), user);
}

#[test]
fn a_plugin_row_agent_hud_did_not_write_is_left_alone() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path().join("root");
    let places = places(&root);
    let file = root.join("a.mjs");
    let channel = root.join("channel");
    let foreign =
        "- insert:\n    - id: agent-hud-plugin-mine\n      name: \"/somewhere/else.mjs\"\n";
    fs::write(places.deepseek.join("cordis.patch.yml"), foreign).unwrap();
    assert!(!installed(&places), "not Agent HUD's row");
    let error = set_row(&places, Some((&file, &channel))).unwrap_err();
    assert!(error.contains("by hand"), "{error}");
    assert!(set_row(&places, None).unwrap_err().contains("by hand"));
    assert_eq!(patch_text(&places).unwrap(), foreign);
    fs::write(places.deepseek.join("cordis.patch.yml"), "mapping: true\n").unwrap();
    assert!(set_row(&places, Some((&file, &channel)))
        .unwrap_err()
        .contains("not a list"));
}

#[test]
fn a_file_of_an_older_version_stays_and_holds_this_one() {
    let temp = tempfile::tempdir().unwrap();
    let channel = DeepSeekChannel::new(temp.path().join("channel"));
    let folder = temp.path().join("plugin");
    // Made as the app makes it: a plain directory from an elevated Windows
    // process belongs to Administrators, and prepare_plugin refuses it.
    crate::os::private_directory(&folder).unwrap();
    fs::write(folder.join("agent-hud-000000000000.mjs"), "old").unwrap();
    fs::write(folder.join("notes.txt"), "kept").unwrap();
    let file = channel.prepare_plugin(&folder).unwrap();
    assert_eq!(file, folder.join(file_name()));
    assert_eq!(fs::read_to_string(&file).unwrap(), SCRIPT);
    // A row copied by hand may still name the older file.
    let older = folder.join("agent-hud-000000000000.mjs");
    update_other_versions(&folder, &file);
    assert_eq!(fs::read_to_string(&older).unwrap(), SCRIPT);
    assert_eq!(
        fs::read_to_string(folder.join("notes.txt")).unwrap(),
        "kept"
    );
    for name in ["sessions", "prompts", "calls", "asks"] {
        assert!(channel.directory().join(name).is_dir(), "{name}");
    }
    assert!(channel.prepare_plugin(Path::new("relative")).is_err());
    remove_plugin(&folder);
    assert!(!file.exists() && !older.exists());
    assert!(folder.join("notes.txt").exists());
}

/// A check-in as the plugin writes it.
fn check_in(channel: &DeepSeekChannel, session: &str) {
    let file = channel
        .directory()
        .join("sessions")
        .join(format!("{session}.json"));
    crate::os::private_directory(file.parent().unwrap()).unwrap();
    fs::write(
        file,
        json!({"at": 1, "host": 4242, "channelVersion": 1}).to_string(),
    )
    .unwrap();
}

const SESSION: &str = "session-11111111-2222-4333-8444-555555555555";

#[test]
fn a_session_names_the_host_that_has_it_open_while_it_checks_in() {
    let temp = tempfile::tempdir().unwrap();
    let channel = DeepSeekChannel::new(temp.path().join("channel"));
    let now = SystemTime::now();
    assert_eq!(channel.host(SESSION, now), None);
    check_in(&channel, SESSION);
    assert_eq!(channel.host(SESSION, now), Some(4242));
    let later = now + crate::claude_plugin::CHECK_IN_LIFETIME + Duration::from_secs(1);
    assert_eq!(channel.host(SESSION, later), None, "stopped checking in");
    let file = channel
        .directory()
        .join("sessions")
        .join(format!("{SESSION}.json"));
    fs::write(&file, json!({"ended": 1, "host": 4242}).to_string()).unwrap();
    assert_eq!(channel.host(SESSION, now), None, "ended");
    fs::write(&file, json!({"at": 1, "host": "4242"}).to_string()).unwrap();
    assert_eq!(channel.host(SESSION, now), None, "not a process id");
    assert_eq!(channel.host("../sessions", now), None);
}

#[test]
fn words_for_a_checked_in_session_wait_in_its_prompts_folder() {
    let temp = tempfile::tempdir().unwrap();
    let channel = DeepSeekChannel::new(temp.path().join("channel"));
    let now = SystemTime::now();
    assert_eq!(channel.hand(SESSION, "hello", now), Err(Refusal::NotLoaded));
    check_in(&channel, SESSION);
    assert!(channel.loaded(now).contains(SESSION));
    let id = channel.hand(SESSION, "hello", now).unwrap();
    let file = channel
        .directory()
        .join("prompts")
        .join(SESSION)
        .join(format!("{id}.json"));
    let left: Value = serde_json::from_slice(&fs::read(&file).unwrap()).unwrap();
    assert_eq!(left["text"], "hello");
    assert_eq!(
        channel.state(SESSION, &id, now).unwrap(),
        Some((PromptState::Waiting, None))
    );
    // The plugin claims it, then the controller accepts it.
    fs::write(&file, json!({"takenAt": 2, "startedAt": 3}).to_string()).unwrap();
    assert_eq!(
        channel.state(SESSION, &id, now).unwrap(),
        Some((PromptState::Started, None))
    );
    let flash = json!({"provider":"deepseek-official","model":"deepseek-flash"});
    channel
        .leave(SESSION, "mine-1", "from a product", Some(&flash), now)
        .unwrap();
    let left: Value = serde_json::from_slice(
        &fs::read(
            channel
                .directory()
                .join(format!("prompts/{SESSION}/mine-1.json")),
        )
        .unwrap(),
    )
    .unwrap();
    assert_eq!(left["model"], flash);
    assert_eq!(
        channel.leave(SESSION, "mine-1", "again", None, now),
        Err(Refusal::IdentityConflict)
    );
    channel.clear().unwrap();
    assert!(channel.loaded(now).is_empty());
}

/// Words that wait in Harness's own queue can still be withdrawn: the
/// plugin takes them out and says so, or says a turn took them (Open #145).
#[test]
fn words_in_harness_queue_are_withdrawn_through_the_plugin() {
    let temp = tempfile::tempdir().unwrap();
    let channel = DeepSeekChannel::new(temp.path().join("channel"));
    let now = SystemTime::now();
    check_in(&channel, SESSION);
    let folder = channel.directory().join("prompts").join(SESSION);
    let queued = |id: &str| {
        channel.leave(SESSION, id, "words", None, now).unwrap();
        let body = json!({"takenAt": 2, "queuedAt": 2, "itemId": format!("item-{id}")});
        fs::write(folder.join(format!("{id}.json")), body.to_string()).unwrap();
    };
    queued("q-1");
    assert_eq!(
        channel.state(SESSION, "q-1", now).unwrap(),
        Some((PromptState::Taken, None)),
        "queued, not started"
    );
    // A withdrawal waits for the plugin's word.
    assert_eq!(
        channel.take_back(SESSION, "q-1", now),
        Ok(TakenBack::NotYet)
    );
    assert!(folder.join("q-1.cancel").exists());
    assert_eq!(
        channel.state(SESSION, "q-1", now).unwrap(),
        Some((PromptState::CancelRequested, None))
    );
    let body = json!({"takenAt": 2, "queuedAt": 2, "itemId": "item-q-1", "cancelledAt": 3});
    fs::write(folder.join("q-1.json"), body.to_string()).unwrap();
    assert_eq!(channel.take_back(SESSION, "q-1", now), Ok(TakenBack::Yes));
    // A turn took the next one first.
    queued("q-2");
    assert_eq!(
        channel.cancel(SESSION, "q-2"),
        Ok(PromptState::CancelRequested)
    );
    let body = json!({"takenAt": 2, "queuedAt": 2, "itemId": "item-q-2", "startedAt": 3});
    fs::write(folder.join("q-2.json"), body.to_string()).unwrap();
    assert_eq!(channel.take_back(SESSION, "q-2", now), Ok(TakenBack::No));
    // A plugin that never answers leaves it unknown, never withdrawn.
    queued("q-3");
    assert_eq!(
        channel.take_back(SESSION, "q-3", now),
        Ok(TakenBack::NotYet)
    );
    let later = now + Duration::from_secs(31);
    assert_eq!(
        channel.take_back(SESSION, "q-3", later),
        Ok(TakenBack::Unknown)
    );
    // Queued words outlast the minute taken words are kept.
    channel.sweep(now + Duration::from_secs(120));
    assert!(folder.join("q-3.json").exists());
    assert!(!folder.join("q-2.json").exists(), "started words go");
}

/// A note as the plugin leaves it while `session` calls `tool`.
fn note(
    channel: &DeepSeekChannel,
    host: u32,
    name: &str,
    tool: &str,
    arguments: Value,
    session: &str,
) -> PathBuf {
    let folder = channel.directory().join("calls").join(host.to_string());
    crate::os::private_directory(&folder).unwrap();
    let file = folder.join(format!("{name}.json"));
    fs::write(
        &file,
        json!({"tool": tool, "arguments": arguments, "sessionId": session, "at": 1}).to_string(),
    )
    .unwrap();
    file
}

#[test]
fn the_caller_is_the_session_whose_note_matches_the_call() {
    let temp = tempfile::tempdir().unwrap();
    let channel = DeepSeekChannel::new(temp.path().join("channel"));
    let now = SystemTime::now();
    let arguments = json!({"to": "codex:abc", "text": "hi", "options": {"a": 1, "b": [true]}});
    assert_eq!(channel.caller(4242, "send_message", &arguments, now), None);
    note(
        &channel,
        4242,
        "n1",
        "send_message",
        arguments.clone(),
        SESSION,
    );
    note(&channel, 4242, "n2", "get_hud", json!({}), "session-other");
    // The same keys in another order are the same arguments.
    let reordered = json!({"options": {"b": [true], "a": 1}, "text": "hi", "to": "codex:abc"});
    assert_eq!(
        channel
            .caller(4242, "send_message", &reordered, now)
            .as_deref(),
        Some(SESSION)
    );
    assert_eq!(
        channel.caller(4242, "send_message", &json!({"to": "x"}), now),
        None
    );
    assert_eq!(
        channel.caller(4243, "send_message", &arguments, now),
        None,
        "another host"
    );
    assert_eq!(
        channel.caller(4242, "get_hud", &json!({}), now).as_deref(),
        Some("session-other")
    );

    // The same call from the same session twice is still that session…
    note(
        &channel,
        4242,
        "n3",
        "send_message",
        arguments.clone(),
        SESSION,
    );
    assert_eq!(
        channel
            .caller(4242, "send_message", &arguments, now)
            .as_deref(),
        Some(SESSION)
    );
    // …but from two sessions at once it could be either.
    note(
        &channel,
        4242,
        "n4",
        "send_message",
        arguments.clone(),
        "session-two",
    );
    assert_eq!(channel.caller(4242, "send_message", &arguments, now), None);

    // A note left by a call that ended long ago no longer counts.
    let later = now + CALL_LIFETIME + Duration::from_secs(1);
    assert_eq!(channel.caller(4242, "get_hud", &json!({}), later), None);
    channel.sweep(later);
    assert!(!channel.directory().join("calls").join("4242").exists());
}

fn question_ask(id: &str) -> Value {
    json!({
        "id": id,
        "kind": "question",
        "sessionId": SESSION,
        "host": 4242,
        "at": 1,
        "questions": [{
            "id": "q1",
            "question": "Which color?",
            "header": "Color",
            "options": [{"label": "Blue", "description": "Calm"}, {"label": "Red"}],
            "multiSelect": false
        }],
        "timed": false
    })
}

fn approval_ask(id: &str) -> Value {
    json!({
        "id": id,
        "kind": "approval",
        "sessionId": SESSION,
        "host": 4242,
        "at": 1,
        "toolName": "bash",
        "callId": "call-7",
        "reason": "escalate sandbox to workspace-write: tidy",
        "displayReason": {"en": "Allow this with workspace-write permissions: tidy", "zh": "允许本次操作使用 workspace-write 权限：tidy"},
        "arguments": "{\"description\":\"Tidy\",\"command\":\"rm -rf build\"}"
    })
}

#[test]
fn asks_become_cards_and_decisions_become_harness_answers() {
    let question = asks::parse("a1", &question_ask("a1")).unwrap();
    assert_eq!(question.session, SESSION);
    assert_eq!(question.view["kind"], "question");
    assert_eq!(question.view["id"], asks::request_id("a1"));
    assert_eq!(question.view["sessionId"], format!("deepseek:{SESSION}"));
    assert_eq!(question.view["questions"][0]["answerKey"], "q1");
    let decision = json!({"kind": "answer", "answers": {"q1": {"selected": ["Red"]}}});
    assert_eq!(
        asks::answer(&question.kind, &decision).unwrap(),
        Some(json!({"answers": [{"id": "q1", "selected": ["Red"]}]}))
    );
    assert_eq!(
        asks::answer(&question.kind, &json!({"kind": "leave"})).unwrap(),
        None
    );
    assert!(asks::answer(&question.kind, &json!({"kind": "allow"})).is_err());

    let approval = asks::parse("a2", &approval_ask("a2")).unwrap();
    assert_eq!(approval.kind, Kind::Approval);
    assert_eq!(approval.view["kind"], "permission");
    assert_eq!(approval.view["toolName"], "bash");
    assert_eq!(approval.view["detail"], "rm -rf build");
    assert_eq!(approval.view["allowsAlways"], false);
    let summary = approval.view["summary"].as_str().unwrap();
    assert!(
        summary.ends_with("tidy") && summary.contains("workspace-write"),
        "{summary}"
    );
    assert_eq!(
        asks::answer(&Kind::Approval, &json!({"kind": "allow"})).unwrap(),
        Some(json!("allowed-once"))
    );
    assert_eq!(
        asks::answer(&Kind::Approval, &json!({"kind": "deny"})).unwrap(),
        Some(json!("rejected"))
    );
    assert_eq!(
        asks::answer(&Kind::Approval, &json!({"kind": "leave"})).unwrap(),
        None
    );
    assert!(asks::answer(&Kind::Approval, &json!({"kind": "always"})).is_err());

    // What the HUD cannot offer stays with Harness's own card.
    let mut plan = question_ask("a3");
    plan["questions"][0]["intent"] = json!({"kind": "plan-review"});
    assert!(asks::parse("a3", &plan).is_none());
    let mut open = question_ask("a4");
    open["questions"][0]["options"] = json!([]);
    assert!(asks::parse("a4", &open).is_none());
    assert!(
        asks::parse("a5", &question_ask("other")).is_none(),
        "the id must match its file"
    );
    let mut bare = approval_ask("a6");
    bare.as_object_mut()
        .unwrap()
        .retain(|key, _| ["id", "kind", "sessionId", "toolName"].contains(&key.as_str()));
    let bare = asks::parse("a6", &bare).unwrap();
    assert_eq!(bare.view["summary"], "bash");
    assert_eq!(bare.view["detail"], Value::Null);
}

fn until(mut check: impl FnMut() -> bool) {
    let end = Instant::now() + Duration::from_secs(5);
    while Instant::now() < end {
        if check() {
            return;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    panic!("timed out");
}

#[test]
fn the_observer_shows_asks_leaves_answers_and_settles_when_they_go() {
    let temp = tempfile::tempdir().unwrap();
    let channel = DeepSeekChannel::new(temp.path().join("channel"));
    let folder = channel.directory().join("asks");
    // The observer writes its watch file only into a channel that is the
    // user's own, so the channel is made the way the app makes it.
    crate::os::private_directory(&folder).unwrap();
    check_in(&channel, SESSION);
    fs::write(folder.join("q1.json"), question_ask("q1").to_string()).unwrap();
    fs::write(folder.join("p1.json"), approval_ask("p1").to_string()).unwrap();
    let requests = Requests::default();
    let observer =
        asks::Observer::start(channel.clone(), requests.clone(), Arc::new(|| {})).unwrap();
    observer.pass();
    let now = crate::hooks::now_ms();
    let ids = |requests: &Requests| {
        let mut ids: Vec<String> = requests
            .views(crate::hooks::now_ms())
            .iter()
            .filter_map(|view| view["id"].as_str().map(str::to_owned))
            .collect();
        ids.sort();
        ids
    };
    assert_eq!(
        ids(&requests),
        [asks::request_id("p1"), asks::request_id("q1")]
    );
    assert!(requests.native_waiting_sessions()["deepseek"].contains(&format!("deepseek:{SESSION}")));
    // The plugin can see the app watches.
    until(|| channel.directory().join("app.json").exists());

    requests
        .answer(&asks::request_id("p1"), &json!({"kind": "deny"}), now)
        .unwrap();
    let answer = folder.join("p1.answer");
    until(|| answer.exists());
    assert_eq!(fs::read_to_string(&answer).unwrap(), "\"rejected\"");

    // The plugin hands it over and removes both files; Harness's own card
    // answered the question, so its file goes too.
    fs::remove_file(&answer).unwrap();
    fs::remove_file(folder.join("p1.json")).unwrap();
    fs::remove_file(folder.join("q1.json")).unwrap();
    observer.pass();
    assert!(ids(&requests).is_empty());
    assert!(requests
        .native_waiting_sessions()
        .get("deepseek")
        .is_none_or(|s| s.is_empty()));

    // An ask from a host that stopped checking in is taken away.
    fs::write(
        folder.join("q2.json"),
        json!({"id": "q2", "kind": "question", "sessionId": "session-gone"}).to_string(),
    )
    .unwrap();
    let old = SystemTime::now() - Duration::from_secs(60);
    fs::File::options()
        .write(true)
        .open(folder.join("q2.json"))
        .unwrap()
        .set_modified(old)
        .unwrap();
    observer.pass();
    assert!(!folder.join("q2.json").exists());
    drop(observer);
    assert!(!channel.directory().join("app.json").exists());
}

/// A host's check-in as the plugin writes it.
fn host_check_in(channel: &DeepSeekChannel, process: u32, desktop: bool) {
    let file = channel
        .directory()
        .join("hosts")
        .join(format!("{process}.json"));
    crate::os::private_directory(file.parent().unwrap()).unwrap();
    fs::write(
        file,
        json!({"at": 1, "desktop": desktop, "channelVersion": 2,
            "models": {"default": {"provider": "deepseek-official", "model": "deepseek-flash"}, "groups": [], "from": process}})
        .to_string(),
    )
    .unwrap();
}

#[test]
fn running_hosts_are_listed_with_the_desktop_apps_first() {
    let temp = tempfile::tempdir().unwrap();
    let channel = DeepSeekChannel::new(temp.path().join("channel"));
    let now = SystemTime::now();
    assert!(!channel.prepared());
    assert!(channel.hosts(now).is_empty());
    host_check_in(&channel, 100, false);
    host_check_in(&channel, 300, true);
    host_check_in(&channel, 200, false);
    assert!(channel.prepared());
    assert_eq!(
        channel.hosts(now),
        vec![
            Host {
                process: 300,
                desktop: true,
                version: 2,
                hud_tools: None,
            },
            Host {
                process: 100,
                desktop: false,
                version: 2,
                hud_tools: None,
            },
            Host {
                process: 200,
                desktop: false,
                version: 2,
                hud_tools: None,
            },
        ]
    );
    // The Desktop app's host lists the models first.
    assert_eq!(channel.catalog(now).unwrap()["from"], 300);
    // A host that stopped checking in is gone.
    assert!(channel
        .hosts(now + crate::claude_plugin::CHECK_IN_LIFETIME + Duration::from_secs(1))
        .is_empty());
}

#[test]
fn a_session_without_agent_huds_tools_is_told_from_its_hosts_record() {
    let temp = tempfile::tempdir().unwrap();
    let channel = DeepSeekChannel::new(temp.path().join("channel"));
    let now = SystemTime::now();
    let host = |process: u32, tools: Value| {
        let file = channel.directory().join(format!("hosts/{process}.json"));
        crate::os::private_directory(file.parent().unwrap()).unwrap();
        let record = json!({"at": 1, "desktop": false, "channelVersion": 8, "hudTools": tools});
        fs::write(file, record.to_string()).unwrap();
    };
    let session = |id: &str, process: u32, tools: Option<bool>| {
        let file = channel.directory().join(format!("sessions/{id}.json"));
        crate::os::private_directory(file.parent().unwrap()).unwrap();
        let mut record = json!({"at": 1, "host": process, "channelVersion": 8});
        if let Some(tools) = tools {
            record["hudTools"] = json!(tools);
        }
        fs::write(file, record.to_string()).unwrap();
    };
    let stale = json!({"state":"off","profile":"desktop","harness":"0.3.0-rc.2",
        "client":{"version":"0.2.2-rc.5","own":true,"peers":["0.2.2-rc.5"]}});
    host(10, stale.clone());
    host(20, json!({"state":"ready"}));
    host(30, json!({"state":"sleeping"}));
    session("session-a", 10, Some(false));
    session("session-b", 20, Some(false));
    session("session-c", 10, None);
    session("session-d", 10, Some(true));
    session("session-e", 30, Some(false));
    // The host's record is read with its check-in.
    let hosts = channel.hosts(now);
    let first = hosts.iter().find(|it| it.process == 10).unwrap();
    let tools = first.hud_tools.as_ref().unwrap();
    assert_eq!(tools.state, super::ToolsState::Off);
    assert_eq!(tools.stale_client().unwrap().client, "0.2.2-rc.5");
    assert_eq!(
        hosts.iter().find(|it| it.process == 30).unwrap().hud_tools,
        None
    );
    assert_eq!(channel.hud_tools("session-a"), Some(false));
    assert_eq!(channel.hud_tools("session-c"), None);
    assert_eq!(channel.hud_tools("../a"), None);
    // Only a session that says it has none, of a host whose entry is cut.
    assert_eq!(
        channel.without_tools("session-a", now).as_ref(),
        Some(tools)
    );
    for other in [
        "session-b",
        "session-c",
        "session-d",
        "session-e",
        "session-x",
    ] {
        assert_eq!(channel.without_tools(other, now), None, "{other}");
    }
    // A host gone quiet tells nothing.
    let later = now + crate::claude_plugin::CHECK_IN_LIFETIME + Duration::from_secs(1);
    assert_eq!(channel.without_tools("session-a", later), None);
}

#[test]
fn a_session_asked_of_a_host_reports_how_it_went() {
    let temp = tempfile::tempdir().unwrap();
    let channel = DeepSeekChannel::new(temp.path().join("channel"));
    let now = SystemTime::now();
    let folder = temp.path().join("project");
    assert_eq!(channel.started(7, "one", now).unwrap(), None);
    assert!(channel
        .ask_start(7, "one", Path::new("project"), "hello", None, now)
        .is_err());
    let pro = json!({"provider":"deepseek-official","model":"deepseek-pro"});
    channel
        .ask_start(7, "one", &folder, "hello", Some(&pro), now)
        .unwrap();
    assert_eq!(
        channel.ask_start(7, "one", &folder, "again", None, now),
        Err(Refusal::IdentityConflict)
    );
    let file = channel.directory().join("starts/7/one.json");
    let asked: Value = serde_json::from_slice(&fs::read(&file).unwrap()).unwrap();
    assert_eq!(asked["cwd"], json!(folder));
    assert_eq!(asked["model"], pro);
    assert_eq!(asked["text"], "hello");
    let waiting = Started {
        session: None,
        queued: false,
        refused: None,
        expired: false,
    };
    assert_eq!(
        channel.started(7, "one", now).unwrap(),
        Some(waiting.clone())
    );
    // Nobody took it before it ran out.
    assert_eq!(
        channel.started(7, "one", now + START_LIFETIME).unwrap(),
        Some(Started {
            expired: true,
            ..waiting.clone()
        })
    );
    // The plugin claims it, creates the session, then queues the message.
    fs::write(
        &file,
        json!({"takenAt": 2, "sessionId": SESSION}).to_string(),
    )
    .unwrap();
    assert_eq!(
        channel.started(7, "one", now + START_LIFETIME).unwrap(),
        Some(Started {
            session: Some(SESSION.into()),
            ..waiting.clone()
        })
    );
    fs::write(
        &file,
        json!({"takenAt": 2, "sessionId": SESSION, "startedAt": 3}).to_string(),
    )
    .unwrap();
    assert!(channel.started(7, "one", now).unwrap().unwrap().queued);
    fs::write(
        &file,
        json!({"takenAt": 2, "refused": "no such folder"}).to_string(),
    )
    .unwrap();
    assert_eq!(
        channel.started(7, "one", now).unwrap(),
        Some(Started {
            refused: Some("no such folder".into()),
            ..waiting
        })
    );
}

#[test]
fn a_harness_is_known_by_its_app_or_by_its_package() {
    let runs = [
        (
            "C:\\Programs\\DSH Desktop\\DSH Desktop.exe",
            "\"C:\\Programs\\DSH Desktop\\DSH Desktop.exe\"",
        ),
        (
            "/Applications/DeepSeek Harness.app/Contents/MacOS/DeepSeek Harness",
            "",
        ),
        (
            "node",
            "node /usr/lib/node_modules/@deepseek-ai/dsh/lib/cli.js web",
        ),
        (
            "C:\\node.exe",
            "node C:\\npm\\node_modules\\@deepseek-ai\\dsh\\lib\\cli.js",
        ),
    ];
    for (executable, command) in runs {
        assert!(is_harness(executable, command), "{executable} {command}");
    }
    assert!(!is_harness("node", "node server.js"));
    assert!(!is_harness("", ""));
    assert!(!is_harness(
        "Agent HUD",
        "Agent HUD --mcp --client=deepseek"
    ));
}
