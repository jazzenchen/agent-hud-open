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
const LOGIN: &str = "web-sign-in-muse-connect";
const READ: &str = "web-sign-in-muse-background";
const HOME: &str = "https://muse.ai/";
const OPT_IN: &str = "muse-usage.opt-in";
static CONNECTING: AtomicBool = AtomicBool::new(false);

pub(crate) fn menu_label(app: &tauri::AppHandle) -> Option<&'static str> {
    (!app.state::<crate::AppState>().demo).then_some("Meta Muse")
}
pub(crate) fn install(app: &tauri::AppHandle, runtime: &agent_hud_runtime::Runtime) {
    let app = app.clone();
    let Ok(dir) = agent_hud_runtime::local_tools_directory() else {
        return;
    };
    runtime.set_page_reader(move |id, script, cancel| {
        if id != "muse" {
            return None;
        }
        let stopped = || cancel() || CONNECTING.load(Ordering::Acquire);
        if stopped() {
            return None;
        }
        let app = app.clone();
        let profile = profile(&dir)?;
        let deadline = Instant::now() + Duration::from_secs(14);
        let abort = Arc::new(AtomicBool::new(false));
        let signal = abort.clone();
        let (send, recv) = mpsc::sync_channel(1);
        // Never wait unboundedly on a GUI call while holding CollectionGate.
        // Only this synchronous, in-flight request can start a render. A late
        // callback cannot publish anything or open another page.
        tauri::async_runtime::spawn_blocking(move || {
            let _ = send.try_send(render(&app, profile, script, deadline, &signal));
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
fn profile(dir: &Path) -> Option<PathBuf> {
    // An environment override would make this profile share storage with
    // unrelated views. Never borrow a browser profile.
    if std::env::var_os("WEBVIEW2_USER_DATA_FOLDER").is_some() {
        return None;
    }
    Some(dir.join("muse-webview"))
}
pub(crate) fn select(app: &tauri::AppHandle, item: &str) {
    if app.state::<crate::AppState>().demo {
        return;
    }
    if item == "tray-usage-login" {
        connect(app);
        return;
    }
    static CHANGE: std::sync::Mutex<()> = std::sync::Mutex::new(());
    static LAST: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let enable = item == "tray-usage-enable";
    if !enable && item != "tray-usage-disable" {
        return;
    }
    let ticket = LAST.fetch_add(1, Ordering::AcqRel) + 1;
    let app = app.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let _change = CHANGE
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if LAST.load(Ordering::Acquire) != ticket {
            return;
        }
        let Ok(dir) = agent_hud_runtime::local_tools_directory() else {
            return;
        };
        let path = dir.join(OPT_IN);
        if enable {
            use std::io::Write;
            if let Ok(mut file) = fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(&path)
            {
                if file.write_all(b"1").is_err() {
                    let _ = fs::remove_file(&path);
                    return;
                }
            }
        } else {
            if let Err(e) = fs::remove_file(&path) {
                if e.kind() != std::io::ErrorKind::NotFound {
                    eprintln!("Could not clear Muse consent. Turn off quota reading in Settings.");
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
            backend.runtime.page_consent_changed("muse");
            drop(backend);
            service.request_pass();
        }
    });
}
fn site(url: &tauri::Url) -> bool {
    url.scheme() == "https"
        && url.host_str() == Some("muse.ai")
        && url.port().is_none()
        && url.username().is_empty()
        && url.password().is_none()
        && url.path() == "/"
}
fn login_url(url: &tauri::Url) -> bool {
    url.scheme() == "https"
        && url.port().is_none()
        && url.username().is_empty()
        && url.password().is_none()
        && url.host_str().is_some_and(|s| {
            [
                "muse.ai",
                "meta.com",
                "facebook.com",
                "instagram.com",
                "accounts.google.com",
                "appleid.apple.com",
                "account.apple.com",
            ]
            .iter()
            .any(|h| s == *h || s.ends_with(&format!(".{h}")))
        })
}
fn connect(app: &tauri::AppHandle) {
    if app.state::<crate::AppState>().demo {
        return;
    }
    if let Some(w) = app.get_webview_window(LOGIN) {
        let _ = w.set_focus();
        return;
    }
    let Some(folder) = agent_hud_runtime::local_tools_directory()
        .ok()
        .and_then(|d| profile(&d))
    else {
        return;
    };
    if CONNECTING.swap(true, Ordering::SeqCst) {
        return;
    }
    let app = app.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let popup_folder = folder.clone();
        let built =
            WebviewWindowBuilder::new(&app, LOGIN, WebviewUrl::External(HOME.parse().unwrap()))
                .visible(false)
                .data_directory(folder)
                .title("Muse · Close after sign-in")
                .inner_size(980., 780.)
                .center()
                .devtools(false)
                .on_navigation(login_url)
                .on_download(|_, _| false)
                .on_new_window({
                    let app = app.clone();
                    move |url, features| {
                        if !login_url(&url) {
                            return NewWindowResponse::Deny;
                        }
                        let label = format!("{LOGIN}-popup-{}", uuid::Uuid::new_v4());
                        let title = url.host_str().unwrap_or("Muse").to_owned();
                        match WebviewWindowBuilder::new(
                            &app,
                            label,
                            WebviewUrl::External("about:blank".parse().unwrap()),
                        )
                        .data_directory(popup_folder.clone())
                        .title(title)
                        .inner_size(530., 740.)
                        .window_features(features)
                        .on_navigation(|u| u.as_str() == "about:blank" || login_url(u))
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
                    CONNECTING.store(false, Ordering::Release);
                    for (label, w) in app.webview_windows() {
                        if label.starts_with("web-sign-in-muse-connect-popup-") {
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
        CONNECTING.store(false, Ordering::Release);
    });
}
fn inspect(window: &tauri::WebviewWindow, script: &str) -> Option<Value> {
    if window.is_visible().unwrap_or(true)
        || window.is_focused().unwrap_or(true)
        || !site(&window.url().ok()?)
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
    folder: PathBuf,
    script: &str,
    deadline: Instant,
    abort: &AtomicBool,
) -> Option<Value> {
    let stopped = || {
        abort.load(Ordering::Acquire)
            || Instant::now() >= deadline
            || CONNECTING.load(Ordering::Acquire)
    };
    if stopped() {
        return None;
    }
    let view =
        WebviewWindowBuilder::new(app, READ, WebviewUrl::External("about:blank".parse().ok()?))
            .title("Agent HUD · Muse")
            .inner_size(1280., 900.)
            .data_directory(folder)
            .visible(false)
            .focused(false)
            .skip_taskbar(true)
            .devtools(false)
            .on_download(|_, _| false)
            .on_new_window(|_, _| NewWindowResponse::Deny)
            .on_navigation(|u| u.as_str() == "about:blank" || site(u))
            .build()
            .ok()?;
    let mut prior = None;
    let mut since = Instant::now();
    let mut answer = None;
    if !stopped()
        && view
            .navigate(HOME.parse().expect("static Muse URL"))
            .is_ok()
    {
        while !stopped() {
            let result = inspect(&view, script);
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
    fn allowed_locations() {
        for s in [
            "http://muse.ai/",
            "https://muse.ai.evil.test/",
            "https://other.test/",
            "https://example.com@muse.ai/",
            "https://muse.ai:7331/",
        ] {
            let u = s.parse().unwrap();
            assert!(!site(&u) && !login_url(&u));
        }
        assert!(site(&HOME.parse().unwrap()));
        assert!(login_url(&"https://auth.meta.com/".parse().unwrap()));
        assert!(!site(&"https://muse.ai/conversations/123".parse().unwrap()));
        assert!(!site(&"https://auth.meta.com/".parse().unwrap()));
        assert!(crate::web_sign_in::foreign(READ) && crate::web_sign_in::foreign(LOGIN));
    }
}
