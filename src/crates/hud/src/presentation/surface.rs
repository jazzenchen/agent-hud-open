//! The look of the resting HUD (`hud.surface`: the Floating dock, and the
//! notch once it is dragged out) and of the hover panel (`panel.surface` /
//! `panelSurface`): a style (dark, light, the system's, or a colour of one's
//! own), glass, transparency and corners, and for the panel a background
//! image. Each screen inherits field by field from the shared `"all"`.
use super::rules::{listed, quoted};
use super::tree::{is_hex_color, is_image_src, IMAGE_FITS};
use serde_json::{json, Map, Value};

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum SurfaceKind {
    Panel,
    Hud,
}

/// `custom` draws `backgroundColor`, with dark or light text as the colour
/// needs. Unset, a surface follows the system.
pub(super) const APPEARANCES: &[&str] = &["dark", "light", "system", "custom"];
/// `system` is clear glass whose transparency follows System Settings'.
pub(super) const GLASSES: &[&str] = &["off", "system", "regular", "clear"];
/// The most a look may round its corners, in points (corners.ts
/// `CORNER_RADIUS_MAX`). Each surface draws at most fully round.
pub(super) const CORNER_RADIUS_MAX: f64 = 60.0;

const PANEL_KEYS: &[&str] = &[
    "appearance",
    "backgroundColor",
    "glass",
    "transparency",
    "cornerRadius",
    "backgroundImage",
    "backgroundFit",
    "backgroundImageOpacity",
    "backgroundBlur",
];

const HUD_KEYS: &[&str] = &[
    "appearance",
    "backgroundColor",
    "glass",
    "transparency",
    "cornerRadius",
];

pub(super) fn keys_of(kind: SurfaceKind) -> &'static [&'static str] {
    match kind {
        SurfaceKind::Panel => PANEL_KEYS,
        SurfaceKind::Hud => HUD_KEYS,
    }
}

/// Apply a field-level patch: `null` clears a key (restoring inheritance or default).
pub(super) fn apply_patch(target: &mut Map<String, Value>, patch: &Map<String, Value>) {
    for (k, v) in patch {
        if v.is_null() {
            target.remove(k);
        } else {
            target.insert(k.clone(), v.clone());
        }
    }
}

/// What a `hud.surface` change means for the older `dockTransparency` the
/// HUD still falls back to: its number, `null` where the change clears the
/// transparency (the field or the whole surface), and nothing otherwise. A
/// copy left behind would outlive the cleared surface value.
pub(super) fn dock_transparency_mirror(surface: &Value) -> Option<Value> {
    if surface.is_null() {
        return Some(Value::Null);
    }
    match surface.get("transparency")? {
        Value::Null => Some(Value::Null),
        value => value
            .as_f64()
            .filter(|n| n.is_finite() && (0.0..=1.0).contains(n))
            .map(|n| json!(n)),
    }
}

/// Normalize a persisted or user-supplied surface map, keeping only valid values
/// (or `null` when `keep_nulls` is true so callers can clear an inherited override).
pub(super) fn normalize(kind: SurfaceKind, value: &Value, keep_nulls: bool) -> Map<String, Value> {
    let Some(map) = value.as_object() else {
        return Map::new();
    };
    let allowed = keys_of(kind);
    let mut out = Map::new();
    for (k, v) in map {
        // The first spelling, saved before glass had its four choices.
        if k == "clearGlass" && !map.contains_key("glass") {
            match v.as_bool() {
                Some(true) => out.insert("glass".into(), json!("regular")),
                Some(false) => out.insert("glass".into(), json!("off")),
                None => None,
            };
            continue;
        }
        if !allowed.contains(&k.as_str()) {
            continue;
        }
        if v.is_null() {
            if keep_nulls {
                out.insert(k.clone(), Value::Null);
            }
            continue;
        }
        match k.as_str() {
            "appearance" => {
                if let Some(s) = v.as_str().filter(|s| APPEARANCES.contains(s)) {
                    out.insert(k.clone(), json!(s));
                }
            }
            "transparency" | "backgroundImageOpacity" => {
                if let Some(n) = v
                    .as_f64()
                    .filter(|n| n.is_finite() && (0.0..=1.0).contains(n))
                {
                    out.insert(k.clone(), json!(n));
                }
            }
            "glass" => {
                if let Some(s) = v.as_str().filter(|s| GLASSES.contains(s)) {
                    out.insert(k.clone(), json!(s));
                }
            }
            "backgroundColor" => {
                if let Some(s) = v.as_str().map(str::trim).filter(|s| is_hex_color(s)) {
                    out.insert(k.clone(), json!(s));
                }
            }
            "backgroundImage" => {
                if let Some(s) = v.as_str().map(str::trim).filter(|s| is_image_src(s)) {
                    out.insert(k.clone(), json!(s));
                }
            }
            "backgroundFit" => {
                if let Some(s) = v.as_str().filter(|s| IMAGE_FITS.contains(s)) {
                    out.insert(k.clone(), json!(s));
                }
            }
            "backgroundBlur" => {
                if let Some(n) = v
                    .as_f64()
                    .filter(|n| n.is_finite() && (0.0..=40.0).contains(n))
                {
                    out.insert(k.clone(), json!(n.round() as u64));
                }
            }
            "cornerRadius" => {
                if let Some(n) = v
                    .as_f64()
                    .filter(|n| n.is_finite() && (0.0..=CORNER_RADIUS_MAX).contains(n))
                {
                    out.insert(k.clone(), json!(n.round() as u64));
                }
            }
            _ => {}
        }
    }
    // A colour given without a style asks for that colour.
    if out.get("backgroundColor").is_some_and(Value::is_string) && !map.contains_key("appearance") {
        out.insert("appearance".into(), json!("custom"));
    }
    out
}

