//! The serial account worker schedules each observation. WebView2 creates
//! windows off the UI thread. No timer or independent collection loop.
use serde_json::{json, Value};
use std::{
    fs,
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc, Arc,
    },
    thread,
    time::{Duration, Instant},
};
use tauri::{webview::NewWindowResponse, Manager, WebviewUrl, WebviewWindowBuilder};
#[path = "usage_windows/page.rs"]
mod page;
use page::{Page, PAGES};

pub(crate) fn menu_items(app: &tauri::AppHandle) -> Vec<(&'static str, &'static str)> {
    if app.state::<crate::AppState>().demo {
        return vec![];
    }
    PAGES.iter().map(|p| (p.id, p.name)).collect()
}
pub(crate) fn install(app: &tauri::AppHandle, runtime: &agent_hud_runtime::Runtime) {
    let app = app.clone();
    let Ok(dir) = agent_hud_runtime::local_tools_directory() else {
        return;
    };
    runtime.set_page_reader(move |id, script, cancel| {
        let page = PAGES.iter().find(|p| p.id == id)?;
        let stopped = || cancel() || page.connecting.load(Ordering::Acquire);
        if stopped() {
            return None;
        }
        let app = app.clone();
        let profile = profile(&dir, page)?;
        let deadline = Instant::now() + Duration::from_secs(14);
        let abort = Arc::new(AtomicBool::new(false));
        let signal = abort.clone();
        let (send, recv) = mpsc::sync_channel(1);
        // Never wait unboundedly on a GUI call while holding CollectionGate.
        // Only this synchronous, in-flight request can start a render. A late
        // callback cannot publish anything or open another page.
        tauri::async_runtime::spawn_blocking(move || {
            let _ = send.try_send(render(&app, page, profile, script, deadline, &signal));
        });
        let result = wait(&recv, deadline, stopped);
        abort.store(true, Ordering::Release);
        result.flatten()
    });
}
fn wait<T>(rx: &mpsc::Receiver<T>, deadline: Instant, stop: impl Fn() -> bool) -> Option<T> {
    while !stop() && Instant::now() < deadline {
        match rx.recv_timeout(Duration::from_millis(100)) {
            Ok(v) => return (!stop() && Instant::now() < deadline).then_some(v),
            Err(mpsc::RecvTimeoutError::Disconnected) => break,
            Err(mpsc::RecvTimeoutError::Timeout) => {}
        }
    }
    None
}
fn profile(dir: &Path, page: &Page) -> Option<PathBuf> {
    // An environment override would make this profile share storage with
    // unrelated views. Never borrow a browser profile.
    if std::env::var_os("WEBVIEW2_USER_DATA_FOLDER").is_some() {
        return None;
    }
    Some(dir.join(format!("{}-webview", page.id)))
}
fn action(item: &str) -> Option<(&'static Page, &str)> {
    let (id, action) = item.strip_prefix("tray-usage-")?.rsplit_once('-')?;
    Some((PAGES.iter().find(|p| p.id == id)?, action))
}
pub(crate) fn select(app: &tauri::AppHandle, item: &str) {
    if app.state::<crate::AppState>().demo {
        return;
    }
    let Some((page, item)) = action(item) else {
        return;
    };
    if item == "login" {
        connect(app, page);
        return;
    }
    static CHANGE: std::sync::Mutex<()> = std::sync::Mutex::new(());
    let enable = item == "enable";
    if !enable && item != "disable" {
        return;
    }
    let ticket = page.ticket.fetch_add(1, Ordering::AcqRel) + 1;
    let app = app.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let _change = CHANGE
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if page.ticket.load(Ordering::Acquire) != ticket {
            return;
        }
        let Ok(dir) = agent_hud_runtime::local_tools_directory() else {
            return;
        };
        let path = dir.join(format!("{}-usage.opt-in", page.id));
        if enable {
            use std::io::Write;
            match fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(&path)
            {
                Ok(mut file) => {
                    if file.write_all(b"1").is_err() {
                        drop(file);
                        let _ = fs::remove_file(&path);
                        return;
                    }
                }
                Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {}
                Err(_) => {
                    eprintln!("Could not enable usage reading.");
                    return;
                }
            }
        } else {
            if let Err(e) = fs::remove_file(&path) {
                if e.kind() != std::io::ErrorKind::NotFound {
                    eprintln!("Could not clear usage consent. Turn off quota reading in Settings.");
                    return;
                }
            }
        }
        if let Some(service) = app.try_state::<crate::service::Service>() {
            let _gate = service.collection.lock();
            let mut backend = service
                .backend
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            backend.runtime.page_consent_changed(page.id);
            drop(backend);
            drop(_gate);
            service.request_pass();
        }
    });
}
fn connect(app: &tauri::AppHandle, page: &'static Page) {
    if app.state::<crate::AppState>().demo {
        return;
    }
    if let Some(w) = app.get_webview_window(page.login) {
        let _ = w.set_focus();
        return;
    }
    let Some(folder) = agent_hud_runtime::local_tools_directory()
        .ok()
        .and_then(|d| profile(&d, page))
    else {
        return;
    };
    if page.connecting.swap(true, Ordering::SeqCst) {
        return;
    }
    let app = app.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let popup_folder = folder.clone();
        let built = WebviewWindowBuilder::new(
            &app,
            page.login,
            WebviewUrl::External(page.home.parse().unwrap()),
        )
        .visible(false)
        .data_directory(folder)
        .title(format!("{} · Close after sign-in", page.name))
        .inner_size(980., 780.)
        .center()
        .devtools(false)
        .on_navigation(move |u| page.login_url(u))
        .on_download(|_, _| false)
        .on_new_window({
            let app = app.clone();
            move |url, features| {
                if !page.login_url(&url) {
                    return NewWindowResponse::Deny;
                }
                let label = format!("{}-popup-{}", page.login, uuid::Uuid::new_v4());
                let title = url.host_str().unwrap_or(page.name).to_owned();
                match WebviewWindowBuilder::new(
                    &app,
                    label,
                    WebviewUrl::External("about:blank".parse().unwrap()),
                )
                .data_directory(popup_folder.clone())
                .title(title)
                .inner_size(530., 740.)
                .window_features(features)
                .on_navigation(move |u| u.as_str() == "about:blank" || page.login_url(u))
                .devtools(false)
                .on_download(|_, _| false)
                .on_new_window(|_, _| NewWindowResponse::Deny)
                .build()
                {
                    Ok(window) => NewWindowResponse::Create { window },
                    Err(_) => NewWindowResponse::Deny,
                }
            }
        })
        .build();
        if let Ok(window) = built {
            window.on_window_event(move |e| {
                if matches!(e, tauri::WindowEvent::Destroyed) {
                    page.connecting.store(false, Ordering::Release);
                    for (label, w) in app.webview_windows() {
                        if label.starts_with(&format!("{}-popup-", page.login)) {
                            let _ = w.destroy();
                        }
                    }
                }
            });
            if window.show().is_ok() {
                let _ = window.set_focus();
                return;
            }
            let _ = window.destroy();
        }
        page.connecting.store(false, Ordering::Release);
    });
}
fn inspect(page: &Page, window: &tauri::WebviewWindow, script: &str) -> Option<Value> {
    if window.is_visible().unwrap_or(true)
        || window.is_focused().unwrap_or(true)
        || !page.site(&window.url().ok()?)
    {
        return None;
    }
    let (tx, rx) = mpsc::sync_channel(1);
    window
        .eval_with_callback(script, move |s| {
            let _ = tx.try_send(s);
        })
        .ok()?;
    let raw = rx.recv_timeout(Duration::from_secs(1)).ok()?;
    if raw.len() > 512 {
        return None;
    }
    serde_json::from_str::<Value>(&raw)
        .ok()
        .filter(|v| v["week"].is_number() || v["phase"].is_string())
}
fn render(
    app: &tauri::AppHandle,
    page: &'static Page,
    folder: PathBuf,
    script: &str,
    deadline: Instant,
    abort: &AtomicBool,
) -> Option<Value> {
    let stopped = || {
        abort.load(Ordering::Acquire)
            || Instant::now() >= deadline
            || page.connecting.load(Ordering::Acquire)
    };
    if stopped() {
        return None;
    }
    let view = WebviewWindowBuilder::new(
        app,
        page.reader,
        WebviewUrl::External("about:blank".parse().ok()?),
    )
    .title(format!("Agent HUD · {}", page.name))
    .inner_size(1280., 900.)
    .data_directory(folder)
    .visible(false)
    .focused(false)
    .skip_taskbar(true)
    .devtools(false)
    .on_download(|_, _| false)
    .on_new_window(|_, _| NewWindowResponse::Deny)
    .on_navigation(move |u| u.as_str() == "about:blank" || page.site(u))
    .build()
    .ok()?;
    let mut prior = None;
    let mut since = Instant::now();
    let mut answer = None;
    if !stopped()
        && view
            .navigate(page.home.parse().expect("static usage URL"))
            .is_ok()
    {
        while !stopped() {
            let result = inspect(page, &view, script);
            if let Some(phase) = result.as_ref().and_then(|r| r["phase"].as_str()) {
                if phase == "signed-out" {
                    answer = Some(json!({"phase":"signed-out"}));
                }
                break;
            }
            if result != prior {
                since = Instant::now();
                prior = result;
            } else if prior.is_some() && since.elapsed() >= Duration::from_millis(1800) {
                answer = prior;
                break;
            }
            thread::sleep(Duration::from_millis(400));
        }
    }
    let _ = view.destroy();
    answer.filter(|_| !stopped())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn cancellation_and_late_responses_never_publish() {
        let (tx, rx) = mpsc::channel();
        tx.send(42).unwrap();
        assert_eq!(
            wait(&rx, Instant::now() + Duration::from_secs(2), || true),
            None
        );
        assert_eq!(wait(&rx, Instant::now(), || false), None);
        assert_eq!(
            wait(&rx, Instant::now() + Duration::from_secs(2), || false),
            Some(42)
        );
        assert!(crate::web_sign_in::foreign(
            "web-sign-in-muse-connect-popup-test"
        ));
    }
    #[test]
    fn a_menu_action_selects_only_its_own_page() {
        for page in &PAGES {
            for name in ["login", "enable", "disable"] {
                let id = format!("tray-usage-{}-{name}", page.id);
                let (p, a) = action(&id).unwrap();
                assert_eq!((p.id, a), (page.id, name));
            }
        }
        assert!(action("tray-usage-gemini-disable").is_none());
        assert!(action("tray-usage-muse-web-enable").is_none());
    }
    #[test]
    fn profiles_are_separate_unless_an_override_disables_both() {
        let root = Path::new("data");
        let paths = PAGES.each_ref().map(|p| profile(root, p));
        if std::env::var_os("WEBVIEW2_USER_DATA_FOLDER").is_some() {
            assert_eq!(paths, [None, None]);
        } else {
            assert_eq!(
                paths,
                [
                    Some(root.join("muse-webview")),
                    Some(root.join("gemini-web-webview"))
                ]
            );
        }
    }
}
