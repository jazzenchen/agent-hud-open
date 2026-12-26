//! The tray/menu-bar icon: macOS and Linux draw the 22 × 11 menu-bar
//! silhouette, while Windows draws the square Agent HUD app emblem.
#[cfg(target_os = "windows")]
mod windows;
#[cfg(target_os = "windows")]
use windows as platform;
#[cfg(not(target_os = "windows"))]
mod unix;
#[cfg(not(target_os = "windows"))]
use unix as platform;

pub(super) use platform::status_icon;
