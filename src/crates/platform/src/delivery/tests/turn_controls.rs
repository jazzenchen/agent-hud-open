use super::*;

/// Codex takes messages only through its queue: a thread some Codex has
/// open takes neither a steer nor a stop from here.
#[test]
fn a_codex_turn_takes_neither_a_steer_nor_a_stop() {
    let fixture = Fixture::new();
    let locks = fixture.paths().codex_data.join("thread-writer-locks");
    fs::create_dir_all(&locks).unwrap(); // plain directory
    let lock = fs::File::create(locks.join(format!("{THREAD}.lock"))).unwrap();
    lock.lock().unwrap();
    let service = fixture.service(Provider::Codex);
    assert_eq!(
        service.turn_controls(Provider::Codex, SESSION),
        TurnControls::default()
    );
    lock.unlock().unwrap();
}
