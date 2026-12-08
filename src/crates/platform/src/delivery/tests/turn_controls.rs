use super::*;

/// The daemon holds the thread, with no terminal on it: the turn takes a stop.
struct Held(bool);
impl CodexTransport for Held {
    fn deliver(
        &self,
        _: &Path,
        _: &SessionTarget,
        _: &SendRequest,
        _: Duration,
    ) -> Result<Receipt> {
        Err(Failure::Unavailable("fixture".into()))
    }
    fn daemon_holds(&self, _: &Path, _: &str) -> bool {
        self.0
    }
}

#[test]
fn a_thread_the_daemon_holds_without_a_terminal_takes_a_stop() {
    let fixture = Fixture::new();
    let controls = |held| {
        LocalClients::with_transport(
            fixture.paths(),
            vec![target(Provider::Codex)],
            Arc::new(Held(held)),
            Duration::from_secs(1),
        )
        .unwrap()
        .turn_controls(Provider::Codex, SESSION)
    };
    assert!(controls(true).stop);
    assert!(!controls(false).stop);
}