/// Validate a surface object as sent by an agent, returning human-readable errors.
pub(super) fn misreadings(kind: SurfaceKind, path: &str, value: &Value) -> Vec<String> {
    if value.is_null() {
        return vec![];
    }
    let Some(map) = value.as_object() else {
        return vec![format!("{path} is an object.")];
    };
    let allowed = keys_of(kind);
    let mut found = vec![];
    for (k, v) in map {
        let field_path = format!("{path}.{k}");
        if k == "backgroundOpacity" {
            if !v.is_null() {
                found.push(format!(
                    "{path} has no property \"backgroundOpacity\"; use {path}.transparency (0 solid to 1 clear) for the ground, and {path}.backgroundImageOpacity (0 to 1) for a background image."
                ));
            }
            continue;
        }
        if !allowed.contains(&k.as_str()) {
            found.push(format!(
                "{path} has no property \"{k}\"; it takes {}.",
                listed(allowed)
            ));
            continue;
        }
        if v.is_null() {
            continue;
        }
        match k.as_str() {
            "appearance" => {
                if !v.as_str().is_some_and(|s| APPEARANCES.contains(&s)) {
                    found.push(format!("{field_path} is one of {}.", quoted(APPEARANCES)));
                }
            }
            "transparency" | "backgroundImageOpacity" => {
                if !v
                    .as_f64()
                    .is_some_and(|n| n.is_finite() && (0.0..=1.0).contains(&n))
                {
                    found.push(format!("{field_path} is a number from 0 to 1."));
                }
            }
            "glass" => {
                if !v.as_str().is_some_and(|s| GLASSES.contains(&s)) {
                    found.push(format!("{field_path} is one of {}.", quoted(GLASSES)));
                }
            }
            "backgroundColor" => {
                if !v.as_str().is_some_and(|s| is_hex_color(s.trim())) {
                    found.push(format!(
                        "{field_path} is a hex colour (#rgb, #rgba, #rrggbb or #rrggbbaa)."
                    ));
                }
            }
            "backgroundImage" => {
                if !v.as_str().is_some_and(|s| is_image_src(s.trim())) {
                    found.push(format!(
                        "{field_path} is an absolute/~/ image file path (png, jpg, jpeg, webp, gif, svg) or a data:image/...;base64,... URI."
                    ));
                }
            }
            "backgroundFit" => {
                if !v.as_str().is_some_and(|s| IMAGE_FITS.contains(&s)) {
                    found.push(format!("{field_path} is one of {}.", quoted(IMAGE_FITS)));
                }
            }
            "backgroundBlur"
                if !v
                    .as_f64()
                    .is_some_and(|n| n.is_finite() && (0.0..=40.0).contains(&n)) =>
            {
                found.push(format!("{field_path} is a number from 0 to 40."));
            }
            "cornerRadius"
                if !v
                    .as_f64()
                    .is_some_and(|n| n.is_finite() && (0.0..=CORNER_RADIUS_MAX).contains(&n)) =>
            {
                found.push(format!(
                    "{field_path} is a number of points from 0 to {CORNER_RADIUS_MAX}."
                ));
            }
            _ => {}
        }
    }
    found
}

