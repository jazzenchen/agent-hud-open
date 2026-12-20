use super::*;

#[test]
fn a_first_rebuild_is_due_and_another_waits_out_the_spacing() {
    let now = Instant::now();
    assert!(due(None, now));
    assert!(!due(Some(now), now + Duration::from_secs(5)));
    assert!(!due(Some(now), now + SPACING - Duration::from_millis(1)));
    assert!(due(Some(now), now + SPACING));
}
