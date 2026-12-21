//! Opt-in real ACP test. Uses the installed account and a new scratch session.
use super::*;
use crate::acp::{Helper, Launch};
use agent_hud_agents::antigravity::routes::AGY;
use std::process::{Command, Stdio};

struct Native;
impl Launch for Native {
    fn missing(&self) -> Option<String> {
        None
    }
    fn launch(&self) -> std::result::Result<Helper, String> {
        let mut child = Command::new(std::env::var_os("HUD_TEST_ACP").unwrap())
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .map_err(|e| e.to_string())?;
        Ok(Helper {
            orders: Box::new(child.stdin.take().unwrap()),
            events: Box::new(child.stdout.take().unwrap()),
            process: Some(child),
        })
    }
}

#[test]
#[ignore = "requires HUD_TEST_AGY, HUD_TEST_ACP and signed-in Antigravity"]
fn native_antigravity_lifecycle() {
    let f = Fixture::new();
    let a = fixtures::StartFixture::new();
    let exe = PathBuf::from(std::env::var_os("HUD_TEST_AGY").unwrap());
    let mut config = a.config();
    config.antigravity_executable = Some(exe.clone());
    let mut driver_config = config.clone();
    driver_config.home = crate::os::home_dir().unwrap();
    let driver =
        acp::AcpDriver::with_helper(Default::default(), Arc::new(Native), driver_config, exe);
    let access = Access::with_route(Some(&AGY));
    let clients = LocalClients::new(f.paths(), vec![])
        .unwrap()
        .with_acp(Some(driver))
        .with_access(access);
    let mut starts = SessionStarts::new(config, a.receipts())
        .unwrap()
        .with_acp(clients.acp())
        .with_access(access);
    starts.update_offers(&[json!({"id":"antigravity:old","source":"antigravity","cwd":a.home().join("project"),"updatedAt":"2026-12-01T10:00:00Z","parentId":null})]);
    let life = Lifecycle::install(&clients, &a.receipts());
    let provider = Provider::Antigravity;
    let start = StartRequest {
        provider,
        text: "Reply only HUD-LIFE-ONE. Do not use any tools.".into(),
        ..a.request()
    };
    let receipt = starts.start(start.clone()).unwrap();
    assert_eq!(
        receipt.channel,
        Some(agent_hud_agents::brand::Means::Acp),
        "{receipt:?}"
    );
    let id = receipt.session_id.unwrap();
    clients.update_targets(vec![SessionTarget {
        session_id: id.clone(),
        ..target(provider)
    }]);
    let wait = |first: bool| {
        let began = std::time::Instant::now();
        loop {
            life.maintain(&clients, &starts, |_, _| None);
            let row = if first {
                starts.start_progress(provider, &start.request_id)
            } else {
                clients.send_progress(provider, &id, REQUEST)
            }
            .unwrap();
            if row["endedAtMs"].is_number() {
                assert_eq!(row["state"], "completed", "{row}");
                break;
            }
            assert!(began.elapsed() < Duration::from_secs(90), "{row}");
            std::thread::sleep(Duration::from_millis(400));
        }
    };
    wait(true);
    let msg = SendRequest {
        session_id: id.clone(),
        text: "Reply only HUD-LIFE-TWO. Do not use any tools.".into(),
        ..request(provider)
    };
    let idle = SendRequest {
        operation: Operation::Steer,
        request_id: "idle-steer".into(),
        ..msg.clone()
    };
    assert!(clients
        .send(idle)
        .unwrap()
        .reason
        .unwrap()
        .contains(NO_TURN_TO_STEER));
    assert_eq!(
        clients.send(msg.clone()).unwrap().state,
        DeliveryState::Started
    );
    wait(false);
    assert_eq!(clients.send(msg).unwrap().state, DeliveryState::Started);
    assert!(!clients.acp().unwrap().running(provider, &id));
    clients.stop();
}
