//! Navigate an already-running Antigravity Desktop on Windows.
//!
//! The DevTools port file alone is not an authority: associate it with a
//! visible window belonging to the current user's installed Desktop process
//! before sending a navigation command to loopback.
use std::{
    path::{Path, PathBuf},
    ptr, thread,
    time::Duration,
};
use windows_sys::Win32::{
    Foundation::{CloseHandle, HANDLE, HWND, LPARAM},
    Security::{EqualSid, GetTokenInformation, TokenUser, TOKEN_QUERY, TOKEN_USER},
    System::Threading::{
        GetCurrentProcess, OpenProcess, OpenProcessToken, QueryFullProcessImageNameW,
        PROCESS_QUERY_LIMITED_INFORMATION,
    },
    UI::WindowsAndMessaging::{EnumWindows, GetClassNameW, GetWindowThreadProcessId},
};

struct Handle(HANDLE);
impl Drop for Handle {
    fn drop(&mut self) {
        unsafe { CloseHandle(self.0) };
    }
}

fn token_user(process: HANDLE) -> Option<Vec<usize>> {
    unsafe {
        let mut token = ptr::null_mut();
        if OpenProcessToken(process, TOKEN_QUERY, &mut token) == 0 {
            return None;
        }
        let token = Handle(token);
        let mut size = 0;
        GetTokenInformation(token.0, TokenUser, ptr::null_mut(), 0, &mut size);
        if size == 0 || size > 65536 {
            return None;
        }
        let mut data = vec![0usize; (size as usize).div_ceil(size_of::<usize>())];
        if GetTokenInformation(
            token.0,
            TokenUser,
            data.as_mut_ptr().cast(),
            size,
            &mut size,
        ) == 0
        {
            return None;
        }
        Some(data)
    }
}

fn same_user(process: HANDLE) -> bool {
    let Some(ours) = token_user(unsafe { GetCurrentProcess() }) else {
        return false;
    };
    let Some(theirs) = token_user(process) else {
        return false;
    };
    unsafe {
        let ours = &*ours.as_ptr().cast::<TOKEN_USER>();
        let theirs = &*theirs.as_ptr().cast::<TOKEN_USER>();
        EqualSid(ours.User.Sid, theirs.User.Sid) != 0
    }
}

/// Where Antigravity Desktop is installed, resolved, so a running program
/// is compared with each copy once.
fn installed_desktops(home: &Path) -> Vec<PathBuf> {
    crate::os::antigravity_desktops(home)
        .into_iter()
        .filter_map(|path| std::fs::canonicalize(path).ok())
        .collect()
}

/// Whether `process` runs one of the installed copies in `desktops`.
fn installed_desktop(process: HANDLE, desktops: &[PathBuf]) -> bool {
    let mut name = vec![0u16; 32768];
    let mut size = name.len() as u32;
    if unsafe { QueryFullProcessImageNameW(process, 0, name.as_mut_ptr(), &mut size) } == 0 {
        return false;
    }
    let name = String::from_utf16_lossy(&name[..size as usize]);
    let Ok(actual) = std::fs::canonicalize(name) else {
        return false;
    };
    let actual = actual.to_string_lossy();
    desktops
        .iter()
        .any(|desktop| actual.eq_ignore_ascii_case(&desktop.to_string_lossy()))
}

fn is_app_window(window: HWND) -> bool {
    if !crate::os::is_main_window(window) {
        return false;
    }
    let mut class_name = [0u16; 64];
    // SAFETY: `window` is a valid HWND from EnumWindows and `class_name` is writable.
    let len = unsafe { GetClassNameW(window, class_name.as_mut_ptr(), class_name.len() as i32) };
    len > 0 && String::from_utf16_lossy(&class_name[..len as usize]) == "Chrome_WidgetWin_1"
}

struct Candidates {
    desktops: Vec<PathBuf>,
    windows: Vec<(HWND, u32)>,
    pids: Vec<u32>,
}

unsafe extern "system" fn collect_window(window: HWND, parameter: LPARAM) -> i32 {
    let candidates = unsafe { &mut *(parameter as *mut Candidates) };
    let mut pid = 0;
    unsafe { GetWindowThreadProcessId(window, &mut pid) };
    if pid == 0 {
        return 1;
    }
    let process = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid) };
    if process.is_null() {
        return 1;
    }
    let process = Handle(process);
    if same_user(process.0) && installed_desktop(process.0, &candidates.desktops) {
        if !candidates.pids.contains(&pid) {
            candidates.pids.push(pid);
        }
        if is_app_window(window) {
            candidates.windows.push((window, pid));
        }
    }
    1
}

