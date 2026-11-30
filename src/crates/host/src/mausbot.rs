//! Native setup and projection for the opt-in MausBot adapter.
use crate::{
    backend::Backend,
    service::{fair::Fair, wake_collector, REQUEST},
};
use agent_hud_messaging::mausbot::{read_presence, Ledger, Setup, SetupRequest};
use serde_json::Value;
use std::sync::{Mutex, PoisonError};
use std::{
    path::PathBuf,
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc, Condvar, OnceLock, Weak,
    },
    thread,
    time::Duration,
};

#[derive(Default)]
pub(crate) struct MausBot {
    setup: Mutex<Setup>,
    worker: OnceLock<thread::Thread>,
}

impl MausBot {
    pub(crate) fn watch(
        &self,
        directory: PathBuf,
        backend: Weak<Fair<Backend>>,
        stopped: Arc<AtomicBool>,
        wake: Arc<(Mutex<u8>, Condvar)>,
    ) -> Result<(), String> {
        let thread = thread::Builder::new()
            .name("agenthud-mausbot".into())
            .spawn(move || {
                let started_at = chrono::Utc::now().timestamp_millis();
                let mut ledger = Ledger::new(agent_hud_runtime::home_directory().ok());
                let mut previous = None;
                while !stopped.load(Ordering::Acquire) {
                    let current = read_presence(&directory, started_at, &mut ledger);
                    if stopped.load(Ordering::Acquire) {
                        break;
                    }
                    if current != previous {
                        let Some(backend) = backend.upgrade() else {
                            break;
                        };
                        {
                            let mut backend =
                                backend.lock_last().unwrap_or_else(PoisonError::into_inner);
                            backend
                                .runtime
                                .set_mausbot(current.clone().unwrap_or_default());
                        }
                        previous = current;
                        wake_collector(&wake, REQUEST);
                    }
                    thread::park_timeout(Duration::from_secs(3));
                }
            })
            .map_err(|error| error.to_string())?;
        let _ = self.worker.set(thread.thread().clone());
        Ok(())
    }
}

#[tauri::command]
pub(crate) async fn native_mausbot(
    window: tauri::WebviewWindow,
    request: SetupRequest,
) -> Result<Value, String> {
    use tauri::Manager;
    if window.label() != "main" || window.state::<crate::AppState>().demo {
        return Err("MausBot setup is available in Agent HUD Settings".into());
    }
    let app = window.app_handle().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let data = agent_hud_runtime::local_tools_directory()?;
        let exe = std::env::current_exe().map_err(|_| "Could not find Agent HUD's executable")?;
        let changed = matches!(
            request,
            SetupRequest::SetPaused { .. } | SetupRequest::Disconnect | SetupRequest::Check
        );
        let owner = app.state::<MausBot>();
        let result = owner
            .setup
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .handle(&data, &exe, request);
        if changed
            && result
                .as_ref()
                .ok()
                .is_none_or(|value| value["challenge"].is_null())
        {
            if let Some(worker) = owner.worker.get() {
                worker.unpark();
            }
        }
        result
    })
    .await
    .map_err(|_| "MausBot setup stopped".to_owned())?
}
