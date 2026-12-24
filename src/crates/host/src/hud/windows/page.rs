//! WebView2 reports when a HUD page's process ends or stops responding, and
//! when a load finishes. Without a reload, the window keeps WebView2's own
//! opaque error page. Every process failure, of any kind, also goes into the
//! HUD log (`shell::hud_log`). A GPU process that ends, as after a graphics
//! driver reset, has every HUD window built again (`hud::rebuild`, Open #296).
use super::super::recovery::PageEvent;
use crate::shell::hud_log;
use std::{path::Path, sync::Arc};
use webview2_com::{
    take_pwstr,
    Microsoft::Web::WebView2::Win32::{
        ICoreWebView2ProcessFailedEventArgs, ICoreWebView2ProcessFailedEventArgs2,
        ICoreWebView2ProcessFailedEventArgs3, COREWEBVIEW2_PROCESS_FAILED_KIND,
        COREWEBVIEW2_PROCESS_FAILED_KIND_BROWSER_PROCESS_EXITED,
        COREWEBVIEW2_PROCESS_FAILED_KIND_GPU_PROCESS_EXITED,
        COREWEBVIEW2_PROCESS_FAILED_KIND_RENDER_PROCESS_EXITED,
        COREWEBVIEW2_PROCESS_FAILED_KIND_RENDER_PROCESS_UNRESPONSIVE,
        COREWEBVIEW2_PROCESS_FAILED_REASON,
    },
    NavigationCompletedEventHandler, ProcessFailedEventHandler,
};
use windows::{
    core::{Interface, BOOL, PWSTR},
    Win32::Foundation::HWND,
};

type OnEvent = Arc<dyn Fn(PageEvent) + Send + Sync>;

/// Follows the page of the HUD window `window`, whose handle is `hud`.
pub(super) fn watch_page(
    window: &tauri::WebviewWindow,
    hud: isize,
    on_event: OnEvent,
) -> Result<(), String> {
    window
        .with_webview(move |platform| {
            if let Err(error) = register(&platform, hud, on_event) {
                eprintln!("Agent HUD page watch: {error}");
            }
        })
        .map_err(|error| error.to_string())
}

/// Only a renderer failure can be recovered by reloading the same control.
fn lost(kind: COREWEBVIEW2_PROCESS_FAILED_KIND) -> Option<&'static str> {
    match kind {
        COREWEBVIEW2_PROCESS_FAILED_KIND_RENDER_PROCESS_EXITED => Some("process ended"),
        COREWEBVIEW2_PROCESS_FAILED_KIND_RENDER_PROCESS_UNRESPONSIVE => Some("stopped responding"),
        _ => None,
    }
}

/// The log's name for each kind of process that failed
/// (COREWEBVIEW2_PROCESS_FAILED_KIND's values).
fn kind_name(kind: COREWEBVIEW2_PROCESS_FAILED_KIND) -> String {
    let name = match kind.0 {
        0 => "browser-process-exited",
        1 => "render-process-exited",
        2 => "render-process-unresponsive",
        3 => "frame-render-process-exited",
        4 => "utility-process-exited",
        5 => "sandbox-helper-process-exited",
        6 => "gpu-process-exited",
        7 => "ppapi-plugin-process-exited",
        8 => "ppapi-broker-process-exited",
        9 => "unknown-process-exited",
        other => return format!("kind-{other}"),
    };
    name.into()
}

/// The log's name for why it failed (COREWEBVIEW2_PROCESS_FAILED_REASON's
/// values).
fn reason_name(reason: COREWEBVIEW2_PROCESS_FAILED_REASON) -> String {
    let name = match reason.0 {
        0 => "unexpected",
        1 => "unresponsive",
        2 => "terminated",
        3 => "crashed",
        4 => "launch-failed",
        5 => "out-of-memory",
        6 => "profile-deleted",
        other => return format!("reason-{other}"),
    };
    name.into()
}

