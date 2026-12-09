//! Frosted glass under the HUD's pieces on Windows. The HUD is one
//! transparent window over its whole canvas, so each piece the page names
//! (the panel, a Simple dock, its ends) gets a window of its own: borderless,
//! never active, letting clicks through and kept just below the HUD. The
//! compositor draws the glass in it: the blurred desktop behind the window
//! (the host backdrop, the blur Acrylic is made of) under the look's tint,
//! cut to the piece's rounded outline. Acrylic laid through the window's
//! accent ignores the window's region and fills its whole rectangle, which
//! showed as a box behind a Simple dock's rounded ends. The page lays a
//! piece's glass once it is still and takes it away before it moves, as on a
//! Mac, so these windows never have to follow a tween.
use std::cell::RefCell;
use std::collections::HashMap;

use windows::core::{w, Interface, BOOL};
use windows::System::{DispatcherQueue, DispatcherQueueController};
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, WPARAM};
use windows::Win32::Graphics::Dwm::{DwmSetWindowAttribute, DWMWA_USE_HOSTBACKDROPBRUSH};
use windows::Win32::Graphics::Gdi::ClientToScreen;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::WinRT::Composition::ICompositorDesktopInterop;
use windows::Win32::System::WinRT::{
    CreateDispatcherQueueController, DispatcherQueueOptions, DQTAT_COM_NONE, DQTYPE_THREAD_CURRENT,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, RegisterClassW, SetWindowPos, ShowWindow,
    SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SWP_SHOWWINDOW, SW_HIDE, WNDCLASSW, WS_EX_NOACTIVATE,
    WS_EX_NOREDIRECTIONBITMAP, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_EX_TRANSPARENT, WS_POPUP,
};
use windows::UI::Color;
use windows::UI::Composition::Desktop::DesktopWindowTarget;
use windows::UI::Composition::{
    CompositionColorBrush, CompositionRoundedRectangleGeometry, Compositor,
};
use windows_numerics::Vector2;

use super::super::glass::GlassShape;
use crate::shell::accent::{tint, Glass};

/// One piece's glass: its window and what the compositor draws in it.
struct Backdrop {
    window: HWND,
    tint: CompositionColorBrush,
    outline: CompositionRoundedRectangleGeometry,
    /// Holds the drawing on the window.
    _target: DesktopWindowTarget,
}

