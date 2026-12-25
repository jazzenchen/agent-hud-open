//! Background Windows UIA probe for Gemini Desktop task approval cards.
//! Runs on a worker thread so the collector never blocks the collection gate.
use super::chat::View;
use super::uia;
use std::thread::JoinHandle;

#[derive(Default)]
pub struct GeminiTasks {
    pending: Option<JoinHandle<Option<bool>>>,
}

impl GeminiTasks {
    pub fn look(&mut self, enabled: bool) -> Option<bool> {
        if !enabled || !crate::os::app_running(agent_hud_agents::gemini::BUNDLE) {
            self.pending = None;
            return Some(false);
        }
        if self.pending.as_ref().is_some_and(|job| !job.is_finished()) {
            return None;
        }
        let result = self
            .pending
            .take()
            .and_then(|job| job.join().ok().flatten());
        self.pending = std::thread::Builder::new()
            .name("gemini-task-win".into())
            .spawn(probe)
            .ok();
        result
    }
}

fn probe() -> Option<bool> {
    let hwnd = super::main_window().ok()?;
    let _com = uia::ComGuard::init().ok()?;
    let auto = uia::automation().ok()?;
    let view = View::read(&auto, hwnd).ok()?;
    Some(view.approval)
}
