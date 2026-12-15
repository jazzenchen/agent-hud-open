//! The look a screen (or the shared `"all"` default) has saved, style drafts
//! drawn over it, and the look as get_hud lists it — with field-level
//! inheritance from `screen_defaults` (`"all"`) into each screen.
use super::*;
use crate::presentation::surface::{self, SurfaceKind};

/// The keys of a screen's settings that make up its look: every display setting
/// except hardware, presence, global-only keys, and panel layout keys.
fn look_key(key: &str) -> bool {
    !HARDWARE.contains(&key)
        && !PRESENCE.contains(&key)
        && !GLOBAL.contains(&key)
        && !super::panel_keys::panel_key(key)
}

/// Inheritable HUD look key (allowed on `"all"` and saved in presets).
pub(super) fn inheritable_key(key: &str) -> bool {
    look_key(key) && !PHYSICAL_STORED.contains(&key) && key != "solidTransparency"
}

fn attach_legacy_hud_surface(style: &mut Map<String, Value>) {
    let mut hs = style
        .get("hudSurface")
        .and_then(Value::as_object)
        .cloned()
        .unwrap_or_default();
    if !hs.contains_key("transparency") {
        let legacy = style
            .get("dockTransparency")
            .and_then(Value::as_f64)
            .or_else(|| style.get("solidTransparency").and_then(Value::as_f64))
            .filter(|n| n.is_finite() && (0.0..=1.0).contains(n));
        if let Some(t) = legacy {
            if t > 0.0 {
                hs.insert("transparency".into(), json!(t));
            }
        }
    }
    if !hs.is_empty() {
        style.insert("hudSurface".into(), Value::Object(hs));
    }
}

/// The shared `"all"` HUD defaults as saved (without screen-physical fields).
pub(in crate::presentation) fn drawn_defaults(saved: &Saved) -> Map<String, Value> {
    let mut style = DEFAULTS.clone();
    merge_style_patch(&mut style, &saved.screen_defaults);
    let screen_defaults = Value::Object(saved.screen_defaults.clone());
    style.insert(
        "simpleStyle".into(),
        json!(super::simple_style([&screen_defaults])),
    );
    style.remove("showsRings");
    attach_legacy_hud_surface(&mut style);
    style.retain(|key, _| inheritable_key(key));
    style
}

/// The shared `"all"` HUD defaults with any `"all"` style draft applied.
pub(in crate::presentation) fn effective_defaults(s: &State) -> Map<String, Value> {
    let mut style = drawn_defaults(&s.saved);
    if let Some(draft) = s.styles.get("all").and_then(Value::as_object) {
        merge_style_patch(&mut style, draft);
    }
    style
}

/// The look a screen draws from `saved`: built-in defaults, notch/simple mode,
/// shared `"all"` defaults (`screen_defaults`), then the screen's own overrides.
pub(super) fn drawn(saved: &Saved, key: &str, has_notch: bool) -> Map<String, Value> {
    let mut style = DEFAULTS.clone();
    style.insert(
        "mode".into(),
        json!(if has_notch { "notch" } else { "simple" }),
    );
    merge_style_patch(&mut style, &saved.screen_defaults);
    let own = saved.screens.get(key).cloned().unwrap_or(Value::Null);
    if let Some(own) = own.as_object() {
        merge_style_patch(&mut style, own);
    }
    if let Some(mode) = style.get("mode").and_then(Value::as_str) {
        let mode = drawn_mode(mode).to_owned();
        style.insert("mode".into(), json!(mode));
    }
    let screen_defaults = Value::Object(saved.screen_defaults.clone());
    style.insert(
        "simpleStyle".into(),
        json!(super::simple_style([&own, &screen_defaults])),
    );
    style.remove("showsRings");
    attach_legacy_hud_surface(&mut style);
    style.retain(|key, _| look_key(key));
    style
}

/// Whether a screen's Simple HUD auto-hides to a bar, which wears the glow.
pub(super) fn rests_as_bar(saved: &Saved, key: &str) -> bool {
    let mut style = DEFAULTS.clone();
    merge_style_patch(&mut style, &saved.screen_defaults);
    if let Some(own) = saved.screens.get(key).and_then(Value::as_object) {
        merge_style_patch(&mut style, own);
    }
    style.get("autoHide") == Some(&json!(true))
        && style.get("restStyle").and_then(Value::as_str) == Some("bar")
}

