//! A proposal's HUD style: supports both shared `"all"` defaults (inheritable
//! style, glow and Simple HUD surface) and per-screen overrides (physical
//! placement + field-level overrides).
use super::look::{default_look, drawn, drawn_defaults, patch, reduced, rests_as_bar};
use super::*;

fn issues(
    changes: &Map<String, Value>,
    saved: &Map<String, Value>,
    has_notch: bool,
    rests_as_bar: bool,
    screen: &str,
) -> Vec<String> {
    let mut placed = saved.clone();
    merge_style_patch(&mut placed, changes);
    let text = |key: &str| {
        placed
            .get(key)
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_owned()
    };
    let mode = text("mode");
    let mut found = vec![];
    if changes.get("mode") == Some(&json!("notch")) && !has_notch {
        found.push(format!(
            "hud.mode: {screen} has no notch, so its HUD cannot be \"notch\". It can only be \"simple\"."
        ));
    }
    let named = format!("the HUD of {screen} would be \"{mode}\"");
    for field in FIELDS.iter().filter(|f| f.name != "mode") {
        if changes.contains_key(field.stored) && !field.modes.contains(&mode.as_str()) {
            let modes = field
                .modes
                .iter()
                .map(|m| format!("\"{m}\""))
                .collect::<Vec<_>>()
                .join(" or ");
            found.push(format!(
                "hud.{}: {} sets a {modes} HUD, and {named}. Leave it out, or set mode to {modes}.",
                field.name, field.name
            ));
        }
    }
    // hud.surface applies to Simple (Floating) HUD only — Notch keeps pure black
    // when docked to the hardware camera housing.
    if let Some(Value::Object(surf)) = changes.get("hudSurface") {
        let sets_any = surf.values().any(|v| !v.is_null());
        if sets_any && mode != "simple" {
            found.push(format!(
                "hud.surface: surface sets a \"simple\" HUD, and {named}. Leave it out, set mode to \"simple\", or use panelSurface / panel.surface for the expanded panel."
            ));
        }
    }
    let (style, effect) = (text("glowStyle"), text("glowEffect"));
    let bar = mode == "simple" && rests_as_bar;
    let grids = quoted(&GLOW_STYLES[1..]);
    for field in GLOW {
        let Some(value) = changes.get(field.stored) else {
            continue;
        };
        let path = format!("hud.glow.{}", field.name);
        let grid = matches!(
            field.name,
            "gridPitch" | "gridDensity" | "gridCore" | "gridFade"
        );
        let drawn_in_style = match field.name {
            "range" | "blur" | "outwardOnly" => style == "blur" || bar,
            _ if grid => style != "blur",
            _ => true,
        };
        if mode == "simple" && !bar {
            found.push(format!(
                "{path}: A \"simple\" HUD draws a glow only round the bar it leaves when it auto-hides, which only the person turns on in Settings, and {named} without one."
            ));
        } else if bar && (grid || field.name == "style") {
            found.push(format!(
                "{path}: the glow round an auto-hide bar is always the soft (\"blur\") one, and {named} with a bar."
            ));
        } else if !drawn_in_style {
            let styles = if style == "blur" {
                format!("a grid glow style, one of {grids},")
            } else {
                "the \"blur\" glow style,".to_owned()
            };
            found.push(format!(
                "{path}: {} sets {styles} and the glow of {screen} would be \"{style}\".",
                field.name
            ));
        } else if field.name == "amplitude" && effect != "breathe" {
            found.push(format!(
                "{path}: amplitude sets the \"breathe\" effect, and the glow of {screen} would play \"{effect}\"."
            ));
        } else if let (Some(step), Some(range), Some(number)) =
            (field.step, field.range, value.as_f64())
        {
            if !keeps(number, step, range.0) {
                found.push(format!(
                    "{path}: {} is {}, as Settings sets it, which {number} is not.",
                    field.name,
                    numbered(range, Some(step)),
                ));
            }
        }
    }
    found
}

fn shared_glow_issues(changes: &Map<String, Value>, saved: &Map<String, Value>) -> Vec<String> {
    let mut placed = saved.clone();
    merge_style_patch(&mut placed, changes);
    let mut found = vec![];
    for field in GLOW {
        let Some(value) = changes.get(field.stored) else {
            continue;
        };
        if let (Some(step), Some(range), Some(number)) = (field.step, field.range, value.as_f64()) {
            if !keeps(number, step, range.0) {
                found.push(format!(
                    "hud.glow.{}: {} is {}, as Settings sets it, which {number} is not.",
                    field.name,
                    field.name,
                    numbered(range, Some(step)),
                ));
            }
        }
    }
    found
}

pub(in crate::presentation) struct StyleProposal {
    /// Whether this scope can keep a HUD style draft (`"all"` or an attached screen).
    pub attached: bool,
    pub reduced: Map<String, Value>,
    pub mode: Option<String>,
    pub reasons: Vec<String>,
    pub placed_clear: bool,
}

fn sets(name: &str, value: Option<&Value>) -> bool {
    match value {
        None => false,
        Some(Value::Null) => name == "surface",
        Some(Value::Object(map)) if name == "glow" => map.values().any(|v| !v.is_null()),
        Some(Value::Object(map)) if name == "surface" => !map.is_empty(),
        Some(_) => true,
    }
}

