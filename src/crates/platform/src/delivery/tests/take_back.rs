use super::*;
use std::time::Duration;

const LATER: Duration = Duration::from_secs(6);
const HOUR: Duration = Duration::from_secs(3600);

#[test]
fn a_waiting_hook_message_is_taken_back_and_its_receipt_says_so() {
    let fixture = Fixture::new();
    let service = fixture.service(Provider::Cursor);
    let now = SystemTime::now();
    service.send_at(request(Provider::Cursor), now).unwrap();
    let back = || service.take_back(Provider::Cursor, SESSION, REQUEST, now);
    assert_eq!(back(), Ok(TakenBack::Yes));
    assert_eq!(back(), Ok(TakenBack::Yes));
    let receipt = service.receipt(Provider::Cursor, SESSION, REQUEST);
    assert_eq!(receipt.unwrap().unwrap().state, DeliveryState::Cancelled);
    let key = hook_session_key(Provider::Cursor, SESSION).unwrap();
    let channel =
        crate::claude_plugin::ClaudeChannel::new(fixture.paths().receipts.join("hook-channel"));
    assert_eq!(channel.take_next(&key, now), Ok(None));
}

/// A hook took the message while the app was closed, and its file went. The
/// receipt then says it expired, which is no proof that nothing took it.
#[test]
fn an_expired_receipt_alone_takes_nothing_back() {
    let fixture = Fixture::new();
    let service = fixture.service(Provider::Cursor);
    let now = SystemTime::now();
    service.send_at(request(Provider::Cursor), now).unwrap();
    let key = hook_session_key(Provider::Cursor, SESSION).unwrap();
    let channel =
        crate::claude_plugin::ClaudeChannel::new(fixture.paths().receipts.join("hook-channel"));
    channel.take_next(&key, now).unwrap().unwrap();
    channel.sweep(now + HOUR);

    let later = now + HOUR + LATER;
    let attempt = service.send_at(request(Provider::Cursor), later).unwrap();
    assert_eq!(attempt.state, DeliveryState::Expired);
    assert_eq!(
        service.take_back(Provider::Cursor, SESSION, REQUEST, later),
        Ok(TakenBack::Unknown)
    );
}

/// The same, where nothing took it: the first look after the app opens
/// sweeps the channel, and the proof outlives that.
#[test]
fn a_message_that_expired_while_the_app_was_closed_is_taken_back() {
    for provider in [Provider::Cursor, Provider::Claude] {
        let fixture = Fixture::new();
        fixture.checkin();
        let service = fixture.service(provider);
        let now = SystemTime::now();
        service.send_at(request(provider), now).unwrap();
        let later = now + HOUR + LATER;
        service.maintain(later).unwrap();
        let receipt = service.receipt(provider, SESSION, REQUEST).unwrap();
        assert_eq!(receipt.unwrap().state, DeliveryState::Expired);
        assert_eq!(
            service.take_back(provider, SESSION, REQUEST, later),
            Ok(TakenBack::Yes),
            "{provider:?}"
        );
    }
}

#[test]
fn a_harness_message_is_taken_back_once_its_withdrawal_has_stood() {
    let fixture = Fixture::new();
    fixture.harness_checkin();
    let service = fixture.harness();
    let now = SystemTime::now();
    service.send_at(harness_request(), now).unwrap();
    let back = |at| service.take_back(Provider::DeepSeek, HARNESS, REQUEST, at);
    assert_eq!(back(now), Ok(TakenBack::NotYet));
    let waiting = service.receipt(Provider::DeepSeek, HARNESS, REQUEST);
    assert_eq!(
        waiting.unwrap().unwrap().state,
        DeliveryState::CancelRequested
    );
    assert_eq!(back(now + LATER), Ok(TakenBack::Yes));
}

#[test]
fn what_codex_queued_itself_cannot_be_taken_back() {
    let fixture = Fixture::new();
    let service = fixture.service(Provider::Codex);
    assert!(matches!(
        service.take_back(Provider::Codex, SESSION, REQUEST, SystemTime::now()),
        Err(Failure::Unsupported(_))
    ));
}
