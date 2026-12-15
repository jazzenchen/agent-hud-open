//! draft_hud: a proposal checked whole and kept as what it changes.
use super::choices::{
    canonical, choice, effective, hold_for_edit, proposal_note, propose_choice,
    propose_panel_surface, propose_shared, propose_style, restore_panel_surface, saved_layout,
};
use super::listing::{app_listing, listing};
use super::*;
use crate::presentation::surface::{self, SurfaceKind};

fn hud_agents(s: &State, id: &str, mode: Option<&str>, snapshot: &Value) -> (Vec<String>, String) {
    let mode_of = |key: &str, has_notch: bool| {
        style_rules::effective(s, key, has_notch)
            .get("mode")
            .and_then(Value::as_str)
            .unwrap_or("notch")
            .to_owned()
    };
    if let Some(screen) = attached(s, id) {
        let mode = mode
            .map(str::to_owned)
            .unwrap_or_else(|| mode_of(id, screen["hasNotch"] == true));
        return (
            rules::resting_agents(snapshot, &mode, now()),
            format!("the resting HUD of {}", screen_name(s, id, false)),
        );
    }
    let mut agents = vec![];
    for screen in &s.screens {
        let key = screen["id"].as_str().unwrap_or("");
        agents.extend(rules::resting_agents(
            snapshot,
            &mode_of(key, screen["hasNotch"] == true),
            now(),
        ));
    }
    (agents, "any attached screen's resting HUD".into())
}

fn refusal(reasons: Vec<String>) -> String {
    format!("Nothing was changed. {}", reasons.join(" "))
}