/// Extract any legacy panel backdrop fields saved under `layout.style` so earlier
/// configs continue to render seamlessly under `panelSurface`.
pub(super) fn legacy_panel_surface_from_layout(layout: &Value) -> Map<String, Value> {
    let Some(style) = layout.get("style").and_then(Value::as_object) else {
        return Map::new();
    };
    let mut out = normalize(SurfaceKind::Panel, &Value::Object(style.clone()), false);
    if !out.contains_key("transparency") {
        if let Some(op) = style
            .get("backgroundOpacity")
            .and_then(Value::as_f64)
            .filter(|n| n.is_finite() && (0.0..=1.0).contains(n))
        {
            out.insert(
                "transparency".into(),
                json!(((1.0 - op) * 1000.0).round() / 1000.0),
            );
        }
    }
    out
}

/// Compute effective panel surface for `id` ("all" or a screen key), with
/// field-level inheritance from `"all"` + drafts + legacy fallbacks.
pub(super) fn effective_panel_surface(
    s: &super::State,
    id: &str,
    effective_layout: &Value,
) -> (Map<String, Value>, Map<String, Value>) {
    // 1. Legacy fallback from layout.style and screen solidTransparency
    let mut base = legacy_panel_surface_from_layout(effective_layout);
    if !base.contains_key("transparency") {
        let legacy_t = if id == "all" {
            s.saved
                .screen_defaults
                .get("solidTransparency")
                .and_then(Value::as_f64)
        } else {
            s.saved
                .screens
                .get(id)
                .and_then(|v| v.get("solidTransparency"))
                .and_then(Value::as_f64)
                .or_else(|| {
                    s.saved
                        .screen_defaults
                        .get("solidTransparency")
                        .and_then(Value::as_f64)
                })
        };
        if let Some(t) = legacy_t.filter(|n| n.is_finite() && (0.0..=1.0).contains(n)) {
            if t > 0.0 {
                base.insert("transparency".into(), json!(t));
            }
        }
    }
    // 2. Shared default panel surface + shared draft
    let mut shared = s.saved.shared_panel_surface.clone();
    if let Some(draft) = s.panel_surfaces.get("all").and_then(Value::as_object) {
        apply_patch(&mut shared, draft);
    }
    apply_patch(&mut base, &shared);
    if id == "all" {
        return (base.clone(), shared);
    }
    // 3. Per-screen override + per-screen draft (Value::Null resets override to shared)
    let mut own = match s.panel_surfaces.get(id) {
        Some(Value::Null) => Map::new(),
        Some(Value::Object(draft)) => {
            let mut m = s
                .saved
                .panel_surfaces
                .get(id)
                .and_then(Value::as_object)
                .cloned()
                .unwrap_or_default();
            apply_patch(&mut m, draft);
            m
        }
        _ => s
            .saved
            .panel_surfaces
            .get(id)
            .and_then(Value::as_object)
            .cloned()
            .unwrap_or_default(),
    };
    // Remove keys that explicitly equal "inherit" when not overriding a non-inherit shared value
    own.retain(|_, v| !v.is_null());
    apply_patch(&mut base, &own);
    (base, own)
}

/// Catalog documentation for `surface` fields.
pub(super) fn panel_surface_catalog() -> Value {
    json!({
        "appearance": "\"dark\", \"light\", \"system\" (the default: follows the system) or \"custom\" (draws backgroundColor, with dark or light text as the colour needs); independent of the same screen's hud.surface",
        "backgroundColor": "hex colour (#rgb, #rgba, #rrggbb or #rrggbbaa) the panel takes with appearance \"custom\"; given alone it sets appearance to \"custom\"",
        "glass": "\"off\" (the default), \"regular\", \"clear\" or \"system\" (clear glass whose transparency follows system settings)",
        "transparency": "0 (solid) to 1 (fully clear): how much of the desktop or the glass shows through the panel",
        "cornerRadius": "0 to 60 points: the open panel's corners, in either mode (26 by default); never drawn past fully round",
        "backgroundImage": "optional local image path (png, jpg, webp, gif, svg) or data:image/... URI behind the panel",
        "backgroundFit": "cover (default), contain or fill",
        "backgroundImageOpacity": "0 to 1 (0.45 by default): strength of the background image",
        "backgroundBlur": "0 to 40 points: blur on the background image"
    })
}

pub(super) fn hud_surface_catalog() -> Value {
    json!({
        "appearance": "\"dark\", \"light\", \"system\" (the default: follows the system) or \"custom\" (draws backgroundColor); the Floating dock and a notch dragged out of the hardware notch, which itself stays black",
        "backgroundColor": "hex colour (#rgb, #rgba, #rrggbb or #rrggbbaa) the HUD takes with appearance \"custom\"; given alone it sets appearance to \"custom\"",
        "glass": "\"off\" (the default), \"regular\", \"clear\" or \"system\" (clear glass whose transparency follows system settings)",
        "transparency": "0 (solid) to 1 (fully clear): how much of the desktop or the glass shows through the HUD",
        "cornerRadius": "0 to 60 points: the Floating dock's corners, and a dragged-out notch's on its side away from the edge; by default they follow simpleSize (a notch dragged out: 10). Never drawn past fully round; the notch at the camera keeps its shape"
    })
}