/// The look a screen draws now: defaults -> `"all"` saved & draft -> screen
/// saved -> screen draft.
pub(in crate::presentation) fn effective(
    s: &State,
    key: &str,
    has_notch: bool,
) -> Map<String, Value> {
    let mut style = DEFAULTS.clone();
    style.insert(
        "mode".into(),
        json!(if has_notch { "notch" } else { "simple" }),
    );
    merge_style_patch(&mut style, &s.saved.screen_defaults);
    if let Some(all_draft) = s.styles.get("all").and_then(Value::as_object) {
        merge_style_patch(&mut style, all_draft);
    }
    let own = s.saved.screens.get(key).cloned().unwrap_or(Value::Null);
    if let Some(own) = own.as_object() {
        merge_style_patch(&mut style, own);
    }
    if let Some(draft) = s.styles.get(key).and_then(Value::as_object) {
        merge_style_patch(&mut style, draft);
    }
    if let Some(mode) = style.get("mode").and_then(Value::as_str) {
        let mode = drawn_mode(mode).to_owned();
        style.insert("mode".into(), json!(mode));
    }
    // The built-in defaults always name a simpleStyle, so it is worked out
    // from the scopes, nearest first, as `drawn` does: an older screen saved
    // with only `showsRings: false` still reads as numbers.
    let screen_defaults = Value::Object(s.saved.screen_defaults.clone());
    let none = Value::Null;
    style.insert(
        "simpleStyle".into(),
        json!(super::simple_style([
            s.styles.get(key).unwrap_or(&none),
            &own,
            s.styles.get("all").unwrap_or(&none),
            &screen_defaults,
        ])),
    );
    style.remove("showsRings");
    attach_legacy_hud_surface(&mut style);
    style.retain(|key, _| look_key(key));
    style
}

/// Inheritable HUD keys explicitly overridden on screen `key` (drafts included).
pub(in crate::presentation) fn own_keys(s: &State, key: &str) -> Vec<String> {
    let mut merged = s
        .saved
        .screens
        .get(key)
        .and_then(Value::as_object)
        .cloned()
        .unwrap_or_default();
    if let Some(draft) = s.styles.get(key).and_then(Value::as_object) {
        merge_style_patch(&mut merged, draft);
    }
    let mut out: Vec<String> = merged
        .keys()
        .filter(|k| inheritable_key(k))
        .cloned()
        .collect();
    out.sort();
    out
}

/// Inheritable HUD style & surface snapshot for saving into a screen-independent Preset.
pub(in crate::presentation) fn inheritable_snapshot(s: &State, id: &str, has_notch: bool) -> Value {
    let mut style = if id == "all" {
        effective_defaults(s)
    } else {
        effective(s, id, has_notch)
    };
    style.retain(|k, _| inheritable_key(k));
    Value::Object(style)
}

/// The default look a screen is given on `hud.reset: true`.
pub(super) fn default_look(s: &State, has_notch: bool) -> Map<String, Value> {
    let mut style = DEFAULTS.clone();
    merge_style_patch(&mut style, &s.saved.screen_defaults);
    if let Some(all_draft) = s.styles.get("all").and_then(Value::as_object) {
        merge_style_patch(&mut style, all_draft);
    }
    let screen_defaults = Value::Object(s.saved.screen_defaults.clone());
    style.insert(
        "simpleStyle".into(),
        json!(super::simple_style([&screen_defaults])),
    );
    style.remove("showsRings");
    attach_legacy_hud_surface(&mut style);
    style.retain(|key, _| look_key(key));
    style.insert(
        "mode".into(),
        json!(if has_notch { "notch" } else { "simple" }),
    );
    style
}

/// `patch` without what repeats `saved` (keeping explicit `null` overrides that clear a key).
pub(super) fn reduced(
    patch: &Map<String, Value>,
    saved: &Map<String, Value>,
) -> Map<String, Value> {
    let mut out = Map::new();
    for (k, v) in patch {
        if k == "hudSurface" {
            if v.is_null() {
                if saved.contains_key(k) {
                    out.insert(k.clone(), Value::Null);
                }
            } else if let Some(s_patch) = v.as_object() {
                let saved_s = saved.get(k).and_then(Value::as_object);
                let default_val = |sk: &str| -> Option<Value> {
                    match sk {
                        "appearance" | "clearGlass" => Some(json!("inherit")),
                        "transparency" => Some(json!(saved
                            .get("dockTransparency")
                            .and_then(Value::as_f64)
                            .unwrap_or(0.0))),
                        _ => None,
                    }
                };
                let mut diff = Map::new();
                for (sk, sv) in s_patch {
                    if sv.is_null() {
                        if saved_s.is_some_and(|m| m.contains_key(sk)) {
                            diff.insert(sk.clone(), Value::Null);
                        }
                    } else if let Some(old) = saved_s.and_then(|m| m.get(sk)) {
                        if !same(old, sv) {
                            diff.insert(sk.clone(), sv.clone());
                        }
                    } else if !default_val(sk).is_some_and(|d| same(&d, sv)) {
                        diff.insert(sk.clone(), sv.clone());
                    }
                }
                if !diff.is_empty() {
                    out.insert(k.clone(), Value::Object(diff));
                }
            }
        } else if !saved.get(k).is_some_and(|old| same(old, v)) {
            out.insert(k.clone(), v.clone());
        }
    }
    out
}

/// A screen's look in `version` that differs from what it has saved now.
pub(in crate::presentation) fn restoring(
    version: &Saved,
    s: &State,
    key: &str,
    has_notch: bool,
) -> Map<String, Value> {
    let then = drawn(version, key, has_notch);
    let mut out = reduced(&then, &drawn(&s.saved, key, has_notch));
    clear_left_surface(&mut out, then.get("hudSurface"), s, key);
    out
}

