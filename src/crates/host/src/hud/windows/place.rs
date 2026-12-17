//! Placing a HUD window on Windows, where each screen may have its own scale.
//!
//! When Windows moves a window onto a screen of another scale
//! (WM_DPICHANGED), tao keeps the window's logical size. A window sized in
//! the new screen's pixels while it still stood on the old one therefore
//! shrinks or grows by the ratio of the two scales once it moves: a dock on
//! a 100% screen came out cut off after the window started on a 175% one
//! (Open #301). A hidden window may also take its screen's scale only when
//! shown. So the window is moved before it is sized, and once shown, laid
//! again where the system left it elsewhere: by then it has its screen's
//! scale, and the frame holds.
use super::super::{types::Mode, LogicalRect, Rect};
use crate::shell::hud_log;
use tauri::{PhysicalPosition, PhysicalSize};

/// Lays enough to cover a window that took a scale between moving and
/// being sized, then another when shown.
const LAYS: usize = 3;

/// Moves, sizes and shows the window at `frame` (physical pixels); show()
/// keeps focusable/focused disabled and never calls set_focus(). Returns the
/// frame the system gave it in the monitor's points.
pub(in super::super) fn place(
    window: &tauri::WebviewWindow,
    frame: Rect,
    _canvas: Rect,
    scale: f64,
    _mode: Mode,
) -> Result<LogicalRect, String> {
    let lay = || -> Result<(), String> {
        window
            .set_position(PhysicalPosition::new(frame.x, frame.y))
            .map_err(|error| error.to_string())?;
        window
            .set_size(PhysicalSize::new(frame.width, frame.height))
            .map_err(|error| error.to_string())
    };
    lay()?;
    window.show().map_err(|error| error.to_string())?;
    let mut placed = frame_of(window)?;
    for _ in 1..LAYS {
        if placed == frame {
            break;
        }
        hud_log::record(
            "hud-placed-again",
            &format!("asked={} got={}", text(frame), text(placed)),
        );
        lay()?;
        placed = frame_of(window)?;
    }
    Ok(LogicalRect {
        x: f64::from(placed.x) / scale,
        y: f64::from(placed.y) / scale,
        width: f64::from(placed.width) / scale,
        height: f64::from(placed.height) / scale,
    })
}

fn frame_of(window: &tauri::WebviewWindow) -> Result<Rect, String> {
    let position = window.outer_position().map_err(|error| error.to_string())?;
    let size = window.outer_size().map_err(|error| error.to_string())?;
    Ok(Rect {
        x: position.x,
        y: position.y,
        width: size.width,
        height: size.height,
    })
}

fn text(frame: Rect) -> String {
    format!("{}x{}@{},{}", frame.width, frame.height, frame.x, frame.y)
}
