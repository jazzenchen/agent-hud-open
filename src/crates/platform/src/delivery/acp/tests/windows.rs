//! A scenario that exists only where its send way does. MiniMax Code's send
//! way is declared for Windows, so away from Windows the dispatch pick finds
//! nothing and every send ends unsupported; only Windows can continue one of
//! its sessions from the local HUD.
use super::super::AcpDriver;
use super::wake::{clients, request};
use crate::acp::fake::{Fake, Offers};
use crate::delivery::fixtures::StartFixture;
use crate::delivery::*;
use agent_hud_core::requests::Requests;
use std::time::SystemTime;

#[test]
fn minimax_code_only_continues_the_existing_session_from_the_local_hud() {
    let fixture = StartFixture::new();
    let fake = Fake::new(Offers::default());
    let provider = Provider::MiniMaxCode;
    let native = "mvs_existing";
    let session = format!("minimax-code:{native}");
    let data = fixture.home().join(".minimax");
    let sqlite = data.join("v2/sqlite");
    std::fs::create_dir_all(&sqlite).unwrap(); // plain directory
    let db = rusqlite::Connection::open(sqlite.join("runtime-state.sqlite")).unwrap();
    db.execute_batch(
        "CREATE TABLE local_runtime_sessions (
                 session_id TEXT PRIMARY KEY, workspace_dir TEXT, parent_session_id TEXT, archived INTEGER);
             CREATE TABLE local_runtime_session_locks (session_id TEXT, expires_at_ms INTEGER);",
    )
    .unwrap();
    let workspace = fixture.home().join("project");
    db.execute(
        "INSERT INTO local_runtime_sessions VALUES (?1, ?2, NULL, 0)",
        [native, workspace.to_str().unwrap()],
    )
    .unwrap();
    drop(db);
    let mut config = fixture.config();
    config
        .environment
        .insert("MINIMAX_DATA_DIR".into(), data.to_str().unwrap().into());
    let acp = AcpDriver::with_helper(
        Requests::default(),
        fake.launcher(),
        config,
        fixture.root.join("bin/mcode"),
    );
    let clients = clients(&fixture, &fake).with_acp(Some(acp));
    clients.update_targets(vec![SessionTarget {
        provider,
        session_id: session.clone(),
        thread_id: None,
        parent_id: None,
    }]);
    assert!(clients.acp_status(provider).unwrap().ready);
    assert!(!clients.wakes_over_acp(provider));
    let send = |id, by, operation| {
        let mut request = request(id, "Continue here");
        request.provider = provider;
        request.session_id = session.clone();
        request.form = PromptForm::Own;
        request.operation = operation;
        clients.send_as(request, Asked { by, agent: None }, SystemTime::now())
    };
    for (id, by, op) in [
        ("agent", By::Agent, Operation::Enqueue),
        ("remote", By::Remote, Operation::Enqueue),
        ("start", By::Here, Operation::Start),
    ] {
        assert!(match send(id, by, op) {
            Ok(receipt) => receipt.state == DeliveryState::Failed,
            Err(_) => true,
        });
    }
    assert!(fake.log().is_empty());
    let receipt = send("manual", By::Here, Operation::Enqueue).unwrap();
    assert_eq!(receipt.session_id, session);
    assert_eq!(receipt.state, DeliveryState::Started);
    assert_eq!(fake.count("prompt mvs_existing Continue here"), 1);
    assert!(!fake.log().iter().any(|line| line.starts_with("new ")));
    clients.stop();
}