/// The installed Antigravity's visible windows, front to back, and whether
/// one of its processes listens on `port`; with no port, every window, and
/// listening means it runs at all.
fn find_matching_windows(home: &Path, port: Option<u16>) -> Option<(Vec<(HWND, u32)>, bool)> {
    let desktops = installed_desktops(home);
    if desktops.is_empty() {
        return Some((Vec::new(), false));
    }
    let mut candidates = Candidates {
        desktops,
        windows: Vec::new(),
        pids: Vec::new(),
    };
    if unsafe {
        EnumWindows(
            Some(collect_window),
            (&mut candidates as *mut Candidates) as LPARAM,
        )
    } == 0
    {
        return None;
    }
    let Some(port) = port else {
        let running = !candidates.pids.is_empty();
        return Some((candidates.windows, running));
    };
    let listening_pids: Vec<u32> = candidates
        .pids
        .into_iter()
        .filter(|pid| crate::os::listening_ports(*pid).is_ok_and(|ports| ports.contains(&port)))
        .collect();
    let has_listener = !listening_pids.is_empty();
    let windows = candidates
        .windows
        .into_iter()
        .filter(|(_, pid)| listening_pids.contains(pid))
        .collect();
    Some((windows, has_listener))
}

/// Starts the installed Antigravity again, which hands over to the copy
/// already running; through the host's own start, so not while Windows ends
/// the session.
fn wake_desktop(home: &Path) -> bool {
    crate::os::antigravity_desktops(home)
        .first()
        .is_some_and(|exe| crate::os::start_program(exe))
}

/// What a click on an Antigravity session does here: open the conversation
/// in the one Antigravity window when its debugging port allows, else bring
/// Antigravity forward (starting it if it is closed), as on macOS (#185).
/// Only when Antigravity is not installed is the log shown instead.
pub(super) fn open(home: &Path, id: &str, _cwd: Option<&str>) -> Result<bool, String> {
    if !super::is_uuid(id) {
        return Ok(false);
    }
    if let Some(port) = super::antigravity::devtools_port(home) {
        if open_conversation(home, id, port)? {
            return Ok(true);
        }
    }
    Ok(raise_desktop(home))
}

/// Opens conversation `id` through the debugging port `port` and brings its
/// window forward. False when that is not certain: no window listens on the
/// port, there is more than one (which one the conversation opens in is not
/// known), or Antigravity did not navigate.
fn open_conversation(home: &Path, id: &str, port: u16) -> Result<bool, String> {
    let Some((mut windows, listening)) = find_matching_windows(home, Some(port)) else {
        return Ok(false);
    };
    // Closed to the tray, it still listens but shows no window: woken, it
    // shows one within a few seconds.
    if windows.is_empty() && listening && wake_desktop(home) {
        windows = shown_windows(home, Some(port));
    }
    let [(window, _)] = windows.as_slice() else {
        return Ok(false);
    };
    if !super::antigravity::navigate(id, port)? {
        return Ok(false);
    }
    Ok(crate::os::bring_window_forward(*window))
}

/// Brings the installed Antigravity's front window forward; one closed to
/// the tray, or not running, is started, which shows its window. False when
/// Antigravity is not installed.
fn raise_desktop(home: &Path) -> bool {
    let windows = match find_matching_windows(home, None) {
        Some((windows, _)) if !windows.is_empty() => windows,
        _ => {
            if !wake_desktop(home) {
                return false;
            }
            shown_windows(home, None)
        }
    };
    match windows.first() {
        Some((window, _)) => crate::os::bring_window_forward(*window),
        // Started, and its window is still on its way.
        None => true,
    }
}

/// The windows that show within four seconds of a start.
fn shown_windows(home: &Path, port: Option<u16>) -> Vec<(HWND, u32)> {
    for _ in 0..40 {
        thread::sleep(Duration::from_millis(100));
        if let Some((shown, _)) = find_matching_windows(home, port) {
            if !shown.is_empty() {
                return shown;
            }
        }
    }
    Vec::new()
}
