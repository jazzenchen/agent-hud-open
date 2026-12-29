//! One durable presentation owner for all windows and MCP. Drafts and edit holds
//! are memory-only; a tool cannot turn its proposal into the user's saved choice.
mod app_rules;
mod import;
mod live_status;
mod panel_keys;
mod rules;
mod settings;
mod simple_style;
mod style_rules;
mod surface;
mod tools;
mod tree;
pub use rules::{mark, resting_agents, QUEUE};
use serde::{Deserialize, Serialize};
use serde_json::{json, Map, Value};
pub use simple_style::{simple_style, SIMPLE_STYLES};
use std::{
    collections::HashMap,
    fs,
    path::PathBuf,
    sync::{LazyLock, Mutex, PoisonError},
    time::{SystemTime, UNIX_EPOCH},
};
pub use style_rules::screen_mode;
static DEFAULTS: LazyLock<Map<String, Value>> = LazyLock::new(|| {
    serde_json::from_str(include_str!("../../../packages/protocol/hud-defaults.json"))
        .expect("checked-in defaults")
});
const GLOBAL: &[&str] = &[
    "botLogos",
    "hoverDelayMs",
    "collapseDelayMs",
    "messageFadeSeconds",
    "browserIntegration",
    "clipboardBubble",
    "clipboardFadeSeconds",
    "clipboardShortcut",
    "requiresOptionToOpen",
    "openImmediatelyAtTop",
    "animations",
    // The glass switch, on trial under Settings → Experimental: one for
    // every screen while glass is tried through (the page's globalKeys).
    "clearGlass",
    "glassStyle",
    "glassFollowsSystem",
    "windowTransparency",
];
/// A display setting's value before the person sets it.
pub fn global_default(key: &str) -> Option<Value> {
    DEFAULTS.get(key).cloned()
}
const HARDWARE: &[&str] = &["monitorIndex", "hasNotch", "notchWidth", "notchHeight"];
/// Physical settings never inherit from "all". Presence is only edited in
/// Settings. Neither group is a style override that "Follow All screens"
/// resets, so the button and the presentation owner share this definition.
#[derive(Deserialize)]
struct ScreenFields<'a> {
    #[serde(borrow)]
    physical: Vec<&'a str>,
    #[serde(borrow)]
    presence: Vec<&'a str>,
}
static SCREEN_FIELDS: LazyLock<ScreenFields<'static>> = LazyLock::new(|| {
    serde_json::from_str(include_str!(
        "../../../packages/protocol/hud-screen-fields.json"
    ))
    .expect("checked-in HUD screen fields")
});
fn keep_on_style_reset(key: &str) -> bool {
    SCREEN_FIELDS.physical.contains(&key) || SCREEN_FIELDS.presence.contains(&key)
}
#[derive(Clone, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct Saved {
    version: u8,
    global: Map<String, Value>,
    screens: Map<String, Value>,
    screen_defaults: Map<String, Value>,
    shared_layout: Value,
    layouts: Map<String, Value>,
    #[serde(default)]
    shared_panel_surface: Map<String, Value>,
    #[serde(default)]
    panel_surfaces: Map<String, Value>,
    sources: Map<String, Value>,
    #[serde(default)]
    presets: Map<String, Value>,
}
impl Default for Saved {
    fn default() -> Self {
        Self {
            version: 3,
            global: Map::new(),
            screens: Map::new(),
            screen_defaults: Map::new(),
            shared_layout: json!({}),
            layouts: Map::new(),
            shared_panel_surface: Map::new(),
            panel_surfaces: Map::new(),
            sources: Map::new(),
            presets: Map::new(),
        }
    }
}
#[derive(Clone)]
struct State {
    saved: Saved,
    previous: Option<Saved>,
    initialized: bool,
    revision: u64,
    layouts: HashMap<String, Value>,
    panel_surfaces: HashMap<String, Value>,
    styles: HashMap<String, Value>,
    preset_names: HashMap<String, String>,
    app: Option<Value>,
    holds: HashMap<String, i64>,
    screens: Vec<Value>,
    /// The menu bar's Hide notch glow, for every screen until the app quits
    /// (Open's `UsageStore.glowHidden`).
    glow_hidden: bool,
    /// Session-only HUD visibility override, reset on next launch (never written to disk).
    hud_visible: Option<bool>,
}
pub struct Presentation {
    path: PathBuf,
    state: Mutex<State>,
}
fn now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as i64
}
fn object<'a>(value: &'a Value, label: &str) -> Result<&'a Map<String, Value>, String> {
    value
        .as_object()
        .ok_or_else(|| format!("{label} must be an object"))
}
fn merge(target: &mut Map<String, Value>, patch: &Map<String, Value>) {
    for (k, v) in patch {
        target.insert(k.clone(), v.clone());
    }
}
/// Merge a HUD style patch into `target`, deep-merging `hudSurface` and
/// treating `null` values as clearing an override back to defaults.
pub(super) fn merge_style_patch(target: &mut Map<String, Value>, patch: &Map<String, Value>) {
    // A free drop carries its edge fallback too. Only an edge placement on
    // its own replaces the free position, in Settings and in a draft or Save.
    if !patch.contains_key("floatingPosition")
        && (patch.contains_key("edge") || patch.contains_key("offset"))
    {
        target.remove("floatingPosition");
    }
    for (k, v) in patch {
        if k == "hudSurface" {
            if v.is_null() {
                target.remove(k);
            } else if let Some(s_patch) = v.as_object() {
                let mut current = target
                    .get(k)
                    .and_then(Value::as_object)
                    .cloned()
                    .unwrap_or_default();
                surface::apply_patch(&mut current, s_patch);
                if current.is_empty() {
                    target.remove(k);
                } else {
                    target.insert(k.clone(), Value::Object(current));
                }
            }
        } else if v.is_null() {
            target.remove(k);
        } else {
            target.insert(k.clone(), v.clone());
        }
    }
}
/// A direct Settings edit supersedes only that setting of an app draft.
fn clear_app_field(s: &mut State, key: &str) -> bool {
    let Some((field, ..)) = app_rules::SAVED_AS
        .iter()
        .find(|(_, saved, _)| *saved == key)
    else {
        return false;
    };
    let Some(draft) = s.app.as_mut().and_then(Value::as_object_mut) else {
        return false;
    };
    let changed = if let Some(field) = field.strip_prefix("hover.") {
        if let Some(hover) = draft.get_mut("hover").and_then(Value::as_object_mut) {
            let removed = hover.remove(field).is_some();
            if hover.is_empty() {
                draft.remove("hover");
            }
            removed
        } else {
            false
        }
    } else {
        draft.remove(*field).is_some()
    };
    if draft.is_empty() {
        s.app = None;
    }
    changed
}
impl Presentation {
    pub fn new(directory: PathBuf) -> Result<Self, String> {
        let path = directory.join("presentation.json");
        let initialized = path.exists();
        let mut saved: Saved = if initialized {
            serde_json::from_slice(&fs::read(&path).map_err(|e| e.to_string())?)
                .map_err(|e| format!("Display preferences: {e}"))?
        } else {
            Saved::default()
        };
        live_status::forget_defaults(&mut saved.sources);
        surface::migrate(&mut saved);
        Ok(Self {
            path,
            state: Mutex::new(State {
                saved,
                previous: None,
                initialized,
                revision: 0,
                layouts: HashMap::new(),
                panel_surfaces: HashMap::new(),
                styles: HashMap::new(),
                preset_names: HashMap::new(),
                app: None,
                holds: HashMap::new(),
                screens: vec![],
                glow_hidden: false,
                hud_visible: None,
            }),
        })
    }
    fn persist(&self, state: &mut State, before: Saved) -> Result<(), String> {
        if let Some(parent) = self.path.parent() {
            fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        let bytes = serde_json::to_vec_pretty(&state.saved).map_err(|e| e.to_string())?;
        let temporary = self.path.with_extension("json.tmp");
        fs::write(&temporary, bytes)
            .and_then(|_| fs::rename(temporary, &self.path))
            .map_err(|e| e.to_string())?;
        state.previous = Some(before);
        state.initialized = true;
        state.revision = state.revision.wrapping_add(1);
        Ok(())
    }

    /// Bumped by every change to the display preferences, the sources'
    /// included, so a host knows when its projection of a snapshot is stale.
    pub fn revision(&self) -> u64 {
        self.state
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .revision
    }

    pub fn view(&self) -> Value {
        let mut state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
        Self::view_of(&mut state)
    }
    fn view_of(s: &mut State) -> Value {
        s.holds.retain(|_, until| *until > now());
        let mut screen_defaults = s.saved.screen_defaults.clone();
        if let Some(patch) = s.styles.get("all").and_then(Value::as_object) {
            merge_style_patch(&mut screen_defaults, patch);
        }
        let mut screens = s.saved.screens.clone();
        for (id, patch) in &s.styles {
            if id == "all" {
                continue;
            }
            if let Some(patch) = patch.as_object() {
                let target = screens
                    .entry(id.clone())
                    .or_insert(json!({}))
                    .as_object_mut()
                    .unwrap();
                merge_style_patch(target, patch);
            }
        }
        let shared = s.layouts.get("all").unwrap_or(&s.saved.shared_layout);
        let mut layouts = s.saved.layouts.clone();
        for (id, value) in &s.layouts {
            if id != "all" {
                if value.is_null() {
                    layouts.remove(id);
                } else {
                    layouts.insert(id.clone(), value.clone());
                }
            }
        }
        let mut shared_panel_surface = s.saved.shared_panel_surface.clone();
        if let Some(patch) = s.panel_surfaces.get("all").and_then(Value::as_object) {
            surface::apply_patch(&mut shared_panel_surface, patch);
        }
        let mut panel_surfaces = s.saved.panel_surfaces.clone();
        for (id, value) in &s.panel_surfaces {
            if id == "all" {
                continue;
            }
            if value.is_null() {
                panel_surfaces.remove(id);
            } else if let Some(patch) = value.as_object() {
                let target = panel_surfaces
                    .entry(id.clone())
                    .or_insert(json!({}))
                    .as_object_mut()
                    .unwrap();
                surface::apply_patch(target, patch);
                if target.is_empty() {
                    panel_surfaces.remove(id);
                }
            }
        }
        let mut draft_layouts: Vec<&String> = s.layouts.keys().collect();
        for key in s.panel_surfaces.keys().chain(s.preset_names.keys()) {
            if !draft_layouts.contains(&key) {
                draft_layouts.push(key);
            }
        }
        json!({
            "revision": s.revision,
            "initialized": s.initialized,
            "glowHidden": s.glow_hidden,
            "sessionHudVisible": s.hud_visible,
            "store": {
                "version": 3,
                "global": s.saved.global,
                "screens": screens,
                "screenDefaults": screen_defaults,
            },
            "sharedLayout": shared,
            "layouts": layouts,
            "sharedPanelSurface": shared_panel_surface,
            "panelSurfaces": panel_surfaces,
            "sources": s.saved.sources,
            "appDraft": s.app,
            "drafts": {
                "layouts": draft_layouts,
                "panelSurfaces": s.panel_surfaces.keys().collect::<Vec<_>>(),
                "styles": s.styles.keys().collect::<Vec<_>>(),
                "app": s.app.is_some(),
            },
            "holds": s.holds,
            "screens": s.screens,
        })
    }

    /// Shows or hides the notch glow.
    pub fn toggle_glow(&self) -> Value {
        let mut s = self.state.lock().unwrap_or_else(PoisonError::into_inner);
        s.glow_hidden = !s.glow_hidden;
        s.revision = s.revision.wrapping_add(1);
        Self::view_of(&mut s)
    }

    /// Temporarily overrides HUD visibility for the current session only.
    /// Passing `None` restores the persisted `hudVisible` setting.
    pub fn set_session_hud_visible(&self, visible: Option<bool>) -> Value {
        let mut s = self.state.lock().unwrap_or_else(PoisonError::into_inner);
        if s.hud_visible != visible {
            s.hud_visible = visible;
            s.revision = s.revision.wrapping_add(1);
        }
        Self::view_of(&mut s)
    }

    pub fn manual_app_edit(&self, key: &str) -> Option<Value> {
        let mut s = self.state.lock().unwrap_or_else(PoisonError::into_inner);
        let mut changed = clear_app_field(&mut s, key);
        if key == "hudVisible" && s.hud_visible.take().is_some() {
            changed = true;
        }
        if !changed {
            return None;
        }
        s.revision = s.revision.wrapping_add(1);
        Some(Self::view_of(&mut s))
    }
    pub fn screens(&self, screens: Vec<Value>) {
        let mut s = self.state.lock().unwrap_or_else(PoisonError::into_inner);
        if s.screens != screens {
            s.screens = screens;
            s.revision = s.revision.wrapping_add(1);
        }
    }

    /// One MCP tool call. `catalog` is the token chart's statistics answer, whose
    /// models and agents a proposal may name, or `{"error": …}` where it could not be
    /// read; nil leaves them unchecked.
    pub fn tool(
        &self,
        name: &str,
        params: Value,
        snapshot: &Value,
        catalog: Option<&Value>,
    ) -> Result<Value, String> {
        tools::call(self, name, params, snapshot, catalog)
    }
}

/// Effective global HUD visibility: a session-only override takes precedence
/// over the persisted `settings.hudVisible` preference until the app restarts.
pub fn effective_hud_visible(view: &Value, snapshot: Option<&Value>) -> bool {
    view["sessionHudVisible"]
        .as_bool()
        .unwrap_or_else(|| snapshot.is_none_or(|s| s["settings"]["hudVisible"] != false))
}

#[cfg(test)]
mod session_visibility_tests {
    use super::*;

