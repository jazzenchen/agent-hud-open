//! The few gtk-layer-shell calls the HUD makes, bound to the C library
//! directly. The `gtk-layer-shell` crate stopped at gtk 0.18; Tauri 2.13
//! runs on gtk 0.19, and two gtk-sys versions cannot link one GTK.
//! Values and signatures follow gtk-layer-shell 0.6's `gtk-layer-shell.h`.
use gtk::{
    gdk,
    glib::translate::{from_glib_none, ToGlibPtr},
};
use std::ffi::{c_char, c_int, CString};

type GBoolean = c_int;

#[link(name = "gtk-layer-shell")]
extern "C" {
    fn gtk_layer_is_supported() -> GBoolean;
    fn gtk_layer_init_for_window(window: *mut gtk::ffi::GtkWindow);
    fn gtk_layer_is_layer_window(window: *mut gtk::ffi::GtkWindow) -> GBoolean;
    fn gtk_layer_set_namespace(window: *mut gtk::ffi::GtkWindow, name_space: *const c_char);
    fn gtk_layer_set_layer(window: *mut gtk::ffi::GtkWindow, layer: c_int);
    fn gtk_layer_set_keyboard_mode(window: *mut gtk::ffi::GtkWindow, mode: c_int);
    fn gtk_layer_set_exclusive_zone(window: *mut gtk::ffi::GtkWindow, exclusive_zone: c_int);
    fn gtk_layer_set_anchor(window: *mut gtk::ffi::GtkWindow, edge: c_int, anchor: GBoolean);
    fn gtk_layer_set_monitor(window: *mut gtk::ffi::GtkWindow, monitor: *mut gdk::ffi::GdkMonitor);
    fn gtk_layer_get_monitor(window: *mut gtk::ffi::GtkWindow) -> *mut gdk::ffi::GdkMonitor;
}

/// `GtkLayerShellLayer`.
#[derive(Clone, Copy)]
pub(crate) enum Layer {
    Overlay = 3,
}

/// `GtkLayerShellEdge`.
#[derive(Clone, Copy)]
pub(crate) enum Edge {
    Left = 0,
    Right = 1,
    Top = 2,
    Bottom = 3,
}

/// `GtkLayerShellKeyboardMode`.
#[derive(Clone, Copy)]
pub(crate) enum KeyboardMode {
    None = 0,
    OnDemand = 2,
}

pub(crate) fn is_supported() -> bool {
    unsafe { gtk_layer_is_supported() != 0 }
}

/// gtk-layer-shell's calls on a GTK window. Each must run on the GTK thread.
pub(crate) trait LayerShell {
    fn is_layer_window(&self) -> bool;
    fn init_layer_shell(&self);
    fn set_namespace(&self, name: &str);
    fn set_layer(&self, layer: Layer);
    fn set_keyboard_mode(&self, mode: KeyboardMode);
    fn set_exclusive_zone(&self, zone: i32);
    fn set_anchor(&self, edge: Edge, anchored: bool);
    fn set_monitor(&self, monitor: &gdk::Monitor);
    fn monitor(&self) -> Option<gdk::Monitor>;
}

impl LayerShell for gtk::Window {
    fn is_layer_window(&self) -> bool {
        unsafe { gtk_layer_is_layer_window(self.to_glib_none().0) != 0 }
    }
    fn init_layer_shell(&self) {
        unsafe { gtk_layer_init_for_window(self.to_glib_none().0) }
    }
    fn set_namespace(&self, name: &str) {
        let name = CString::new(name).unwrap_or_default();
        unsafe { gtk_layer_set_namespace(self.to_glib_none().0, name.as_ptr()) }
    }
    fn set_layer(&self, layer: Layer) {
        unsafe { gtk_layer_set_layer(self.to_glib_none().0, layer as c_int) }
    }
    fn set_keyboard_mode(&self, mode: KeyboardMode) {
        unsafe { gtk_layer_set_keyboard_mode(self.to_glib_none().0, mode as c_int) }
    }
    fn set_exclusive_zone(&self, zone: i32) {
        unsafe { gtk_layer_set_exclusive_zone(self.to_glib_none().0, zone) }
    }
    fn set_anchor(&self, edge: Edge, anchored: bool) {
        unsafe { gtk_layer_set_anchor(self.to_glib_none().0, edge as c_int, anchored.into()) }
    }
    fn set_monitor(&self, monitor: &gdk::Monitor) {
        unsafe { gtk_layer_set_monitor(self.to_glib_none().0, monitor.to_glib_none().0) }
    }
    fn monitor(&self) -> Option<gdk::Monitor> {
        unsafe { from_glib_none(gtk_layer_get_monitor(self.to_glib_none().0)) }
    }
}
