//! Statistics' frame on Windows while its ground lets the desktop through.
//! tao makes a transparent window see-through with DWM blur-behind, and on a
//! framed window that showed thin black strips down the left, right and
//! bottom edges (where the invisible resize borders lie). Which cure holds can
//! only be seen on a Windows screen, so this build carries several, chosen at
//! launch by AGENT_HUD_STATS_FRAME (read only when set); unset, the one meant
//! to ship:
//!   tao      as tao leaves it (the strips), for comparison
//!   extend   the DWM frame extended over the whole window (the default)
//!   noblur   blur-behind turned off, and the frame extended
//!   acrylic  the system's Acrylic backdrop under the page
use windows::Win32::Foundation::HWND;
use windows::Win32::Graphics::Dwm::{
    DwmEnableBlurBehindWindow, DwmExtendFrameIntoClientArea, DWM_BB_ENABLE, DWM_BLURBEHIND,
};
use windows::Win32::UI::Controls::MARGINS;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Frame {
    Tao,
    Extend,
    NoBlur,
    Acrylic,
}

impl Frame {
    fn named(name: Option<&str>) -> Self {
        match name {
            Some("tao") => Self::Tao,
            Some("noblur") => Self::NoBlur,
            Some("acrylic") => Self::Acrylic,
            _ => Self::Extend,
        }
    }
}

/// Lays the chosen frame on a Statistics window whose ground lets the desktop
/// through, or takes it away when the ground is solid again.
pub(super) fn lay(window: &tauri::WebviewWindow, see_through: bool) {
    let frame = Frame::named(std::env::var("AGENT_HUD_STATS_FRAME").ok().as_deref());
    if frame == Frame::Tao {
        return;
    }
    if frame == Frame::Acrylic {
        let effects = see_through.then(|| {
            tauri::window::EffectsBuilder::new()
                .effect(tauri::window::Effect::Acrylic)
                .build()
        });
        if let Err(error) = window.set_effects(effects) {
            eprintln!("Agent HUD Statistics frame: {error}");
        }
        return;
    }
    let Ok(handle) = window.hwnd() else {
        return;
    };
    // Tauri's window handle comes from its own copy of the bindings: only the
    // raw value crosses over, and to the main thread.
    let raw = handle.0 as isize;
    let extend = if see_through { -1 } else { 0 };
    let run = move || {
        let hwnd = HWND(raw as *mut core::ffi::c_void);
        // SAFETY: the window lives while Tauri runs this on its own thread;
        // both calls only change how DWM composes it.
        unsafe {
            if frame == Frame::NoBlur && see_through {
                let off = DWM_BLURBEHIND {
                    dwFlags: DWM_BB_ENABLE,
                    fEnable: false.into(),
                    ..Default::default()
                };
                let _ = DwmEnableBlurBehindWindow(hwnd, &off);
            }
            let margins = MARGINS {
                cxLeftWidth: extend,
                cxRightWidth: extend,
                cyTopHeight: extend,
                cyBottomHeight: extend,
            };
            let _ = DwmExtendFrameIntoClientArea(hwnd, &margins);
        }
    };
    if let Err(error) = window.run_on_main_thread(run) {
        eprintln!("Agent HUD Statistics frame: {error}");
    }
}

#[cfg(test)]
mod tests {
    use super::Frame;

    #[test]
    fn the_frame_is_extended_unless_another_is_named() {
        assert_eq!(Frame::named(None), Frame::Extend);
        assert_eq!(Frame::named(Some("")), Frame::Extend);
        assert_eq!(Frame::named(Some("tao")), Frame::Tao);
        assert_eq!(Frame::named(Some("noblur")), Frame::NoBlur);
        assert_eq!(Frame::named(Some("acrylic")), Frame::Acrylic);
    }
}
