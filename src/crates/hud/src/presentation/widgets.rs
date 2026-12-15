//! Persistent macOS Desktop Widgets saved from any HUD panel (including an
//! active draft), with one-click restore back to any screen's HUD or the
//! shared default ("all").
use super::{rules::normalize_layout, surface::effective_panel_surface, *};

impl Presentation {
    /// Snapshot the panel currently shown on `screen` (drafts included) as a
    /// new persistent desktop widget.
    pub fn create_widget(&self, params: Value) -> Result<(Value, Value), String> {
        let mut s = self.state.lock().unwrap_or_else(PoisonError::into_inner);
        let checkpoint = s.clone();
        let before = s.saved.clone();
        let screen = params["screen"].as_str().unwrap_or("all");
        let layout = if let Some(draft) = s.layouts.get(screen).filter(|v| !v.is_null()) {
            draft.clone()
        } else if let Some(own) = s.saved.layouts.get(screen) {
            if !s.layouts.get(screen).is_some_and(Value::is_null) {
                own.clone()
            } else {
                s.layouts
                    .get("all")
                    .cloned()
                    .unwrap_or_else(|| s.saved.shared_layout.clone())
            }
        } else {
            s.layouts
                .get("all")
                .cloned()
                .unwrap_or_else(|| s.saved.shared_layout.clone())
        };
        let normalized_layout = normalize_layout(&layout).unwrap_or_else(|_| json!({}));
        let (effective_surface, _) = effective_panel_surface(&s, screen, &normalized_layout);
        let width = params["width"]
            .as_f64()
            .filter(|w| w.is_finite() && (320.0..=960.0).contains(w))
            .or_else(|| normalized_layout["style"]["width"].as_f64())
            .unwrap_or(520.0);
        let layer = match params["layer"].as_str() {
            Some("floating") => "floating",
            _ => "desktop",
        };
        let index = s.saved.widgets.len() + 1;
        let name = params["name"]
            .as_str()
            .map(str::trim)
            .filter(|n| !n.is_empty())
            .map(|n| n.chars().take(48).collect::<String>())
            .unwrap_or_else(|| format!("Widget {index}"));
        let id = params["id"]
            .as_str()
            .map(str::trim)
            .filter(|v| !v.is_empty())
            .map(str::to_owned)
            .unwrap_or_else(|| format!("w-{}-{}", now(), index));
        let mut widget = json!({
            "id": id,
            "name": name,
            "layout": normalized_layout,
            "panelSurface": Value::Object(effective_surface),
            "width": width,
            "layer": layer,
            "sourceScreen": screen,
            "createdAt": now(),
        });
        if let Some(x) = params["x"].as_f64().filter(|v| v.is_finite()) {
            widget["x"] = json!(x);
        }
        if let Some(y) = params["y"].as_f64().filter(|v| v.is_finite()) {
            widget["y"] = json!(y);
        }
        s.saved.widgets.push(widget.clone());
        if let Err(error) = self.persist(&mut s, before) {
            *s = checkpoint;
            return Err(error);
        }
        Ok((widget, Self::view_of(&mut s)))
    }

    /// Update a saved desktop widget's placement, layer or label.
    pub fn update_widget(&self, params: Value) -> Result<(Value, Value), String> {
        let id = params["id"].as_str().ok_or("Widget id is required")?;
        let mut s = self.state.lock().unwrap_or_else(PoisonError::into_inner);
        let checkpoint = s.clone();
        let before = s.saved.clone();
        let widget = s
            .saved
            .widgets
            .iter_mut()
            .find(|w| w["id"] == id)
            .ok_or_else(|| format!("No desktop widget has id \"{id}\""))?;
        if let Some(name) = params["name"]
            .as_str()
            .map(str::trim)
            .filter(|n| !n.is_empty())
        {
            widget["name"] = json!(name.chars().take(48).collect::<String>());
        }
        if let Some(x) = params["x"].as_f64().filter(|v| v.is_finite()) {
            widget["x"] = json!(x);
        }
        if let Some(y) = params["y"].as_f64().filter(|v| v.is_finite()) {
            widget["y"] = json!(y);
        }
        if let Some(w) = params["width"]
            .as_f64()
            .filter(|v| v.is_finite() && (320.0..=960.0).contains(v))
        {
            widget["width"] = json!(w);
        }
        if let Some(layer) = params["layer"]
            .as_str()
            .filter(|l| matches!(*l, "desktop" | "floating"))
        {
            widget["layer"] = json!(layer);
        }
        let updated = widget.clone();
        if let Err(error) = self.persist(&mut s, before) {
            *s = checkpoint;
            return Err(error);
        }
        Ok((updated, Self::view_of(&mut s)))
    }

    /// Remove a saved desktop widget.
    pub fn delete_widget(&self, id: &str) -> Result<Value, String> {
        let mut s = self.state.lock().unwrap_or_else(PoisonError::into_inner);
        let checkpoint = s.clone();
        let before = s.saved.clone();
        let count_before = s.saved.widgets.len();
        s.saved.widgets.retain(|w| w["id"] != id);
        if s.saved.widgets.len() == count_before {
            return Err(format!("No desktop widget has id \"{id}\""));
        }
        if let Err(error) = self.persist(&mut s, before) {
            *s = checkpoint;
            return Err(error);
        }
        Ok(Self::view_of(&mut s))
    }

    /// One-click restore: apply a desktop widget's layout and panel surface
    /// onto `targetScreen` ("all" or a concrete screen key) and persist it.
    pub fn restore_widget(&self, params: Value) -> Result<Value, String> {
        let id = params["id"].as_str().ok_or("Widget id is required")?;
        let target = params["targetScreen"]
            .as_str()
            .or_else(|| params["screen"].as_str())
            .unwrap_or("all");
        let mut s = self.state.lock().unwrap_or_else(PoisonError::into_inner);
        let checkpoint = s.clone();
        let before = s.saved.clone();
        let widget = s
            .saved
            .widgets
            .iter()
            .find(|w| w["id"] == id)
            .cloned()
            .ok_or_else(|| format!("No desktop widget has id \"{id}\""))?;
        let layout = normalize_layout(widget.get("layout").unwrap_or(&json!({})))?;
        let ps = surface::normalize(
            surface::SurfaceKind::Panel,
            widget.get("panelSurface").unwrap_or(&json!({})),
            false,
        );
        if target == "all" {
            s.saved.shared_layout = layout;
            s.saved.shared_panel_surface = ps;
            s.layouts.remove("all");
            s.panel_surfaces.remove("all");
        } else {
            s.saved.layouts.insert(target.into(), layout);
            if ps.is_empty() {
                s.saved.panel_surfaces.remove(target);
            } else {
                s.saved
                    .panel_surfaces
                    .insert(target.into(), Value::Object(ps));
            }
            s.layouts.remove(target);
            s.panel_surfaces.remove(target);
            s.holds.remove(target);
        }
        if let Err(error) = self.persist(&mut s, before) {
            *s = checkpoint;
            return Err(error);
        }
        Ok(Self::view_of(&mut s))
    }

    pub fn widgets(&self) -> Vec<Value> {
        self.state
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .saved
            .widgets
            .clone()
    }
}
