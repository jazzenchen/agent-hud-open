//! The application shell's place in the operating system. Each host file
//! provides the same items, and callers never branch on the operating system:
//!   install(app)              at launch: global shortcut and initial Dock state
//!   window_opened(window)     Settings, Statistics or a sign-in window is about to show
//!   in_sight(label)           whether that window can be seen, where the system tells it (on macOS
//!                             not on another desktop, minimized or wholly covered); true elsewhere
//!   windows_changed(app)      Settings or Statistics was closed or hidden
//!   reopened(event)           the user asked for the app again (Dock click)
//!   toolbar_chrome(b)         a toolbar in the title bar (Settings, Statistics, markup); on Windows the
//!                             window has no system title bar and the page draws its caption buttons
//!   caption_center(w)        vertical center of the native window buttons in points, if present
//!   snap_layouts(w)           shows the system's snap layouts for a window whose page draws its own
//!                             maximize button (Windows 11), or nothing
//!   see_through(b)            a window whose ground can let the desktop through (Statistics)
//!   SEE_THROUGH               whether this system draws such a ground
//!   window_ground(w, see, dark, glass, regular) tells the window whether its ground lets the desktop
//!                             through, and lays the system's glass behind it with the glass switch on;
//!                             answers whether the page lays the ground's colour itself
//!                             (over glass, or where the native ground is clear or solid only)
//!   window_resized(w)         Statistics was resized: its glass follows once the size settles
//!   glass_available()         the glass this system draws: "liquid", "frosted" or none
//!   glass_tint()              how tinted the person set the system's own glass, 0 to 1, or none
//!   pointer_monitor(app)      the screen under the pointer
//!   system_languages()       the system's languages, before any setting is read
//!   alert(title, body, ok)    a blocking message, before the app starts
//!   clip_shortcut(app, key)   holds the clipboard window's shortcut, or none
//!   CLIP_SHORTCUT             whether this system can hold that shortcut
#[cfg(target_os = "macos")]
#[path = "macos.rs"]
mod host;
#[cfg(target_os = "windows")]
#[path = "windows.rs"]
mod host;
#[cfg(target_os = "linux")]
#[path = "linux.rs"]
mod host;
/// The Acrylic Statistics and the HUD's pieces lay on Windows.
#[cfg(target_os = "windows")]
pub(crate) use host::accent;
/// The HUD log on Windows: WebView2 failures, display and power changes.
#[cfg(target_os = "windows")]
pub(crate) use host::hud_log;
pub(crate) use host::{
    alert, caption_center, clip_shortcut, glass_available, glass_tint, in_sight, install,
    pointer_monitor, prepare, reopened, see_through, snap_layouts, system_languages,
    toolbar_chrome, window_ground, window_opened, window_resized, windows_changed, CLIP_SHORTCUT,
    SEE_THROUGH,
};
