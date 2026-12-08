use super::opacity;

#[test]
fn the_glass_is_whole_until_the_slider_nears_its_end_then_thins_to_a_faint_pane() {
    assert_eq!(opacity(0.), 1.);
    assert_eq!(opacity(0.8), 1.);
    assert!((opacity(0.9) - 0.65).abs() < 1e-9);
    assert!((opacity(1.) - 0.3).abs() < 1e-9);
    assert!((opacity(2.) - 0.3).abs() < 1e-9);
}
