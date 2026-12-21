//! Opt-in against dedicated, idle test conversations only. HUD_QA_FILES
//! contains step1.txt ... step6.txt, with distinct non-sensitive markers.
use super::*;
use std::time::Instant;

fn until<T>(mut read: impl FnMut() -> Option<T>) -> T {
    let start = Instant::now();
    loop {
        if let Some(value) = read() {
            return value;
        }
        assert!(
            start.elapsed() < Duration::from_secs(120),
            "live control deadline"
        );
        std::thread::sleep(Duration::from_millis(60));
    }
}

// Wait for actual progress, even when model latency varies. Only read
// the transcript explicitly supplied for this dedicated test session.
fn steps(path: &std::path::Path, claude: bool) -> usize {
    let bytes = if claude {
        std::fs::read(path).unwrap()
    } else {
        std::process::Command::new("zstd")
            .arg("-dc")
            .arg(path)
            .output()
            .unwrap()
            .stdout
    };
    bytes
        .split(|b| *b == b'\n')
        .filter_map(|line| serde_json::from_slice::<serde_json::Value>(line).ok())
        .filter(|entry| {
            if claude {
                entry["type"] == "user"
                    && entry["message"]["content"]
                        .as_array()
                        .is_some_and(|items| items.iter().any(|item| item["type"] == "tool_result"))
            } else {
                entry["type"] == "step/start" && entry["data"]["step"] == 2
            }
        })
        .count()
}

#[test]
#[ignore = "requires a dedicated trusted Claude session or a live Harness QA session and model quota"]
fn live_multistep_controls() {
    let id = std::env::var("HUD_QA_SESSION").unwrap();
    let folder = PathBuf::from(std::env::var("HUD_QA_FILES").unwrap())
        .canonicalize()
        .unwrap();
    assert!(folder.join("step6.txt").is_file());
    let home = PathBuf::from(std::env::var("HOME").unwrap());
    let claude = !id.starts_with("deepseek:");
    let log = PathBuf::from(std::env::var("HUD_QA_LOG").unwrap());
    assert!(log.is_file());
    let provider = if claude {
        Provider::Claude
    } else {
        Provider::DeepSeek
    };
    let fixture = Fixture::new();
    let starts_fixture = fixtures::StartFixture::new();
    let mut config = starts_fixture.config();
    config.claude_config = home.join(".claude");
    config.claude_executable = Some(home.join(".local/bin/claude"));
    config.home = home;
    let clients = Arc::new(
        LocalClients::new(
            fixture.paths(),
            vec![SessionTarget {
                session_id: id.clone(),
                ..target(provider)
            }],
        )
        .unwrap()
        .with_deepseek_channel(std::env::var_os("HUD_QA_HARNESS").map(PathBuf::from)),
    );
    let starts = SessionStarts::new(config, starts_fixture.receipts()).unwrap();
    let drivers = Arc::new(SessionDrivers::new(&clients, &starts));
    clients.take_over_with(&drivers);
    if claude {
        let taken = drivers.take(provider, &SessionRef::new(&id));
        assert!(
            matches!(
                taken.1,
                Some(Takeover {
                    hold: Hold::Ours,
                    ..
                })
            ),
            "{taken:?}"
        );
    }
    let current = || {
        if claude {
            clients.managed_claude_turn(&id)
        } else {
            clients.deepseek_turn(&id)
        }
    };
    let send = |operation, turn: Option<String>, text: String| {
        let receipt = clients
            .send(SendRequest {
                session_id: id.clone(),
                request_id: uuid::Uuid::new_v4().to_string(),
                form: PromptForm::Own,
                operation,
                expected_turn_id: turn,
                text,
                ..request(provider)
            })
            .unwrap();
        println!(
            "{operation:?}: {:?} {:?} {:?} {:?}",
            receipt.channel, receipt.state, receipt.turn_id, receipt.reason
        );
        receipt
    };
    let idle = || until(|| current().is_none().then_some(()));
    assert!(current().is_none());
    for op in [Operation::Steer, Operation::Interrupt] {
        let before = steps(&log, claude);
        let prompt=format!("HUD QA {op:?}. Only use the file reader. Read {}/step1.txt through step6.txt in six separate sequential tool calls. Print each marker before reading the next file. No other tools, no edits.",folder.display());
        send(Operation::Automatic, None, prompt);
        let turn = until(current);
        println!("live {turn}");
        if claude {
            assert!(drivers.release(provider, &id).is_err());
        }
        until(|| {
            assert_eq!(current().as_ref(), Some(&turn), "ended before a tool step");
            std::thread::sleep(Duration::from_millis(180));
            (steps(&log, claude) > before).then_some(())
        });
        assert_eq!(current().as_ref(), Some(&turn));
        let receipt = send(
            op,
            Some(turn.clone()),
            if op == Operation::Steer {
                "Correction: skip remaining reads and reply only HUD-STEER-OK.".into()
            } else {
                String::new()
            },
        );
        assert_eq!(receipt.turn_id.as_ref(), Some(&turn));
        assert_eq!(
            receipt.state,
            if op == Operation::Steer {
                DeliveryState::Steered
            } else {
                DeliveryState::Interrupted
            }
        );
        idle();
    }
    send(
        Operation::Automatic,
        None,
        "No tools. Reply only HUD-RESUME-OK.".into(),
    );
    until(current);
    idle();
    if claude {
        drivers.release(provider, &id).unwrap();
        assert_eq!(drivers.takeover(provider, &id).unwrap().hold, Hold::Free);
    }
}
