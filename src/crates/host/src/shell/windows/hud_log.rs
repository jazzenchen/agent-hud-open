//! The HUD log: one line for each event that can leave a HUD window drawn
//! wrong, so the next report of one has a record to attach (Open #296).
//! It is `hud-windows.log` in the app's data folder (`~/.agenthud\data`),
//! and holds the HUD pages' WebView2 process failures (hud/windows/page.rs),
//! the screens as measured when they change and a HUD window's scale changes
//! (hud/windows.rs), and what Windows tells the hidden session window
//! (session.rs): display changes, DWM composition changes, sleep and resume,
//! the displays turning off and on, and the power source.
//!
//! A record only: nothing here changes what the app does. Each line is the
//! time in UTC, the event and its details: kinds, codes, sizes and screen
//! names, never what a person wrote or read. Past `LIMIT` bytes the file
//! becomes `hud-windows.1.log`, a name an issue still takes, and a new one
//! starts.
use std::{
    fs,
    io::{self, Write},
    path::{Path, PathBuf},
    sync::{Mutex, OnceLock, PoisonError},
};
use windows::Win32::{
    Foundation::{HANDLE, HWND, LPARAM, WPARAM},
    Graphics::{
        Dwm::DwmIsCompositionEnabled,
        Gdi::{GetMonitorInfoW, MonitorFromWindow, MONITORINFOEXW, MONITOR_DEFAULTTONEAREST},
    },
    System::{
        Power::{RegisterPowerSettingNotification, POWERBROADCAST_SETTING},
        SystemServices::{GUID_ACDC_POWER_SOURCE, GUID_CONSOLE_DISPLAY_STATE},
    },
    UI::WindowsAndMessaging::{
        DEVICE_NOTIFY_WINDOW_HANDLE, PBT_APMRESUMEAUTOMATIC, PBT_APMRESUMESUSPEND, PBT_APMSUSPEND,
        PBT_POWERSETTINGCHANGE, WM_DISPLAYCHANGE, WM_DWMCOMPOSITIONCHANGED, WM_POWERBROADCAST,
    },
};

const FILE: &str = "hud-windows.log";
const LIMIT: u64 = 1024 * 1024;

/// Appends one line to the HUD log. A log that cannot be written is skipped.
pub(crate) fn record(event: &str, details: &str) {
    static WRITING: Mutex<()> = Mutex::new(());
    let Some(path) = path() else {
        return;
    };
    let _writing = WRITING.lock().unwrap_or_else(PoisonError::into_inner);
    let _ = append(path, &line(chrono::Utc::now(), event, details), LIMIT);
}

fn path() -> Option<&'static Path> {
    static PATH: OnceLock<Option<PathBuf>> = OnceLock::new();
    PATH.get_or_init(|| {
        // A test never writes into the person's data folder.
        if cfg!(test) {
            return None;
        }
        let folder = agent_hud_runtime::local_tools_directory().ok()?;
        Some(folder.join(FILE))
    })
    .as_deref()
}

fn line(time: chrono::DateTime<chrono::Utc>, event: &str, details: &str) -> String {
    let time = time.format("%Y-%m-%dT%H:%M:%S%.3fZ");
    let details = details.replace(['\r', '\n'], " ");
    if details.is_empty() {
        format!("{time} {event}\n")
    } else {
        format!("{time} {event} {details}\n")
    }
}

/// Appends `line` to the log at `path`. A log that would pass `limit` moves
/// to `name.1.log` first, in place of the one before.
fn append(path: &Path, line: &str, limit: u64) -> io::Result<()> {
    let length = fs::metadata(path).map_or(0, |metadata| metadata.len());
    if length > 0 && length + line.len() as u64 > limit {
        // One that cannot move aside starts over: the log never grows past its limit.
        if fs::rename(path, path.with_extension("1.log")).is_err() {
            fs::remove_file(path)?;
        }
    }
    fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)?
        .write_all(line.as_bytes())
}

