//! Surface appearance for the resting Simple HUD (`hud.surface`) and the
//! expanded hover panel (`panel.surface` / `panelSurface`), with field-level
//! inheritance from shared defaults (`"all"`) to per-screen overrides.
use super::rules::{listed, quoted};
use super::tree::{is_hex_color, is_image_src, IMAGE_FITS};
use serde_json::{json, Map, Value};

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum SurfaceKind {
    Panel,
    Hud,
}

const APPEARANCES: &[&str] = &["inherit", "dark", "light"];

const PANEL_KEYS: &[&str] = &[
    "appearance",
    "transparency",
    "clearGlass",
    "backgroundColor",
    "cardColor",
    "backgroundImage",
    "backgroundFit",
    "backgroundImageOpacity",
    "backgroundBlur",
];

const HUD_KEYS: &[&str] = &[
    "appearance",
    "transparency",
    "clearGlass",
    "backgroundColor",
    "borderColor",
    "backgroundImage",
    "backgroundFit",
    "backgroundImageOpacity",
    "backgroundBlur",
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
            "clearGlass" => {
                if v.as_bool().is_some() || v.as_str() == Some("inherit") {
                    out.insert(k.clone(), v.clone());
                }
            }
            "backgroundColor" | "cardColor" | "borderColor" => {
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
            _ => {}
        }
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
            "clearGlass" => {
                if v.as_bool().is_none() && v.as_str() != Some("inherit") {
                    found.push(format!("{field_path} is \"inherit\", true or false."));
                }
            }
            "backgroundColor" | "cardColor" | "borderColor" => {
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
        "appearance": "\"inherit\" (default, follows app.appearance), \"dark\" or \"light\"; independent of the same screen's hud.surface.appearance",
        "transparency": "0 (solid) to 1 (fully clear): how much desktop/glass shows through the panel ground",
        "clearGlass": "\"inherit\" (default, follows app setting), true or false",
        "backgroundColor": "optional hex colour (#rgb, #rgba, #rrggbb or #rrggbbaa) for the panel ground",
        "cardColor": "optional hex colour for cards inside the panel",
        "backgroundImage": "optional local image path (png, jpg, webp, gif, svg) or data:image/... URI behind the panel",
        "backgroundFit": "cover (default), contain or fill",
        "backgroundImageOpacity": "0 to 1 (0.45 by default): strength of the background image",
        "backgroundBlur": "0 to 40 points: blur on the background image"
    })
}

pub(super) fn hud_surface_catalog() -> Value {
    json!({
        "appearance": "\"inherit\" (default, follows app.appearance), \"dark\" or \"light\"; Simple HUD only, independent of panel.surface.appearance",
        "transparency": "0 (solid) to 1 (fully clear): how much desktop/glass shows through the Simple dock",
        "clearGlass": "\"inherit\" (default, follows app setting), true or false",
        "backgroundColor": "optional hex colour (#rgb, #rgba, #rrggbb or #rrggbbaa) for the Simple dock",
        "borderColor": "optional hex colour for the Simple dock outline",
        "backgroundImage": "optional local image path (png, jpg, webp, gif, svg) or data:image/... URI on the Simple dock",
        "backgroundFit": "cover (default), contain or fill",
        "backgroundImageOpacity": "0 to 1 (0.45 by default): strength of the background image",
        "backgroundBlur": "0 to 40 points: blur on the background image"
    })
}
