//! The clipboard bubble and its window: the latest copy, the draft the
//! person gathers from copies, and sending it into a Claude Code, Codex or
//! DeepSeek Harness session, or a new one, as their own words.
//!
//! The watch reads the clipboard's change counter and the kinds of data a
//! copy holds, never its content; the content is read when the person points
//! at the bubble. Every HUD window draws the same state, sent as `hud:inspect`
//! with each change. Pictures are kept in `~/.agenthud/tmp` for a week, long
//! enough for the session they went to to read them; the last place chosen is
//! kept in the data folder's `inspect` folder.
mod browser;
mod clipboard;
mod commands;
mod compose;
mod content;
mod draft;
mod hosts;
pub(crate) mod marking;
mod page;
mod shortcut;
mod target;
pub(crate) mod thumbnail;
mod watch;

pub(crate) use browser::relay;
pub(crate) use commands::*;
#[cfg(not(target_os = "windows"))]
pub(crate) use hosts::host_folders;
pub(crate) use shortcut::Shortcut;
// The shortcut's callback, on the systems that hold one (`shell::CLIP_SHORTCUT`).
#[allow(unused_imports)]
pub(crate) use watch::summon;

use crate::activity;
use draft::Draft;
use serde_json::Value;
use std::{
    path::PathBuf,
    sync::{mpsc, Mutex, PoisonError},
    thread::JoinHandle,
};
use tauri::Manager;

/// The event every HUD window draws the clipboard window from.
const EVENT: &str = "hud:inspect";
/// How long a sent picture is kept.
const KEEP_DAYS: u64 = 7;

pub(crate) struct Inspect {
    draft: Mutex<Draft>,
    /// Where the last place chosen is kept.
    folder: PathBuf,
    /// Where copied pictures are kept.
    pictures: PathBuf,
    watch: Mutex<Option<(mpsc::Sender<()>, JoinHandle<()>)>>,
    /// The socket the browser extension's relay speaks to.
    browser: Mutex<Option<agent_hud_runtime::local_tools::Server>>,
}

/// Starts the window's owner in the app's data folder; the demo keeps a
/// folder of its own and watches no clipboard.
pub(crate) fn install(app: &tauri::AppHandle, demo: bool) -> Result<(), String> {
    let data = agent_hud_runtime::local_tools_directory()?;
    let folder = data.join(if demo { "demo-inspect" } else { "inspect" });
    let pictures = if demo {
        folder.clone()
    } else {
        agent_hud_runtime::home_directory()?
            .join(".agenthud")
            .join("tmp")
    };
    content::prune(&pictures, KEEP_DAYS);
    app.manage(Inspect {
        draft: Mutex::new(Draft::default()),
        folder,
        pictures,
        watch: Mutex::new((!demo).then(|| watch::start(app.clone())).flatten()),
        browser: Mutex::new(None),
    });
    if !demo {
        if let Some(presentation) = app.try_state::<agent_hud_hud::presentation::Presentation>() {
            let view = presentation.view();
            app.state::<Inspect>().apply_browser(app, &view, true);
            shortcut::apply(app, &view);
        }
    }
    Ok(())
}

/// The display settings changed: the shortcut follows them.
pub(crate) fn settings_changed(app: &tauri::AppHandle, view: &Value) {
    if let Some(inspect) = app.try_state::<Inspect>() {
        if crate::demo::leaves_clients_alone(app).is_ok() {
            inspect.apply_browser(app, view, false);
        }
        if inspect.watch_running() {
            shortcut::apply(app, view);
        }
    }
}

/// Stops the clipboard watch as the app quits.
pub(crate) fn shutdown(app: &tauri::AppHandle) {
    if let Some(inspect) = app.try_state::<Inspect>() {
        inspect.stop();
    }
}

impl Inspect {
    pub(crate) fn view(&self) -> Value {
        self.lock().view()
    }

    /// Changes the state and tells every HUD window.
    fn change<T>(&self, app: &tauri::AppHandle, edit: impl FnOnce(&mut Draft) -> T) -> T {
        let (out, view) = {
            let mut draft = self.lock();
            let out = edit(&mut draft);
            (out, draft.view())
        };
        activity::publish(app, EVENT, &view);
        out
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, Draft> {
        self.draft.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The clipboard is watched: not in the demo, nor where it cannot be.
    fn watch_running(&self) -> bool {
        self.watch
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .is_some()
    }

    fn apply_browser(&self, app: &tauri::AppHandle, view: &Value, startup: bool) {
        let enabled = hosts::enabled(view);
        let mut server = self.browser.lock().unwrap_or_else(PoisonError::into_inner);
        if !startup && enabled == server.is_some() {
            return;
        }
        if enabled {
            let Ok(data) = agent_hud_runtime::local_tools_directory() else {
                return;
            };
            *server = browser::listen(app, &data);
        } else {
            *server = None;
        }
        hosts::apply(server.is_some());
    }

    pub(crate) fn stop(&self) {
        let watch = self
            .watch
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .take();
        if let Some((stop, thread)) = watch {
            let _ = stop.send(());
            let _ = thread.join();
        }
        self.browser
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .take();
    }
}
