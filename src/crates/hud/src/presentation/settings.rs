//! What Settings and the panel write: a screen's settings (or `"all"` defaults),
//! a source's, a layout, panel/HUD surfaces, and Save, Discard and hold.
use super::*;
use crate::presentation::surface::{self, SurfaceKind};

impl Presentation {
    pub fn update(&self, params: Value) -> Result<Value, String> {
        let mut s = self.state.lock().unwrap_or_else(PoisonError::into_inner);
        let checkpoint = s.clone();
        let before = s.saved.clone();
        let id = params["screen"].as_str().unwrap_or("all");
        let patch = object(&params["patch"], "patch")?;
        if patch.keys().any(|key| panel_keys::panel_key(key)) {
            let mut layout = if id == "all" {
                s.saved.shared_layout.clone()
            } else {
                s.saved
                    .layouts
                    .get(id)
                    .cloned()
                    .unwrap_or_else(|| s.saved.shared_layout.clone())
            };
            panel_keys::panel_patch(&mut layout, patch);
            layout = rules::normalize_layout(&layout).unwrap_or(json!({}));
            if id == "all" {
                s.saved.shared_layout = layout;
            } else {
                s.saved.layouts.insert(id.into(), layout);
            }
            s.layouts.remove(id);
        }
        if let Some(ps) = patch.get("panelSurface") {
            if id == "all" {
                if ps.is_null() {
                    s.saved.shared_panel_surface.clear();
                } else {
                    let norm = surface::normalize(SurfaceKind::Panel, ps, true);
                    surface::apply_patch(&mut s.saved.shared_panel_surface, &norm);
                }
            } else if ps.is_null() {
                s.saved.panel_surfaces.remove(id);
            } else {
                let norm = surface::normalize(SurfaceKind::Panel, ps, true);
                let target = s
                    .saved
                    .panel_surfaces
                    .entry(id)
                    .or_insert(json!({}))
                    .as_object_mut()
                    .unwrap();
                surface::apply_patch(target, &norm);
                if target.is_empty() {
                    s.saved.panel_surfaces.remove(id);
                }
            }
            s.panel_surfaces.remove(id);
        }
        if id != "all" && patch.get("resetHudOverrides") == Some(&json!(true)) {
            if let Some(screen) = s.saved.screens.get_mut(id).and_then(Value::as_object_mut) {
                screen.retain(|k, _| {
                    style_rules::PHYSICAL_STORED.contains(&k.as_str())
                        || PRESENCE.contains(&k.as_str())
                });
            }
            s.styles.remove(id);
        }
        let mut style_patch = Map::new();
        for (k, v) in patch {
            clear_app_field(&mut s, k);
            if HARDWARE.contains(&k.as_str())
                || panel_keys::panel_key(k)
                || matches!(k.as_str(), "panelSurface" | "resetHudOverrides")
            {
                continue;
            }
            if GLOBAL.contains(&k.as_str()) {
                s.saved.global.insert(k.clone(), v.clone());
            } else if k == "hudSurface" {
                if v.is_null() {
                    style_patch.insert(k.clone(), Value::Null);
                } else {
                    let norm = surface::normalize(SurfaceKind::Hud, v, true);
                    style_patch.insert(k.clone(), Value::Object(norm));
                }
                // The older dockTransparency follows, cleared with it too.
                if !patch.contains_key("dockTransparency") {
                    if let Some(mirror) = surface::dock_transparency_mirror(v) {
                        style_patch.insert("dockTransparency".into(), mirror);
                    }
                }
            } else {
                if id == "all" && style_rules::PHYSICAL_STORED.contains(&k.as_str()) {
                    continue;
                }
                style_patch.insert(k.clone(), v.clone());
            }
        }
        if !style_patch.contains_key("floatingPosition")
            && (style_patch.contains_key("edge") || style_patch.contains_key("offset"))
        {
            style_patch.insert("floatingPosition".into(), Value::Null);
        }
        if !style_patch.is_empty() {
            if id == "all" {
                merge_style_patch(&mut s.saved.screen_defaults, &style_patch);
                s.styles.remove("all");
            } else {
                let target = s
                    .saved
                    .screens
                    .entry(id)
                    .or_insert(json!({}))
                    .as_object_mut()
                    .unwrap();
                merge_style_patch(target, &style_patch);
                s.styles.remove(id);
                s.holds.remove(id);
            }
        } else if id != "all" {
            s.holds.remove(id);
        }
        if let Err(error) = self.persist(&mut s, before) {
            *s = checkpoint;
            return Err(error);
        }
        Ok(Self::view_of(&mut s))
    }

    pub fn source_update(&self, params: Value) -> Result<Value, String> {
        let mut s = self.state.lock().unwrap_or_else(PoisonError::into_inner);
        let checkpoint = s.clone();
        let before = s.saved.clone();
        let source = params["source"].as_str().ok_or("Source is required")?;
        let patch = object(&params["patch"], "patch")?;
        if let Some(chosen) = s.saved.sources.get(source).cloned() {
            for client in agent_hud_core::split::family(source).iter().skip(1) {
                s.saved
                    .sources
                    .entry(client.id)
                    .or_insert_with(|| chosen.clone());
            }
        }
        let target = s
            .saved
            .sources
            .entry(source)
            .or_insert(json!({}))
            .as_object_mut()
            .unwrap();
        merge(target, patch);
        live_status::choose(target, patch.keys().map(String::as_str));
        if let Err(error) = self.persist(&mut s, before) {
            *s = checkpoint;
            return Err(error);
        }
        Ok(Self::view_of(&mut s))
    }

