//! Assigns both large (taskbar / Alt+Tab) and small window icons on Windows
//! so borderless auxiliary windows never fall back to a missing big icon.
use std::sync::OnceLock;
use windows::core::PCWSTR;
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::WindowsAndMessaging::{
    CreateIconFromResourceEx, GetSystemMetrics, LoadImageW, SendMessageW, ICON_BIG, ICON_SMALL,
    IMAGE_ICON, LR_DEFAULTCOLOR, LR_SHARED, SM_CXICON, SM_CXSMICON, SM_CYICON, SM_CYSMICON,
    WM_SETICON,
};

/// `tauri_winres` embeds the application icon under resource ID 32512.
const APP_ICON_RESOURCE: usize = 32512;

/// Process-lifetime HICON handles stored as raw pointer values (safe to reuse
/// across windows without leaking per window creation).
static ICONS: OnceLock<(isize, isize)> = OnceLock::new();

fn load_icons() -> (isize, isize) {
    *ICONS.get_or_init(|| unsafe {
        let big_w = GetSystemMetrics(SM_CXICON).max(32);
        let big_h = GetSystemMetrics(SM_CYICON).max(32);
        let small_w = GetSystemMetrics(SM_CXSMICON).max(16);
        let small_h = GetSystemMetrics(SM_CYSMICON).max(16);
        let module = GetModuleHandleW(None).ok().map(Into::into);
        let load_res = |w: i32, h: i32| -> isize {
            LoadImageW(
                module,
                PCWSTR(APP_ICON_RESOURCE as *const u16),
                IMAGE_ICON,
                w,
                h,
                LR_DEFAULTCOLOR | LR_SHARED,
            )
            .map(|handle| handle.0 as isize)
            .unwrap_or(0)
        };
        let mut big = load_res(big_w, big_h);
        let mut small = load_res(small_w, small_h);
        let fallback_png = include_bytes!("../../tray/windows-icon.png");
        if big == 0 {
            big = CreateIconFromResourceEx(
                fallback_png,
                true,
                0x0003_0000,
                big_w,
                big_h,
                LR_DEFAULTCOLOR,
            )
            .map(|handle| handle.0 as isize)
            .unwrap_or(0);
        }
        if small == 0 {
            small = CreateIconFromResourceEx(
                fallback_png,
                true,
                0x0003_0000,
                small_w,
                small_h,
                LR_DEFAULTCOLOR,
            )
            .map(|handle| handle.0 as isize)
            .unwrap_or(0);
        }
        (big, small)
    })
}

pub(super) fn apply(window: &tauri::WebviewWindow) {
    let Ok(handle) = window.hwnd() else {
        return;
    };
    let raw = handle.0 as isize;
    let run = move || {
        let (big, small) = load_icons();
        let hwnd = HWND(raw as *mut core::ffi::c_void);
        // SAFETY: `hwnd` belongs to the live Tauri window on the UI thread,
        // and the cached `HICON` handles live for the duration of the process.
        unsafe {
            if big != 0 {
                SendMessageW(
                    hwnd,
                    WM_SETICON,
                    Some(WPARAM(ICON_BIG as usize)),
                    Some(LPARAM(big)),
                );
            }
            if small != 0 {
                SendMessageW(
                    hwnd,
                    WM_SETICON,
                    Some(WPARAM(ICON_SMALL as usize)),
                    Some(LPARAM(small)),
                );
            }
        }
    };
    if let Err(error) = window.run_on_main_thread(run) {
        eprintln!("Agent HUD window icon: {error}");
    }
}