/// One line in the HUD log for a failure the HUD window at `hud` heard: the
/// screen it is on, what failed and why, the exit code, WebView2's name for
/// the process and the file name of the module it blames, where it gives them.
fn note_failure(
    args: &ICoreWebView2ProcessFailedEventArgs,
    kind: COREWEBVIEW2_PROCESS_FAILED_KIND,
    hud: isize,
) {
    let screen = hud_log::screen_of(HWND(hud as *mut core::ffi::c_void));
    let mut details = format!("screen={screen} kind={}", kind_name(kind));
    if let Ok(more) = args.cast::<ICoreWebView2ProcessFailedEventArgs2>() {
        let mut reason = COREWEBVIEW2_PROCESS_FAILED_REASON::default();
        if unsafe { more.Reason(&mut reason) }.is_ok() {
            details += &format!(" reason={}", reason_name(reason));
        }
        let mut code = 0i32;
        if unsafe { more.ExitCode(&mut code) }.is_ok() {
            details += &format!(" exit-code={:#010x}", code as u32);
        }
        let mut description = PWSTR::null();
        if unsafe { more.ProcessDescription(&mut description) }.is_ok() {
            let description = take_pwstr(description);
            if !description.is_empty() {
                details += &format!(" process=\"{description}\"");
            }
        }
    }
    if let Ok(more) = args.cast::<ICoreWebView2ProcessFailedEventArgs3>() {
        let mut path = PWSTR::null();
        if unsafe { more.FailureSourceModulePath(&mut path) }.is_ok() {
            // Only the file's name: its folder can be in the person's own.
            let path = take_pwstr(path);
            if let Some(name) = Path::new(&path).file_name() {
                details += &format!(" module={}", name.to_string_lossy());
            }
        }
    }
    hud_log::record("webview-process-failed", &details);
}

fn register(
    platform: &tauri::webview::PlatformWebview,
    hud: isize,
    on_event: OnEvent,
) -> windows::core::Result<()> {
    // The large transparent canvas must not inherit system Acrylic (#327).
    // HUD glass lives on separate, clipped windows. Older Windows versions
    // reject this attribute and retain their normal transparent window.
    if hud != 0 {
        use windows::Win32::Graphics::Dwm::{
            DwmSetWindowAttribute, DWMSBT_NONE, DWMWA_SYSTEMBACKDROP_TYPE,
        };
        let none = DWMSBT_NONE;
        // SAFETY: this callback runs on the owning UI thread with a live
        // window. DWM reads exactly one DWM_SYSTEMBACKDROP_TYPE.
        let result = unsafe {
            DwmSetWindowAttribute(
                HWND(hud as *mut _),
                DWMWA_SYSTEMBACKDROP_TYPE,
                std::ptr::from_ref(&none).cast(),
                std::mem::size_of_val(&none) as u32,
            )
        };
        if let Err(error) = result {
            hud_log::record("hud-backdrop", &format!("set-none-failed={}", error.code()));
        }
    }
    let webview = unsafe { platform.controller().CoreWebView2() }?;
    let mut token = 0i64;
    let failed = Arc::clone(&on_event);
    let on_failure = ProcessFailedEventHandler::create(Box::new(move |_, args| {
        let Some(args) = args else {
            return Ok(());
        };
        let mut kind = COREWEBVIEW2_PROCESS_FAILED_KIND::default();
        unsafe { args.ProcessFailedKind(&mut kind) }?;
        note_failure(&args, kind, hud);
        let browser_lost = kind == COREWEBVIEW2_PROCESS_FAILED_KIND_BROWSER_PROCESS_EXITED;
        if browser_lost || kind == COREWEBVIEW2_PROCESS_FAILED_KIND_GPU_PROCESS_EXITED {
            if super::super::rebuild::ask(browser_lost) {
                hud_log::record("hud-rebuild", &format!("after={}", kind_name(kind)));
            }
        } else if let Some(reason) = lost(kind) {
            failed(PageEvent::Lost(reason));
        }
        Ok(())
    }));
    unsafe { webview.add_ProcessFailed(&on_failure, &mut token) }?;
    let on_load = NavigationCompletedEventHandler::create(Box::new(move |_, args| {
        let Some(args) = args else {
            return Ok(());
        };
        let mut success = BOOL::default();
        unsafe { args.IsSuccess(&mut success) }?;
        on_event(PageEvent::Loaded(success.as_bool()));
        Ok(())
    }));
    unsafe { webview.add_NavigationCompleted(&on_load, &mut token) }?;
    Ok(())
}