    pub fn set_layout(&self, params: Value) -> Result<Value, String> {
        let mut s = self.state.lock().unwrap_or_else(PoisonError::into_inner);
        let checkpoint = s.clone();
        let before = s.saved.clone();
        let screen = params["screen"].as_str().unwrap_or("all");
        let layout = rules::normalize_layout(params.get("layout").unwrap_or(&json!({})))?;
        if screen == "all" {
            s.saved.shared_layout = layout;
        } else {
            s.saved.layouts.insert(screen.into(), layout);
        }
        s.layouts.remove(screen);
        s.holds.remove(screen);
        if let Err(error) = self.persist(&mut s, before) {
            *s = checkpoint;
            return Err(error);
        }
        Ok(Self::view_of(&mut s))
    }

    pub fn save_panel_with(
        &self,
        screen: &str,
        commit: impl FnOnce(&Value) -> Result<(), String>,
    ) -> Result<Value, String> {
        let mut s = self.state.lock().unwrap_or_else(PoisonError::into_inner);
        let checkpoint = s.clone();
        let before = s.saved.clone();
        let patch = s
            .app
            .as_ref()
            .map(app_rules::app_settings)
            .unwrap_or(json!({}));
        commit(&patch)?;
        let scope = if s.layouts.contains_key(screen) {
            screen
        } else {
            "all"
        };
        if let Some(layout) = s.layouts.remove(scope) {
            if scope == "all" {
                s.saved.shared_layout = layout;
            } else if layout.is_null() {
                s.saved.layouts.remove(scope);
            } else {
                s.saved.layouts.insert(scope.into(), layout);
            }
        }
        // Commit shared `"all"` panel surface & HUD defaults if drafted, then screen overrides.
        if let Some(Value::Object(shared_ps)) = s.panel_surfaces.remove("all") {
            surface::apply_patch(&mut s.saved.shared_panel_surface, &shared_ps);
        }
        if screen != "all" {
            if let Some(ps) = s.panel_surfaces.remove(screen) {
                if ps.is_null() {
                    s.saved.panel_surfaces.remove(screen);
                } else if let Some(ps_map) = ps.as_object() {
                    let target = s
                        .saved
                        .panel_surfaces
                        .entry(screen)
                        .or_insert(json!({}))
                        .as_object_mut()
                        .unwrap();
                    surface::apply_patch(target, ps_map);
                    if target.is_empty() {
                        s.saved.panel_surfaces.remove(screen);
                    }
                }
            }
        }
        if let Some(Value::Object(all_style)) = s.styles.remove("all") {
            merge_style_patch(&mut s.saved.screen_defaults, &all_style);
        }
        if screen != "all" {
            if let Some(Value::Object(style)) = s.styles.remove(screen) {
                let target = s
                    .saved
                    .screens
                    .entry(screen)
                    .or_insert(json!({}))
                    .as_object_mut()
                    .unwrap();
                merge_style_patch(target, &style);
            }
        }
        if let Some(name) = s
            .preset_names
            .remove(screen)
            .or_else(|| s.preset_names.remove(scope))
            .or_else(|| s.preset_names.remove("all"))
        {
            // The layout this screen shows once the drafts are in: its own
            // where it has one, whether or not this Save changed it.
            let layout = s
                .saved
                .layouts
                .get(screen)
                .filter(|_| screen != "all")
                .cloned()
                .unwrap_or_else(|| s.saved.shared_layout.clone());
            let (effective_ps, _) = surface::effective_panel_surface(&s, screen, &layout);
            let has_notch = s
                .screens
                .iter()
                .find(|v| v["id"] == screen)
                .is_some_and(|v| v["hasNotch"] == true);
            let hud = style_rules::inheritable_snapshot(&s, screen, has_notch);
            let mut entry = Map::new();
            entry.insert("layout".into(), layout);
            if !effective_ps.is_empty() {
                entry.insert("panelSurface".into(), Value::Object(effective_ps));
            }
            if hud.as_object().is_some_and(|m| !m.is_empty()) {
                entry.insert("hud".into(), hud);
            }
            s.saved.presets.insert(name, Value::Object(entry));
        }
        if let Some(app) = s.app.take() {
            app_rules::save_global_app(&mut s.saved.global, &app);
        }
        s.holds.remove(screen);
        if let Err(error) = self.persist(&mut s, before) {
            *s = checkpoint;
            return Err(error);
        }
        Ok(Self::view_of(&mut s))
    }

    pub fn discard_panel(&self, screen: &str) -> Value {
        let mut s = self.state.lock().unwrap_or_else(PoisonError::into_inner);
        let scope = if s.layouts.contains_key(screen) {
            screen
        } else {
            "all"
        };
        s.layouts.remove(scope);
        s.panel_surfaces.remove(screen);
        s.panel_surfaces.remove("all");
        s.styles.remove(screen);
        s.styles.remove("all");
        s.preset_names.remove(screen);
        s.preset_names.remove(scope);
        s.preset_names.remove("all");
        s.app = None;
        s.holds.remove(screen);
        s.revision = s.revision.wrapping_add(1);
        Self::view_of(&mut s)
    }

    pub fn release_hold(&self, screen: &str) -> Value {
        let mut s = self.state.lock().unwrap_or_else(PoisonError::into_inner);
        s.holds.remove(screen);
        Self::view_of(&mut s)
    }
}