/// A whole look, as a preset keeps it, proposed for `key` ("all" or a
/// screen): only what differs from what the scope draws now, never a Simple
/// surface on a screen in notch mode, and the scope's own surface values the
/// look does not have cleared.
pub(in crate::presentation) fn applying(
    look: &Map<String, Value>,
    s: &State,
    key: &str,
    has_notch: bool,
) -> Map<String, Value> {
    let mut look = look.clone();
    let notch = key != "all"
        && effective(s, key, has_notch)
            .get("mode")
            .and_then(Value::as_str)
            == Some("notch");
    if notch {
        look.remove("hudSurface");
    }
    let mut out = reduced(&look, &drawn(&s.saved, key, has_notch));
    if !notch {
        clear_left_surface(&mut out, look.get("hudSurface"), s, key);
    }
    out
}

/// Adds `null` to `out`'s surface change for each value the scope saved in
/// its own `hudSurface` that `wanted` lacks, so the surface is replaced, not
/// patched.
fn clear_left_surface(out: &mut Map<String, Value>, wanted: Option<&Value>, s: &State, key: &str) {
    let own = if key == "all" {
        s.saved.screen_defaults.get("hudSurface")
    } else {
        s.saved
            .screens
            .get(key)
            .and_then(|own| own.get("hudSurface"))
    };
    let Some(own) = own.and_then(Value::as_object) else {
        return;
    };
    let wanted = wanted.and_then(Value::as_object);
    let left: Vec<&String> = own
        .keys()
        .filter(|k| !wanted.is_some_and(|w| w.contains_key(*k)))
        .collect();
    if left.is_empty() || out.get("hudSurface").is_some_and(Value::is_null) {
        return;
    }
    let mut change = out
        .get("hudSurface")
        .and_then(Value::as_object)
        .cloned()
        .unwrap_or_default();
    for k in left {
        change.insert(k.clone(), Value::Null);
    }
    out.insert("hudSurface".into(), Value::Object(change));
}

/// The settings a hud's style fields write.
pub(super) fn patch(hud: &Value) -> Map<String, Value> {
    let mut patch = Map::new();
    for field in FIELDS {
        let Some(value) = hud.get(field.name).filter(|v| !v.is_null()) else {
            continue;
        };
        if field.name == "dockTransparency" {
            let mut hs = patch
                .get("hudSurface")
                .and_then(Value::as_object)
                .cloned()
                .unwrap_or_default();
            hs.insert("transparency".into(), value.clone());
            patch.insert("hudSurface".into(), Value::Object(hs));
            patch.insert(field.stored.into(), value.clone());
        } else {
            patch.insert(field.stored.into(), value.clone());
        }
    }
    for field in GLOW {
        if let Some(value) = hud["glow"].get(field.name).filter(|v| !v.is_null()) {
            patch.insert(field.stored.into(), value.clone());
        }
    }
    if let Some(surf) = hud.get("surface") {
        if surf.is_null() {
            patch.insert("hudSurface".into(), Value::Null);
        } else {
            let norm = surface::normalize(SurfaceKind::Hud, surf, true);
            if !norm.is_empty() {
                let mut hs = patch
                    .get("hudSurface")
                    .and_then(Value::as_object)
                    .cloned()
                    .unwrap_or_default();
                for (k, v) in norm {
                    hs.insert(k, v);
                }
                patch.insert("hudSurface".into(), Value::Object(hs));
            }
        }
        // The older dockTransparency follows, cleared with the surface's
        // transparency too, unless the call sets it itself.
        if hud.get("dockTransparency").is_none_or(Value::is_null) {
            if let Some(mirror) = surface::dock_transparency_mirror(surf) {
                patch.insert("dockTransparency".into(), mirror);
            }
        }
    }
    patch
}

/// A screen's (or `"all"`'s) look in an agent's words, as get_hud lists it.
pub(in crate::presentation) fn listing(style: &Map<String, Value>) -> Value {
    let mut hud = Map::new();
    for field in FIELDS {
        if field.name == "dockTransparency" {
            continue;
        }
        if let Some(value) = style.get(field.stored) {
            hud.insert(field.name.into(), value.clone());
        }
    }
    let mut glow = Map::new();
    for field in GLOW {
        if let Some(value) = style.get(field.stored) {
            glow.insert(field.name.into(), value.clone());
        }
    }
    hud.insert("glow".into(), Value::Object(glow));
    if style.get("mode").and_then(Value::as_str) != Some("notch") {
        let mut surface = style
            .get("hudSurface")
            .and_then(Value::as_object)
            .cloned()
            .unwrap_or_default();
        if !surface.contains_key("appearance") {
            surface.insert("appearance".into(), json!("inherit"));
        }
        if !surface.contains_key("transparency") {
            let t = style
                .get("dockTransparency")
                .and_then(Value::as_f64)
                .unwrap_or(0.0);
            surface.insert("transparency".into(), json!(t));
        }
        hud.insert("surface".into(), Value::Object(surface));
    }
    Value::Object(hud)
}