thread_local! {
    /// The backdrops laid, by HUD window and piece. Only the main thread,
    /// which owns them, touches it.
    static LAID: RefCell<HashMap<(isize, String), Backdrop>> = RefCell::new(HashMap::new());
    /// The compositor, made on first use, with the dispatcher queue it needs
    /// when the thread has none of its own; None where it cannot be made.
    static COMPOSITOR: RefCell<Option<Option<(Compositor, Option<DispatcherQueueController>)>>> =
        const { RefCell::new(None) };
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

fn compositor() -> Option<Compositor> {
    COMPOSITOR.with(|made| {
        made.borrow_mut()
            .get_or_insert_with(|| {
                // A compositor needs a dispatcher queue on its thread.
                let queue = if DispatcherQueue::GetForCurrentThread().is_ok() {
                    None
                } else {
                    let options = DispatcherQueueOptions {
                        dwSize: std::mem::size_of::<DispatcherQueueOptions>() as u32,
                        threadType: DQTYPE_THREAD_CURRENT,
                        apartmentType: DQTAT_COM_NONE,
                    };
                    match unsafe { CreateDispatcherQueueController(options) } {
                        Ok(queue) => Some(queue),
                        Err(error) => {
                            eprintln!("Agent HUD glass queue: {error}");
                            return None;
                        }
                    }
                };
                match Compositor::new() {
                    Ok(compositor) => Some((compositor, queue)),
                    Err(error) => {
                        eprintln!("Agent HUD glass compositor: {error}");
                        None
                    }
                }
            })
            .as_ref()
            .map(|(compositor, _)| compositor.clone())
    })
}

fn color((a, r, g, b): (u8, u8, u8, u8)) -> Color {
    Color {
        A: a,
        R: r,
        G: g,
        B: b,
    }
}

/// The host backdrop under a tint, clipped to a rounded rectangle, on
/// `window`.
fn draw(compositor: &Compositor, window: HWND, glass: Glass) -> windows::core::Result<Backdrop> {
    let interop: ICompositorDesktopInterop = compositor.cast()?;
    let target = unsafe { interop.CreateDesktopWindowTarget(window, false)? };
    let whole = Vector2 { X: 1., Y: 1. };
    let root = compositor.CreateContainerVisual()?;
    root.SetRelativeSizeAdjustment(whole)?;
    let blur = compositor.CreateSpriteVisual()?;
    blur.SetBrush(&compositor.CreateHostBackdropBrush()?)?;
    blur.SetRelativeSizeAdjustment(whole)?;
    let brush = compositor.CreateColorBrushWithColor(color(tint(glass)))?;
    let tinted = compositor.CreateSpriteVisual()?;
    tinted.SetBrush(&brush)?;
    tinted.SetRelativeSizeAdjustment(whole)?;
    root.Children()?.InsertAtTop(&blur)?;
    root.Children()?.InsertAtTop(&tinted)?;
    let outline = compositor.CreateRoundedRectangleGeometry()?;
    root.SetClip(&compositor.CreateGeometricClipWithGeometry(&outline)?)?;
    target.SetRoot(&root)?;
    Ok(Backdrop {
        window,
        tint: brush,
        outline,
        _target: target,
    })
}

fn make(glass: Glass) -> Option<Backdrop> {
    let class = class()?;
    let compositor = compositor()?;
    // SAFETY: a plain popup of our own class, with no surface of its own:
    // the compositor draws all of it. Not owned by the HUD: an owned window
    // always stands above its owner.
    let window = unsafe {
        CreateWindowExW(
            WS_EX_NOREDIRECTIONBITMAP
                | WS_EX_NOACTIVATE
                | WS_EX_TOOLWINDOW
                | WS_EX_TOPMOST
                | WS_EX_TRANSPARENT,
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
    }
    .ok()?;
    let on = BOOL::from(true);
    // SAFETY: our own window; the value lives through the call. Without it
    // the host backdrop draws nothing.
    unsafe {
        let _ = DwmSetWindowAttribute(
            window,
            DWMWA_USE_HOSTBACKDROPBRUSH,
            (&on as *const BOOL).cast(),
            std::mem::size_of::<BOOL>() as u32,
        );
    }
    match draw(&compositor, window, glass) {
        Ok(backdrop) => Some(backdrop),
        Err(error) => {
            eprintln!("Agent HUD glass: {error}");
            unsafe {
                let _ = DestroyWindow(window);
            }
            None
        }
    }
}

/// Lays the backdrop `key` under `hud` at `shape` (the page's CSS pixels
/// from the web view's top-left, `scale` physical pixels each) in `glass`,
/// or takes it away. Only on the main thread.
pub(super) fn lay(hud: HWND, key: &str, shape: Option<GlassShape>, glass: Glass, scale: f64) {
    let id = (hud.0 as isize, key.to_owned());
    let Some(shape) = shape else {
        LAID.with(|laid| {
            if let Some(backdrop) = laid.borrow().get(&id) {
                unsafe {
                    let _ = ShowWindow(backdrop.window, SW_HIDE);
                }
            }
        });
        return;
    };
    let mut origin = POINT::default();
    unsafe {
        let _ = ClientToScreen(hud, &mut origin);
    }
    let x = origin.x + (shape.x * scale).round() as i32;
    let y = origin.y + (shape.y * scale).round() as i32;
    let width = (shape.width * scale).round().max(1.) as i32;
    let height = (shape.height * scale).round().max(1.) as i32;
    let radius = (shape.radius * scale) as f32;
    LAID.with(|laid| {
        let mut laid = laid.borrow_mut();
        if !laid.contains_key(&id) {
            let Some(backdrop) = make(glass) else {
                return;
            };
            laid.insert(id.clone(), backdrop);
        }
        let backdrop = &laid[&id];
        let drawn = backdrop
            .tint
            .SetColor(color(tint(glass)))
            .and_then(|()| {
                backdrop.outline.SetSize(Vector2 {
                    X: width as f32,
                    Y: height as f32,
                })
            })
            .and_then(|()| {
                backdrop.outline.SetCornerRadius(Vector2 {
                    X: radius,
                    Y: radius,
                })
            });
        if let Err(error) = drawn {
            eprintln!("Agent HUD glass: {error}");
        }
        // SAFETY: our own window. Just under the HUD, among the topmost
        // windows.
        unsafe {
            let _ = SetWindowPos(
                backdrop.window,
                Some(hud),
                x,
                y,
                width,
                height,
                SWP_NOACTIVATE | SWP_SHOWWINDOW,
            );
        }
    });
}

/// Puts every backdrop of `hud` just under it again, after the HUD was set
/// topmost anew. A hidden one stays hidden. Only on the main thread.
pub(super) fn restack(hud: HWND) {
    LAID.with(|laid| {
        for ((owner, _), backdrop) in laid.borrow().iter() {
            if *owner != hud.0 as isize {
                continue;
            }
            // SAFETY: our own window, kept just under the HUD.
            unsafe {
                let _ = SetWindowPos(
                    backdrop.window,
                    Some(hud),
                    0,
                    0,
                    0,
                    0,
                    SWP_NOACTIVATE | SWP_NOMOVE | SWP_NOSIZE,
                );
            }
        }
    });
}

/// Every backdrop of a HUD window, when it goes.
#[allow(dead_code)]
pub(super) fn drop_all(hud: HWND) {
    LAID.with(|laid| {
        laid.borrow_mut().retain(|(owner, _), backdrop| {
            if *owner != hud.0 as isize {
                return true;
            }
            unsafe {
                let _ = DestroyWindow(backdrop.window);
            }
            false
        })
    });
}
