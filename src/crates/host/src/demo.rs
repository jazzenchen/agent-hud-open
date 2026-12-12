//! `--demo` shows agent-hud-native-open's sample through the real Core
//! (`Runtime::demo`); `--demo-script <name|file>` plays a timed scenario in
//! it, a built-in one by name (`showcase`) or a JSON file, and implies
//! `--demo`. The player wakes for each step, plays it under the collection
//! gate, republishes, and tells the HUD when a step opens or closes the panel.
use crate::service::{wake_collector, Service, REQUEST};
use agent_hud_runtime::DemoScript;
use std::{
    sync::{Arc, PoisonError},
    time::Duration,
};
use tauri::{Emitter, Manager};

/// Whether this launch shows the demo.
pub(crate) fn wanted(arguments: &[String]) -> bool {
    arguments
        .iter()
        .any(|argument| argument == "--demo" || argument == "--demo-script")
}

/// The demo leaves the person's own agents alone: it shows a sample, so what
/// would write into Claude Code, DeepSeek Harness or another client (a
/// plugin, the HUD tools, its hooks) is refused there, as the settings that
/// reach outside its folder are (`requests`). Everything in the host that
/// changes a client asks here before it does: a demo keeps its files in the
/// app's own data folder, so a plugin it installed would report to a folder
/// the product running beside it does not read.
pub(crate) fn leaves_clients_alone(app: &tauri::AppHandle) -> Result<(), String> {
    refusal(app.state::<crate::AppState>().demo)
}

fn refusal(demo: bool) -> Result<(), String> {
    if demo {
        return Err(agent_hud_runtime::l10n::tr(
            "The demo leaves this setting alone.",
        ));
    }
    Ok(())
}

/// The script `--demo-script` names, if any.
pub(crate) fn script(arguments: &[String]) -> Result<Option<DemoScript>, String> {
    let Some(at) = arguments
        .iter()
        .position(|argument| argument == "--demo-script")
    else {
        return Ok(None);
    };
    let name = arguments
        .get(at + 1)
        .ok_or("--demo-script needs a name or a file")?;
    DemoScript::named(name).map(Some)
}

fn now() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |elapsed| elapsed.as_millis() as i64)
}

/// Plays the demo's script for as long as the app runs.
pub(crate) fn play(app: tauri::AppHandle, service: &Service) {
    let backend = Arc::downgrade(&service.backend);
    let wake = Arc::clone(&service.wake);
    let collection = Arc::clone(&service.collection);
    let _ = std::thread::Builder::new()
        .name("agenthud-demo".into())
        .spawn(move || loop {
            let next = {
                let Some(backend) = backend.upgrade() else {
                    return;
                };
                let backend = backend.lock().unwrap_or_else(PoisonError::into_inner);
                backend.runtime.demo_next_at()
            };
            let Some(next) = next else { return };
            std::thread::sleep(Duration::from_millis((next - now()).max(0) as u64));
            let panels = {
                let _turn = collection.lock().unwrap_or_else(PoisonError::into_inner);
                let Some(backend) = backend.upgrade() else {
                    return;
                };
                let mut backend = backend.lock().unwrap_or_else(PoisonError::into_inner);
                match backend.runtime.demo_play(now()) {
                    Ok(panels) => panels,
                    Err(error) => {
                        eprintln!("Demo step failed: {error}");
                        Vec::new()
                    }
                }
            };
            wake_collector(&wake, REQUEST);
            for open in panels {
                let _ = app.emit("demo:panel", open);
            }
        });
}

#[cfg(test)]
mod tests {
    #[test]
    fn only_the_demo_refuses_to_change_a_client() {
        assert!(super::refusal(true).is_err());
        assert!(super::refusal(false).is_ok());
    }
}
