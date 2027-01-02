//! The one way a message goes to Gemini Desktop: its Chat window, behind the
//! person's window access. No desktop host is installed in a test, so a
//! message that finds the way stops at that access and touches no window.
use super::*;

const CHAT: &str = "gemini:c_0123456789abcdef";

/// Why the message did not go.
fn refused(operation: Operation, by: By) -> String {
    let fixture = Fixture::new();
    let mut to = target(Provider::Gemini);
    to.session_id = CHAT.into();
    let service = LocalClients::new(fixture.paths(), vec![to])
        .unwrap()
        .with_access(Access::OPEN);
    let mut send = request(Provider::Gemini);
    send.session_id = CHAT.into();
    send.operation = operation;
    match service.send_as(send, Asked { by, agent: None }, SystemTime::now()) {
        Ok(receipt) => {
            assert_eq!(receipt.state, DeliveryState::Failed, "{operation:?} {by:?}");
            receipt.reason.unwrap()
        }
        // Turned down before an attempt was recorded.
        Err(failure) => format!("{failure:?}"),
    }
}

/// An agent's `send_message` is queued unless it asks for a steer
/// (`messaging::send`), so a queued message takes the same way as an
/// automatic one. It was refused before any way was tried.
#[test]
fn a_queued_message_takes_geminis_chat_as_an_automatic_one_does() {
    if !crate::GEMINI_DESKTOP {
        return;
    }
    for by in [By::Here, By::Agent] {
        for operation in [Operation::Automatic, Operation::Enqueue] {
            let why = refused(operation, by);
            assert!(
                why.starts_with("Unavailable") && why.contains("window access"),
                "{operation:?} {by:?}: {why}"
            );
        }
    }
}

/// Chat neither starts a turn on request, steers nor stops one.
#[test]
fn gemini_takes_only_automatic_and_queued_messages() {
    for operation in [Operation::Start, Operation::Steer, Operation::Interrupt] {
        let why = refused(operation, By::Agent);
        assert!(why.starts_with("Unsupported"), "{operation:?}: {why}");
    }
    // `capabilities` lists nothing without the desktop host: ask the way itself.
    let fixture = Fixture::new();
    let service = fixture.service(Provider::Gemini).with_access(Access::OPEN);
    let operations = crate::delivery::way::operations(&service, Provider::Gemini);
    let expected: &[Operation] = if crate::GEMINI_DESKTOP {
        &[Operation::Automatic, Operation::Enqueue]
    } else {
        &[]
    };
    assert_eq!(operations, expected);
}
