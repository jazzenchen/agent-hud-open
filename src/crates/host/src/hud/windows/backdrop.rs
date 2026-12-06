//! Frosted glass under the HUD's pieces on Windows. The system's Acrylic
//! covers a whole window, and the HUD is one transparent window over its
//! whole canvas, so each piece the page names (the panel, a Simple dock, its
//! ends) gets a window of its own: borderless, never active, letting clicks
//! through, cut to the piece's rounded outline and kept just below the HUD.
//! The page lays one once its piece is still and takes it away before the
//! piece moves, as on a Mac, so these windows never have to follow a tween.
use std::cell::RefCell;
use std::collections::HashMap;

use windows::core::{s, w};
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, WPARAM};
use windows::Win32::Graphics::Gdi::{ClientToScreen, CreateRoundRectRgn, SetWindowRgn};
use windows::Win32::System::LibraryLoader::{GetModuleHandleW, GetProcAddress};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, IsWindow, RegisterClassW, SetWindowPos,
    ShowWindow, SWP_NOACTIVATE, SWP_SHOWWINDOW, SW_HIDE, WNDCLASSW, WS_EX_NOACTIVATE,
    WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_EX_TRANSPARENT, WS_POPUP,
};

use super::super::glass::GlassShape;

thread_local! {
    /// The backdrop windows laid, by HUD window and piece. Only the main
    /// thread, which owns them, touches it.
    static LAID: RefCell<HashMap<(isize, String), isize>> = RefCell::new(HashMap::new());
}

unsafe extern "system" fn procedure(
    hwnd: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    // WM_NCHITTEST: always "transparent", so the pointer reaches the HUD or
    // whatever lies under the backdrop.
    if message == 0x0084 {
        return LRESULT(-1);
    }
    DefWindowProcW(hwnd, message, wparam, lparam)
}

fn class() -> Option<windows::core::PCWSTR> {
    static REGISTERED: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    let name = w!("AgentHUDBackdrop");
    let ok = *REGISTERED.get_or_init(|| unsafe {
        let Ok(instance) = GetModuleHandleW(None) else {
            return false;
        };
        let class = WNDCLASSW {
            lpfnWndProc: Some(procedure),
            hInstance: instance.into(),
            lpszClassName: name,
            ..Default::default()
        };
        RegisterClassW(&class) != 0
    });
    ok.then_some(name)
}

/// SetWindowCompositionAttribute's accent: undocumented, but the one way to
/// put Acrylic under a window of any shape on Windows 10 and 11.
#[repr(C)]
struct Accent {
    state: u32,
    flags: u32,
    /// ABGR.
    gradient: u32,
    animation: u32,
}

#[repr(C)]
struct CompositionData {
    attribute: u32,
    data: *mut core::ffi::c_void,
    size: usize,
}

fn acrylic(hwnd: HWND, dark: bool) {
    let Some(set) = composition() else {
        return;
    };
    // ACCENT_ENABLE_ACRYLICBLURBEHIND with a faint tint of the look: the
    // page lays the look's own colour over it, as solid as its transparency.
    let mut accent = Accent {
        state: 4,
        flags: 2,
        gradient: if dark { 0x18_00_00_00 } else { 0x18_F7_F5_F5 },
        animation: 0,
    };
    let mut data = CompositionData {
        // WCA_ACCENT_POLICY
        attribute: 19,
        data: (&mut accent as *mut Accent).cast(),
        size: std::mem::size_of::<Accent>(),
    };
    // SAFETY: both structures live through the call.
    unsafe {
        set(hwnd, &mut data);
    }
}

type SetComposition = unsafe extern "system" fn(HWND, *mut CompositionData) -> i32;

/// SetWindowCompositionAttribute, found in user32.dll at run time: it is in
/// no import library, so linking it by name fails. None leaves the piece
/// without Acrylic, plainly see-through.
fn composition() -> Option<SetComposition> {
    static FOUND: std::sync::OnceLock<Option<usize>> = std::sync::OnceLock::new();
    let found = *FOUND.get_or_init(|| unsafe {
        let module = GetModuleHandleW(w!("user32.dll")).ok()?;
        GetProcAddress(module, s!("SetWindowCompositionAttribute")).map(|f| f as usize)
    });
    // SAFETY: the address is user32's SetWindowCompositionAttribute, whose
    // signature this type carries.
    found.map(|address| unsafe { std::mem::transmute::<usize, SetComposition>(address) })
}

/// Lays the backdrop `key` under `hud` at `shape` (the page's CSS pixels
/// from the web view's top-left, `scale` physical pixels each), or takes it
/// away. Only on the main thread.
pub(super) fn lay(hud: HWND, key: &str, shape: Option<GlassShape>, dark: bool, scale: f64) {
    let id = (hud.0 as isize, key.to_owned());
    let laid = LAID.with(|laid| laid.borrow().get(&id).copied());
    let Some(shape) = shape else {
        if let Some(raw) = laid {
            let backdrop = HWND(raw as *mut core::ffi::c_void);
            unsafe {
                let _ = ShowWindow(backdrop, SW_HIDE);
            }
        }
        return;
    };
    let backdrop = match laid.map(|raw| HWND(raw as *mut core::ffi::c_void)) {
        Some(backdrop) if unsafe { IsWindow(Some(backdrop)) }.as_bool() => backdrop,
        _ => {
            let Some(class) = class() else {
                return;
            };
            // SAFETY: a plain popup of our own class. Not owned by the HUD:
            // an owned window always stands above its owner.
            let created = unsafe {
                CreateWindowExW(
                    WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_TRANSPARENT,
                    class,
                    w!(""),
                    WS_POPUP,
                    0,
                    0,
                    1,
                    1,
                    None,
                    None,
                    GetModuleHandleW(None).ok().map(Into::into),
                    None,
                )
            };
            let Ok(created) = created else {
                return;
            };
            LAID.with(|laid| laid.borrow_mut().insert(id, created.0 as isize));
            created
        }
    };
    let mut origin = POINT::default();
    unsafe {
        let _ = ClientToScreen(hud, &mut origin);
    }
    let x = origin.x + (shape.x * scale).round() as i32;
    let y = origin.y + (shape.y * scale).round() as i32;
    let width = (shape.width * scale).round().max(1.) as i32;
    let height = (shape.height * scale).round().max(1.) as i32;
    let diameter = (shape.radius * 2. * scale).round() as i32;
    acrylic(backdrop, dark);
    // SAFETY: our own window; the region passes to the system with the call.
    unsafe {
        let region = CreateRoundRectRgn(0, 0, width + 1, height + 1, diameter, diameter);
        let _ = SetWindowRgn(backdrop, Some(region), true);
        // Just under the HUD, among the topmost windows.
        let _ = SetWindowPos(
            backdrop,
            Some(hud),
            x,
            y,
            width,
            height,
            SWP_NOACTIVATE | SWP_SHOWWINDOW,
        );
    }
}

/// Every backdrop of a HUD window, when it goes.
#[allow(dead_code)]
pub(super) fn drop_all(hud: HWND) {
    LAID.with(|laid| {
        laid.borrow_mut().retain(|(owner, _), raw| {
            if *owner != hud.0 as isize {
                return true;
            }
            unsafe {
                let _ = DestroyWindow(HWND(*raw as *mut core::ffi::c_void));
            }
            false
        })
    });
}
