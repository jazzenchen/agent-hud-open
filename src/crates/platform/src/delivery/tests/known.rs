//! The receipt files as `known_receipts` keeps them: read again once they
//! change, gone once they are removed.
use super::*;

fn receipt(state: DeliveryState, at_ms: u64) -> Receipt {
    Receipt {
        provider: Provider::Claude,
        session_id: SESSION.into(),
        thread_id: None,
        request_id: REQUEST.into(),
        client_request_id: format!("agent-hud:{REQUEST}"),
        turn_id: None,
        channel: None,
        owner_client_id: None,
        state,
        at_ms,
        reason: None,
    }
}

#[test]
fn a_receipt_file_is_read_again_once_it_changed_and_forgotten_once_gone() {
    let fixture = Fixture::new();
    let service = fixture.service(Provider::Claude);
    let now = millis(SystemTime::now());
    let file = fixture
        .paths()
        .receipts
        .join(format!("{}.json", "a".repeat(64)));
    let write = |state, reason: Option<&str>| {
        let mut receipt = receipt(state, now);
        receipt.reason = reason.map(str::to_owned);
        let attempt = Attempt {
            trace: None,
            fingerprint: "f".into(),
            receipt,
            settled: false,
        };
        write_attempt(&file, &attempt, false).unwrap();
    };
    write(DeliveryState::Waiting, None);
    let states = |service: &LocalClients| {
        service
            .known_receipts()
            .unwrap()
            .into_iter()
            .map(|r| r.state)
            .collect::<Vec<_>>()
    };
    assert_eq!(states(&service), [DeliveryState::Waiting]);
    assert_eq!(states(&service), [DeliveryState::Waiting], "kept as read");
    // Changed on disk (another length): read again.
    write(DeliveryState::Started, Some("taken by the plugin"));
    assert_eq!(states(&service), [DeliveryState::Started]);
    fs::remove_file(&file).unwrap();
    assert!(states(&service).is_empty());
}