pub(in crate::presentation) fn proposal(
    hud: &Value,
    scope: &str,
    screen: Option<&Value>,
    s: &State,
    name: &str,
    attached: &str,
) -> StyleProposal {
    let given: Vec<String> = names()
        .into_iter()
        .filter(|n| sets(n, hud.get(*n)))
        .map(|n| format!("hud.{n}"))
        .collect();
    let resets = hud["reset"] == true;
    let mut all_given = given.clone();
    if resets {
        all_given.push("hud.reset".into());
    }
    let sets_word = if all_given.len() == 1 { "sets" } else { "set" };
    let paths = listed(&all_given);
    let none = |reasons: Vec<String>| StyleProposal {
        attached: false,
        reduced: Map::new(),
        mode: None,
        reasons,
        placed_clear: false,
    };
    // Shared `"all"` scope: accepts inheritable HUD style, glow and Simple HUD surface,
    // refusing only screen-physical fields (`mode`, `edge`, `position`).
    if scope == "all" {
        let physical: Vec<String> = SCREEN_ONLY
            .iter()
            .filter(|n| sets(n, hud.get(**n)))
            .map(|n| format!("hud.{n}"))
            .collect();
        if !physical.is_empty() {
            let word = if physical.len() == 1 { "sets" } else { "set" };
            return none(vec![format!(
                "{} {word} one screen's physical placement, so the proposal needs that screen's key; screen \"all\" accepts inheritable HUD style, glow, surface and agents. {attached}",
                listed(&physical)
            )]);
        }
        let saved = drawn_defaults(&s.saved);
        let (changes, reasons) = if resets {
            let reasons = if given.is_empty() {
                vec![]
            } else {
                vec![format!(
                    "hud.reset proposes the built-in HUD defaults whole, so the hud takes no other style field with it: leave out {}, or leave out hud.reset.",
                    listed(&given)
                )]
            };
            let mut defaults = DEFAULTS.clone();
            defaults.retain(|k, _| look::inheritable_key(k));
            let mut diff = reduced(&defaults, &saved);
            if saved.contains_key("hudSurface") {
                diff.insert("hudSurface".into(), Value::Null);
            }
            (diff, reasons)
        } else {
            let asked = reduced(&patch(hud), &saved);
            let reasons = shared_glow_issues(&asked, &saved);
            (asked, reasons)
        };
        return StyleProposal {
            attached: true,
            reduced: changes,
            mode: None,
            reasons,
            placed_clear: false,
        };
    }
    let Some(screen) = screen else {
        return none(if all_given.is_empty() {
            vec![]
        } else {
            vec![format!(
                "{paths} {sets_word} the resting HUD of an attached screen, and {name} has none to draw it on."
            )]
        });
    };
    let has_notch = screen["hasNotch"] == true;
    let saved = drawn(&s.saved, scope, has_notch);
    let asked = reduced(&patch(hud), &saved);
    let (changes, placed_clear, reasons) = if resets {
        let reasons = if given.is_empty() {
            vec![]
        } else {
            vec![format!(
                "hud.reset proposes the default style of the resting HUD of {name} whole, so the hud takes no other style field with it: leave out {}, or leave out hud.reset.",
                listed(&given)
            )]
        };
        (reduced(&default_look(s, has_notch), &saved), false, reasons)
    } else if s
        .styles
        .get(scope)
        .is_some_and(|waiting| same(waiting, &Value::Object(asked.clone())))
    {
        (asked, false, vec![])
    } else {
        let mut placed = patch(hud);
        let clear = placed_clear_of_the_notch(&mut placed, &saved, has_notch);
        let changes = reduced(&placed, &saved);
        let bar = rests_as_bar(&s.saved, scope);
        let reasons = issues(&changes, &saved, has_notch, bar, name);
        (changes, clear, reasons)
    };
    let mut after = saved.clone();
    merge_style_patch(&mut after, &changes);
    StyleProposal {
        attached: true,
        mode: after.get("mode").and_then(Value::as_str).map(str::to_owned),
        reduced: changes,
        reasons,
        placed_clear,
    }
}

fn placed_clear_of_the_notch(
    patch: &mut Map<String, Value>,
    saved: &Map<String, Value>,
    has_notch: bool,
) -> bool {
    let saved_offset = saved.get("offset").and_then(Value::as_f64).unwrap_or(0.5);
    let docked = patch
        .get("mode")
        .and_then(Value::as_str)
        .is_some_and(|m| m != "notch");
    let at_centre = patch
        .get("offset")
        .and_then(Value::as_f64)
        .is_none_or(|offset| offset == saved_offset);
    let top = patch
        .get("edge")
        .or_else(|| saved.get("edge"))
        .and_then(Value::as_str)
        .is_none_or(|edge| edge == "top");
    if has_notch
        && docked
        && saved.get("mode") == Some(&json!("notch"))
        && at_centre
        && top
        && saved_offset == 0.5
    {
        patch.insert("offset".into(), json!(0));
        return true;
    }
    false
}

pub(in crate::presentation) fn gives_style_alone(arguments: &Map<String, Value>) -> bool {
    let named = arguments
        .iter()
        .filter(|(_, v)| !v.is_null())
        .map(|(k, _)| k.as_str());
    if !named
        .clone()
        .all(|k| ["screen", "revision", "hud", "app"].contains(&k))
    {
        return false;
    }
    let Some(hud) = arguments.get("hud").and_then(Value::as_object) else {
        return false;
    };
    let style: Vec<&str> = names().into_iter().chain(["reset"]).collect();
    let given: Vec<&str> = hud
        .iter()
        .filter(|(k, v)| !v.is_null() || *k == "surface")
        .map(|(k, _)| k.as_str())
        .collect();
    !given.is_empty() && given.iter().all(|k| style.contains(k))
}