/// Saved before each surface had its own glass (version 3), it is read once
/// in today's terms: the one glass switch becomes the glass of both
/// surfaces on "all"; a screen's panel transparency moves into its panel
/// surface, and the Floating dock's into its HUD surface; and a surface's
/// first spelling (clearGlass, "inherit", a card or border colour, an image
/// on the HUD) is read again in today's. Version 4 is not read again, so a
/// value the person clears later stays cleared.
pub(super) fn migrate(saved: &mut super::Saved) {
    if saved.version >= 4 {
        return;
    }
    let panel = |map: &Map<String, Value>| {
        normalize(SurfaceKind::Panel, &Value::Object(map.clone()), false)
    };
    let hud = |value: &Value| normalize(SurfaceKind::Hud, value, false);
    saved.shared_panel_surface = panel(&saved.shared_panel_surface);
    for value in saved.panel_surfaces.values_mut() {
        *value = Value::Object(value.as_object().map(panel).unwrap_or_default());
    }
    saved
        .panel_surfaces
        .retain(|_, value| value.as_object().is_some_and(|m| !m.is_empty()));
    let glass = match saved.global.get("clearGlass").and_then(Value::as_bool) {
        Some(true) if saved.global.get("glassFollowsSystem") == Some(&json!(true)) => {
            Some("system")
        }
        Some(true) => Some(
            match saved.global.get("glassStyle").and_then(Value::as_str) {
                Some("regular") => "regular",
                _ => "clear",
            },
        ),
        _ => None,
    };
    if let Some(glass) = glass {
        saved
            .shared_panel_surface
            .entry("glass")
            .or_insert_with(|| json!(glass));
    }
    // Statistics took the panel's transparency: it keeps the shared one, else
    // the first screen's, as its own.
    let mut window = None;
    let mut scopes: Vec<(Option<String>, &mut Map<String, Value>)> =
        vec![(None, &mut saved.screen_defaults)];
    for (id, screen) in saved.screens.iter_mut() {
        if let Some(screen) = screen.as_object_mut() {
            scopes.push((Some(id.clone()), screen));
        }
    }
    let mut panel_moves = vec![];
    for (id, scope) in scopes {
        let mut surface = scope.get("hudSurface").map(hud).unwrap_or_default();
        if id.is_none() {
            if let Some(glass) = glass {
                surface.entry("glass").or_insert_with(|| json!(glass));
            }
        }
        let solid = scope
            .remove("solidTransparency")
            .and_then(|v| v.as_f64())
            .filter(|n| n.is_finite() && (0.0..=1.0).contains(n));
        // A screen that never set the dock's own kept the panel's for both.
        let dock = scope
            .get("dockTransparency")
            .and_then(Value::as_f64)
            .or(solid)
            .filter(|n| n.is_finite() && (0.0..=1.0).contains(n));
        if let Some(dock) = dock {
            surface.entry("transparency").or_insert_with(|| json!(dock));
            scope.insert("dockTransparency".into(), json!(dock));
        }
        if surface.is_empty() {
            scope.remove("hudSurface");
        } else {
            scope.insert("hudSurface".into(), Value::Object(surface));
        }
        if let Some(solid) = solid {
            window.get_or_insert(solid);
            panel_moves.push((id, solid));
        }
    }
    for (id, solid) in panel_moves {
        let target = match &id {
            None => &mut saved.shared_panel_surface,
            Some(id) => saved
                .panel_surfaces
                .entry(id.clone())
                .or_insert_with(|| json!({}))
                .as_object_mut()
                .expect("a panel surface is an object"),
        };
        target.entry("transparency").or_insert_with(|| json!(solid));
    }
    if let Some(solid) = window {
        saved
            .global
            .entry("windowTransparency")
            .or_insert_with(|| json!(solid));
    }
    for preset in saved.presets.values_mut() {
        if let Some(ps) = preset
            .get("panelSurface")
            .and_then(Value::as_object)
            .map(panel)
        {
            preset["panelSurface"] = Value::Object(ps);
        }
        if let Some(hs) = preset.pointer("/hud/hudSurface").map(hud) {
            preset["hud"]["hudSurface"] = Value::Object(hs);
        }
    }
    saved.version = 4;
}