/// The screen `window` is on, as the log names screens: `display1` for
/// Windows's `\\.\DISPLAY1`.
pub(crate) fn screen_of(window: HWND) -> String {
    if window.is_invalid() {
        return "unknown".into();
    }
    let mut info = MONITORINFOEXW::default();
    info.monitorInfo.cbSize = size_of::<MONITORINFOEXW>() as u32;
    // SAFETY: a plain query of the window's screen into a sized struct.
    let found = unsafe {
        let monitor = MonitorFromWindow(window, MONITOR_DEFAULTTONEAREST);
        GetMonitorInfoW(monitor, &mut info.monitorInfo).as_bool()
    };
    if !found {
        return "unknown".into();
    }
    let end = info.szDevice.iter().position(|unit| *unit == 0);
    screen_name(&String::from_utf16_lossy(
        &info.szDevice[..end.unwrap_or(info.szDevice.len())],
    ))
}

/// A Windows display name (`\\.\DISPLAY1`) as the log names screens.
pub(crate) fn screen_name(device: &str) -> String {
    device.trim_start_matches(r"\\.\").to_ascii_lowercase()
}

/// Starts the log for this run, and asks Windows to tell `window`, the
/// hidden session window, when the displays turn off or on and when the
/// power source changes; it hears display, DWM and power broadcasts unasked.
/// Asked once: the window lives as long as the app.
pub(crate) fn listen(window: HWND, version: &str) {
    record("app-started", &format!("version={version}"));
    for setting in [GUID_CONSOLE_DISPLAY_STATE, GUID_ACDC_POWER_SOURCE] {
        // SAFETY: our own window; Windows answers each with the current state first.
        let _ = unsafe {
            RegisterPowerSettingNotification(
                HANDLE(window.0),
                &setting,
                DEVICE_NOTIFY_WINDOW_HANDLE,
            )
        };
    }
}

/// Records a message to the session window that the log follows.
pub(crate) fn system_message(message: u32, wp: WPARAM, lp: LPARAM) {
    // SAFETY: Windows sent the message with the parameters it documents.
    if let Some((event, details)) = unsafe { describe(message, wp, lp) } {
        record(event, &details);
    }
}

/// The event and details a system message makes, or None for one the log
/// does not follow.
///
/// # Safety
/// `lp` of a power setting change must point at its POWERBROADCAST_SETTING.
unsafe fn describe(message: u32, wp: WPARAM, lp: LPARAM) -> Option<(&'static str, String)> {
    match message {
        WM_DISPLAYCHANGE => {
            // The resolution Windows gives with it, and its bits per pixel.
            let size = lp.0 as u32;
            let details = format!("resolution={}x{} bits={}", size & 0xffff, size >> 16, wp.0);
            Some(("display-change", details))
        }
        WM_DWMCOMPOSITIONCHANGED => {
            let enabled =
                unsafe { DwmIsCompositionEnabled() }.is_ok_and(|enabled| enabled.as_bool());
            Some(("dwm-composition-changed", format!("enabled={enabled}")))
        }
        WM_POWERBROADCAST => match wp.0 as u32 {
            PBT_APMSUSPEND => Some(("suspend", String::new())),
            PBT_APMRESUMEAUTOMATIC => Some(("resume", "automatic".into())),
            PBT_APMRESUMESUSPEND => Some(("resume", "by-user".into())),
            PBT_POWERSETTINGCHANGE => unsafe { power_setting(lp) },
            _ => None,
        },
        _ => None,
    }
}

/// # Safety
/// `lp` is null or points at a POWERBROADCAST_SETTING with its data.
unsafe fn power_setting(lp: LPARAM) -> Option<(&'static str, String)> {
    let setting = unsafe { (lp.0 as *const POWERBROADCAST_SETTING).as_ref() }?;
    if setting.DataLength < 4 {
        return None;
    }
    let value = unsafe { std::ptr::read_unaligned(setting.Data.as_ptr().cast::<u32>()) };
    let (event, names): (_, [&str; 3]) = if setting.PowerSetting == GUID_CONSOLE_DISPLAY_STATE {
        ("display-state", ["off", "on", "dimmed"])
    } else if setting.PowerSetting == GUID_ACDC_POWER_SOURCE {
        ("power-source", ["ac", "battery", "ups"])
    } else {
        return None;
    };
    let name = names.get(value as usize).copied();
    Some((event, name.map_or_else(|| value.to_string(), str::to_owned)))
}

#[cfg(test)]
#[path = "hud_log_tests.rs"]
mod tests;