pub(super) fn draft(
    s: &mut State,
    id: &str,
    params: &Value,
    snapshot: &Value,
    catalog: Option<&Value>,
) -> Result<Value, String> {
    let arguments = object(params, "proposal")?;
    let screen = attached(s, id).cloned();
    let app = app_rules::proposal(params.get("app"), s, snapshot, &app_listing(s, snapshot));
    let present = rules::present_blocks(snapshot);
    let checked = catalog.filter(|c| c["error"].is_null());
    if let Some(from) = params.get("from").filter(|v| !v.is_null()) {
        if LAYOUT_KEYS
            .iter()
            .chain(TREE_KEYS)
            .chain(&["panelSurface"])
            .any(|k| !params[*k].is_null())
        {
            return Err("Nothing was changed. Pass either from or a layout, not both.".into());
        }
        if !app.reasons.is_empty() {
            return Err(refusal(app.reasons));
        }
        match from.as_str() {
            Some("default") => {
                if id == "all" {
                    propose_shared(s, json!({}), &present);
                    propose_panel_surface(s, "all", &Value::Null);
                    s.styles.remove("all");
                } else {
                    propose_choice(s, id, Some(json!({})));
                    propose_panel_surface(s, id, &Value::Null);
                    s.styles.remove(id);
                }
            }
            Some("previous") => {
                let Some(previous) = s.previous.clone() else {
                    return Err(if id == "all" {
                        "Nothing was changed. There is no previous saved layout.".into()
                    } else {
                        format!(
                            "Nothing was changed. {} has no previous saved layout.",
                            screen_name(s, id, true)
                        )
                    });
                };
                if id == "all" {
                    propose_shared(s, canonical(&previous.shared_layout), &present);
                    restore_panel_surface(
                        s,
                        "all",
                        &Value::Object(previous.shared_panel_surface.clone()),
                    );
                } else {
                    propose_choice(s, id, previous.layouts.get(id).map(canonical));
                    restore_panel_surface(
                        s,
                        id,
                        previous.panel_surfaces.get(id).unwrap_or(&Value::Null),
                    );
                    match &screen {
                        Some(screen) => {
                            let look = style_rules::restoring(
                                &previous,
                                s,
                                id,
                                screen["hasNotch"] == true,
                            );
                            if look.is_empty() {
                                s.styles.remove(id);
                            } else {
                                s.styles.insert(id.into(), Value::Object(look));
                            }
                        }
                        None => {
                            s.styles.remove(id);
                        }
                    }
                }
            }
            Some("shared") => {
                if id == "all" {
                    return Err("Nothing was changed. from \"shared\" is for a screen: it proposes that the screen use the shared layout, which is screen \"all\".".into());
                }
                propose_choice(s, id, None);
                propose_panel_surface(s, id, &Value::Null);
                // Clear inheritable HUD overrides on this screen while preserving physical placement.
                let mut clear_hud = Map::new();
                if let Some(own) = s.saved.screens.get(id).and_then(Value::as_object) {
                    for k in own.keys() {
                        if !style_rules::PHYSICAL_STORED.contains(&k.as_str())
                            && !PRESENCE.contains(&k.as_str())
                            && !HARDWARE.contains(&k.as_str())
                        {
                            clear_hud.insert(k.clone(), Value::Null);
                        }
                    }
                }
                if clear_hud.is_empty() {
                    s.styles.remove(id);
                } else {
                    s.styles.insert(id.into(), Value::Object(clear_hud));
                }
            }
            Some(spec) if spec.starts_with("preset:") => {
                let preset_name = spec.trim_start_matches("preset:").trim();
                let Some(preset) = s.saved.presets.get(preset_name).cloned() else {
                    let mut names: Vec<&str> =
                        s.saved.presets.keys().map(String::as_str).collect();
                    names.sort();
                    let list = if names.is_empty() {
                        "No presets are saved yet.".into()
                    } else {
                        format!("Saved presets: {}.", quoted(&names))
                    };
                    return Err(format!(
                        "Nothing was changed. No preset is named \"{preset_name}\". {list}"
                    ));
                };
                let layout = canonical(preset.get("layout").unwrap_or(&json!({})));
                let ps = preset
                    .get("panelSurface")
                    .cloned()
                    .unwrap_or_else(|| Value::Object(surface::legacy_panel_surface_from_layout(&layout)));
                if id == "all" {
                    propose_shared(s, layout, &present);
                    restore_panel_surface(s, "all", &ps);
                } else {
                    propose_choice(s, id, Some(layout));
                    restore_panel_surface(s, id, &ps);
                }
                if let Some(hud) = preset.get("hud").and_then(Value::as_object) {
                    // Never clobber physical screen placement when loading a preset.
                    let safe_hud: Map<String, Value> = hud
                        .iter()
                        .filter(|(k, _)| {
                            !style_rules::PHYSICAL_STORED.contains(&k.as_str())
                                && !PRESENCE.contains(&k.as_str())
                                && !HARDWARE.contains(&k.as_str())
                        })
                        .map(|(k, v)| (k.clone(), v.clone()))
                        .collect();
                    let has_notch = screen
                        .as_ref()
                        .is_some_and(|screen| screen["hasNotch"] == true);
                    let look = style_rules::applying(&safe_hud, s, id, has_notch);
                    if look.is_empty() {
                        s.styles.remove(id);
                    } else {
                        s.styles.insert(id.into(), Value::Object(look));
                    }
                } else {
                    s.styles.remove(id);
                }
            }
            _ => {
                return Err(
                    "Nothing was changed. from is \"default\", \"previous\", \"shared\" or \"preset:<name>\".".into(),
                )
            }
        }
        if app.given {
            s.app = app.reduced.clone();
        }
        hold_for_edit(s, id);
        let mut note = proposal_note(s, id);
        if app.given {
            note += &format!(" {}", app_rules::note(s.app.as_ref()));
        }
        return Ok(listing(s, id, snapshot, catalog, Some(&note)));
    }
    let current = effective(s, id).clone();
    let (current_surface, _) = surface::effective_panel_surface(s, id, &current);
    let whole_tree = params.get("panel").filter(|v| !v.is_null());
    let edits = params.get("edit").filter(|v| !v.is_null());
    let top_panel_surface = params.get("panelSurface");
    let mut tree_reasons = vec![];
    let mut tree_notes = vec![];
    let mut tree_surface: Option<Value> = None;
    let has_layout_keys = LAYOUT_KEYS
        .iter()
        .any(|k| *k != "hud" && !params[*k].is_null())
        || params["hud"]["agents"].is_array();
    let has_tree = whole_tree.is_some() || edits.is_some();
    let mut document = if has_tree {
        if whole_tree.is_some() && edits.is_some() {
            return Err(
                "Nothing was changed. Pass either panel, the whole tree, or edit, steps that change it, not both."
                    .into(),
            );
        }
        let spelled: Vec<&str> = LAYOUT_KEYS
            .iter()
            .copied()
            .filter(|k| *k != "hud" && !params[*k].is_null())
            .collect();
        if !spelled.is_empty() {
            return Err(format!(
                "Nothing was changed. {} spell the layout the older way; with panel or edit, set them in the tree: the panel's spacing, separators, width, countdown and surface, the blocks' and sections' fields, and their order as the children's order.",
                quoted(&spelled)
            ));
        }
        let mut panel = match whole_tree {
            Some(given) => given.clone(),
            None => tree::tree_with_surface(&current, &present, &current_surface),
        };
        if let Some(edits) = edits {
            let (issues, notes) = tree::apply(&mut panel, edits);
            tree_reasons.extend(issues);
            tree_notes = notes;
        }
        let read = tree::layout_from(&panel, &present);
        tree_reasons.extend(read.issues);
        tree_surface = read.surface;
        let mut document = read.layout;
        let mut hud = params["hud"].clone();
        if hud["agents"].is_null() && !current["hud"]["agents"].is_null() {
            if !hud.is_object() {
                hud = json!({});
            }
            hud["agents"] = current["hud"]["agents"].clone();
        }
        if !hud.is_null() {
            document["hud"] = hud;
        }
        document
    } else if has_layout_keys {
        let mut document = Value::Object(
            arguments
                .iter()
                .filter(|(k, _)| LAYOUT_KEYS.contains(&k.as_str()))
                .map(|(k, v)| (k.clone(), v.clone()))
                .collect(),
        );
        tree::carry(&mut document, &current);
        document
    } else {
        current.clone()
    };
    let name = screen_name(s, id, false);
    let held = [canonical(effective(s, id)), canonical(saved_layout(s, id))];
    let projects = rules::project_match(&document["sessions"]["projects"], snapshot, &held);
    let mut reasons = tree_reasons;
    // Validate panel surface (either top-level panelSurface or root panel.surface)
    let panel_surface_given = match (top_panel_surface, &tree_surface) {
        (Some(top), Some(tree_s))
            if !top.is_null() && !same(tree_s, &Value::Object(current_surface.clone())) =>
        {
            reasons.push("Pass either panelSurface or panel.surface, not both.".into());
            None
        }
        (Some(top), _) => {
            reasons.extend(surface::misreadings(
                SurfaceKind::Panel,
                "panelSurface",
                top,
            ));
            Some(top.clone())
        }
        (None, Some(tree_s)) => {
            reasons.extend(surface::misreadings(
                SurfaceKind::Panel,
                "panel.surface",
                tree_s,
            ));
            Some(tree_s.clone())
        }
        (None, None) => None,
    };
    if has_tree || has_layout_keys {
        reasons.extend(rules::misreadings(&document));
        reasons.extend(rules::issues(&document, &present, &held));
        reasons.extend(rules::filter_issues(&document, snapshot, checked, &held));
        reasons.extend(projects.issues.iter().cloned());
    } else if !params["hud"].is_null() {
        reasons.extend(style_rules::misreadings(&params["hud"]));
    }
    let style = style_rules::proposal(
        &params["hud"],
        id,
        screen.as_ref(),
        s,
        &name,
        &attached_list(s),
    );
    reasons.extend(style.reasons.iter().cloned());
    let (available, whose) = hud_agents(s, id, style.mode.as_deref(), snapshot);
    if has_tree || has_layout_keys {
        reasons.extend(rules::hud_issues(&document, &available, &whose, &held));
    }
    reasons.extend(app.reasons.iter().cloned());
    let preset_name = match params.get("presetName").filter(|v| !v.is_null()) {
        None => None,
        Some(Value::String(name))
            if !name.trim().is_empty()
                && name.trim().chars().count() <= 40
                && !name.contains(':')
                && !name.chars().any(char::is_control) =>
        {
            Some(name.trim().to_owned())
        }
        Some(_) => {
            reasons.push(
                "presetName is a non-empty string up to 40 characters without colons.".into(),
            );
            None
        }
    };
    if !reasons.is_empty() {
        return Err(refusal(reasons));
    }
    let style_alone = style_rules::gives_style_alone(arguments);
    let app_alone = app_rules::gives_app_alone(arguments);
    let surface_only = panel_surface_given.is_some()
        && !has_layout_keys
        && (!has_tree || {
            let asked_layout = rules::reduced(&normalize_layout(&document)?, &present);
            let cur_layout = rules::reduced(&canonical(&current), &present);
            same(&asked_layout, &cur_layout)
        });
    if !style_alone && !app_alone && !surface_only && (has_tree || has_layout_keys) {
        if document["sessions"]["projects"].is_array() {
            document["sessions"]["projects"] = json!(projects.ids);
        }
        let asked = rules::reduced(&normalize_layout(&document)?, &present);
        if id == "all" {
            propose_shared(s, asked, &present);
        } else {
            let choice = choice(s, id, &asked, &present);
            propose_choice(s, id, choice);
        }
    }
    if let Some(ps) = &panel_surface_given {
        propose_panel_surface(s, id, ps);
    }
    if !app_alone && !params["hud"].is_null() {
        propose_style(s, id, &style);
    }
    if let Some(preset_name) = &preset_name {
        s.preset_names.insert(id.into(), preset_name.clone());
    }
    if app.given {
        s.app = app.reduced.clone();
    }
    if style_alone && panel_surface_given.is_none() {
        s.holds.remove(id);
    } else if !app_alone {
        hold_for_edit(s, id);
    }
    if app_alone {
        let note = format!(
            "{} A call with only app leaves every layout and every screen's HUD style as it is.",
            app_rules::note(s.app.as_ref())
        );
        return Ok(listing(s, id, snapshot, catalog, Some(&note)));
    }
    let mut note = proposal_note(s, id);
    if let Some(preset_name) = &preset_name {
        note += &format!(" Saving this draft also saves the preset \"{preset_name}\".");
    }
    for added in &tree_notes {
        note += &format!(" {added}");
    }
    if style.placed_clear {
        note += " The dock it becomes starts at position 0, the top left, clear of the notch, as Settings places one; another position can be proposed once the user has saved it.";
    }
    for (given, id) in &projects.paths {
        note += &format!(
            " \"{given}\" names the project \"{id}\", which sessions.projects lists by that id."
        );
    }
    if style_alone && panel_surface_given.is_none() {
        note += &format!(
            " The layout of the panel on {name} is unchanged: a call with only hud style fields leaves the layout as it is."
        );
    }
    if app.given {
        note += &format!(" {}", app_rules::note(s.app.as_ref()));
    }
    Ok(listing(s, id, snapshot, catalog, Some(&note)))
}