    #[test]
    fn session_hud_visibility_stays_in_memory_and_clears_on_settings_edit() {
        let folder = tempfile::tempdir().unwrap();
        let owner = Presentation::new(folder.path().to_path_buf()).unwrap();
        let shown = json!({"settings": {"hudVisible": true}});
        let saved_hidden = json!({"settings": {"hudVisible": false}});

        let initial = owner.view();
        assert!(initial["sessionHudVisible"].is_null());
        assert!(effective_hud_visible(&initial, Some(&shown)));
        assert!(!effective_hud_visible(&initial, Some(&saved_hidden)));
        assert!(effective_hud_visible(&initial, None));

        // Hiding for the session overrides the persisted setting without writing to disk.
        let hidden_view = owner.set_session_hud_visible(Some(false));
        assert_eq!(hidden_view["sessionHudVisible"], json!(false));
        assert!(!effective_hud_visible(&hidden_view, Some(&shown)));
        assert!(!folder.path().join("presentation.json").exists());

        // Reopening (next app launch) resets the session-only override.
        let reopened = Presentation::new(folder.path().to_path_buf()).unwrap();
        assert!(reopened.view()["sessionHudVisible"].is_null());
        assert!(effective_hud_visible(&reopened.view(), Some(&shown)));

        // Showing for the session can also override a persisted hudVisible=false.
        let shown_view = owner.set_session_hud_visible(Some(true));
        assert!(effective_hud_visible(&shown_view, Some(&saved_hidden)));

        // Editing hudVisible in Settings clears the session override immediately.
        let cleared = owner.manual_app_edit("hudVisible").unwrap();
        assert!(cleared["sessionHudVisible"].is_null());
        assert!(!effective_hud_visible(&cleared, Some(&saved_hidden)));
        assert!(owner.manual_app_edit("hudVisible").is_none());
    }
}

#[cfg(test)]
mod tool_tests;

#[cfg(test)]
mod live_status_tests;
