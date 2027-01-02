//! The commit the sender's folder was at, in the sender label (#105).
use super::*;

/// `name` called by Claude Code session CLAUDE, with `extra` added to the
/// params as the host adds them.
fn call_with(world: &mut World, name: &str, arguments: Value, extra: Value) -> Value {
    let query = world.transcripts.query();
    let host = Host {
        snapshot: &world.snapshot,
        query: &query,
        conversations: None,
    };
    let mut params = json!({"name":name,"arguments":arguments,"caller":{"client":"claude","sessionId":CLAUDE,"turnId":null}});
    for (key, value) in extra.as_object().unwrap() {
        params[key] = value.clone();
    }
    world
        .messaging
        .call(&params, &host, 1_792_600_000_000)
        .unwrap()
}

fn sender_label(world: &World) -> String {
    let words = world.codex.0.lock().unwrap().last().unwrap().text.clone();
    words
        .lines()
        .find(|line| line.starts_with("[Agent HUD · "))
        .unwrap()
        .to_owned()
}

#[test]
fn the_sender_label_ends_with_the_commit_and_says_when_files_had_changed() {
    let mut world = World::on();
    let sent = call_with(
        &mut world,
        "send_message",
        json!({"to":CODEX,"text":"The review of the parser"}),
        json!({"senderCommit":{"head":"882cfc85","dirty":true}}),
    );
    assert_queued(&sent);
    let line = sender_label(&world);
    assert!(
        line.ends_with(" · at commit 882cfc85, with uncommitted changes]"),
        "{line}"
    );
    call_with(
        &mut world,
        "send_message",
        json!({"to":CODEX,"text":"And the lexer"}),
        json!({"senderCommit":{"head":"882cfc85","dirty":false}}),
    );
    assert!(sender_label(&world).ends_with(" · at commit 882cfc85]"));
    // A sender whose folder is no repository: the line says nothing of it.
    call_with(
        &mut world,
        "send_message",
        json!({"to":CODEX,"text":"And the docs"}),
        json!({}),
    );
    assert!(!sender_label(&world).contains("commit"));
}

#[test]
fn only_the_host_names_the_commit_and_only_for_a_call_that_sends() {
    let world = World::on();
    let params = json!({"name":"send_message","arguments":{"to":CODEX,"text":"Hi"},
        "caller":{"client":"claude","sessionId":CLAUDE,"turnId":null},
        "senderCommit":{"head":"deadbeef","dirty":false}});
    // The test project is no repository: one the relay sent is dropped.
    assert!(with_sender_commit(&params, &world.snapshot)
        .get("senderCommit")
        .is_none());
    let listing = json!({"name":"list_sessions","arguments":{},"caller":params["caller"]});
    assert_eq!(with_sender_commit(&listing, &world.snapshot), listing);
}
