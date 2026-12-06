//! Statistics' title bar on Windows takes the page's light or dark. tao's
//! window theme left it light over a dark page (with the app's appearance on
//! System), so the window is told directly: dark mode on or off, and on
//! Windows 11 the caption in the page's own ground colour.
use windows::core::BOOL;
use windows::Win32::Foundation::HWND;
use windows::Win32::Graphics::Dwm::{
    DwmSetWindowAttribute, DWMWA_CAPTION_COLOR, DWMWA_USE_IMMERSIVE_DARK_MODE,
};

/// The page's ground (StatsTheme `ground`) as a COLORREF, 0x00BBGGRR.
fn ground(dark: bool) -> u32 {
    if dark {
        0x0028_2828
    } else {
        0x00F7_F5F5
    }
}

pub(super) fn paint(window: &tauri::WebviewWindow, dark: bool) {
    let Ok(handle) = window.hwnd() else {
        return;
    };
    // Tauri's handle comes from its own copy of the bindings: only the raw
    // value crosses over, and to the main thread.
    let raw = handle.0 as isize;
    let run = move || {
        let hwnd = HWND(raw as *mut core::ffi::c_void);
        let dark_mode = BOOL::from(dark);
        let colour = ground(dark);
        // SAFETY: the window lives while Tauri runs this on its own thread;
        // each attribute is read from a value that outlives the call. Windows
        // before 11 refuses the caption colour, which leaves the default.
        unsafe {
            let _ = DwmSetWindowAttribute(
                hwnd,
                DWMWA_USE_IMMERSIVE_DARK_MODE,
                std::ptr::from_ref(&dark_mode).cast(),
                std::mem::size_of::<BOOL>() as u32,
            );
            let _ = DwmSetWindowAttribute(
                hwnd,
                DWMWA_CAPTION_COLOR,
                std::ptr::from_ref(&colour).cast(),
                std::mem::size_of::<u32>() as u32,
            );
        }
    };
    if let Err(error) = window.run_on_main_thread(run) {
        eprintln!("Agent HUD Statistics title bar: {error}");
    }
}

#[cfg(test)]
mod tests {
    use super::ground;

    #[test]
    fn the_caption_takes_the_pages_ground_in_bgr() {
        assert_eq!(ground(true), 0x0028_2828);
        assert_eq!(ground(false), 0x00F7_F5F5);
    }
}
