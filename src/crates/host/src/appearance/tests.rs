use super::{
    defer_main, ground, ground_alpha, ink_dark, window_transparency, Ground, LIGHT_INK_TURNS_AT,
};
use tauri::utils::config::WindowConfig;

#[test]
fn initial_settings_keeps_its_visibility_and_geometry_for_immediate_creation() {
    let mut configs = vec![WindowConfig {
        label: "main".into(),
        width: 960.0,
        height: 720.0,
        ..Default::default()
    }];
    let initial = defer_main(&mut configs).expect("the host must build Settings itself");
    assert!(initial.visible);
    assert_eq!((initial.width, initial.height), (960.0, 720.0));
    assert!(!configs[0].create);
}

#[test]
fn disabled_settings_and_other_configured_windows_are_left_alone() {
    let mut configs = vec![
        WindowConfig {
            label: "main".into(),
            create: false,
            ..Default::default()
        },
        WindowConfig {
            label: "product".into(),
            ..Default::default()
        },
    ];
    assert!(defer_main(&mut configs).is_none());
    assert!(configs[1].create);
}

#[test]
fn an_intentionally_hidden_initial_window_stays_hidden() {
    let mut configs = vec![WindowConfig {
        label: "main".into(),
        visible: false,
        ..Default::default()
    }];
    assert!(!defer_main(&mut configs).unwrap().visible);
}

#[test]
fn a_ground_is_as_solid_as_its_transparency_leaves_it() {
    assert_eq!(ground_alpha(0.), 255);
    assert_eq!(ground_alpha(0.15), 217);
    assert_eq!(ground_alpha(1.), 0);
    // Out of range or unreadable: the nearest end, never a wrapped byte.
    assert_eq!(ground_alpha(-2.), 255);
    assert_eq!(ground_alpha(7.), 0);
    assert_eq!(ground_alpha(f64::NAN), 255);
}

#[test]
fn only_statistics_takes_its_screens_transparency() {
    let seen = if crate::shell::SEE_THROUGH { 0.3 } else { 0. };
    assert_eq!(window_transparency("statistics", Some(0.3)), seen);
    assert_eq!(window_transparency("statistics", None), 0.);
    assert_eq!(window_transparency("statistics", Some(f64::NAN)), 0.);
    assert_eq!(window_transparency("main", Some(0.3)), 0.);
}

#[test]
fn a_ground_is_glass_only_while_it_lets_something_through() {
    assert_eq!(ground(0., false, true), Ground::Solid);
    assert_eq!(ground(0., true, true), Ground::Solid);
    assert_eq!(ground(0.2, false, true), Ground::Clear);
    assert_eq!(ground(0.2, true, true), Ground::Glass);
    assert_eq!(serde_json::to_string(&Ground::Glass).unwrap(), "\"glass\"");
}

#[test]
fn a_page_laid_ground_without_glass_is_painted() {
    assert_eq!(ground(0.2, true, false), Ground::Painted);
    assert_eq!(ground(0., true, false), Ground::Solid);
    assert_eq!(
        serde_json::to_string(&Ground::Painted).unwrap(),
        "\"painted\""
    );
}

#[test]
fn a_light_look_reads_dark_past_the_turn_except_over_regular_glass() {
    assert!(!ink_dark("light", 0.62, false));
    assert!(ink_dark("light", 0.63, false));
    assert!(!ink_dark("light", 1., true));
    assert!(ink_dark("dark", 0., true));
}

#[test]
fn the_turn_is_the_one_the_page_and_the_hud_take() {
    let hud = include_str!("../../../../packages/hud/src/scene/hud-ground.ts");
    assert!(hud.contains(&format!("LIGHT_INK_TURNS_AT = {LIGHT_INK_TURNS_AT};")));
}
