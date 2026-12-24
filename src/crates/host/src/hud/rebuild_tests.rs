use super::*;

#[test]
fn coalesce_process_events_and_throttle_graphics_resets() {
    let now = Instant::now();
    let mut schedule = Schedule::default();
    assert!(schedule.request(now, false));
    assert!(!schedule.request(now, true));
    let resume = schedule.take(now).unwrap();
    assert_eq!(resume, now + PAUSE);
    assert_eq!(schedule.take(now), None);
    assert!(!schedule.request(resume, false));
    assert!(schedule.request(resume + SPACING, false));
}

#[test]
fn a_second_browser_loss_retires_the_window_without_losing_the_retry() {
    let now = Instant::now();
    let mut schedule = Schedule::default();
    assert!(schedule.request(now, true));
    let resume = schedule.take(now).unwrap();
    let crash = resume + Duration::from_secs(2);
    assert!(schedule.request(crash, true));
    assert!(!schedule.request(crash, true));
    assert_eq!(schedule.take(crash), Some(resume + SPACING));
    assert_eq!(schedule.take(crash), None);
}
