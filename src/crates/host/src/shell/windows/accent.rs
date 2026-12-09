//! Acrylic laid with SetWindowCompositionAttribute's accent: undocumented,
//! but the one Acrylic on Windows 10 and 11 that takes a window of any shape,
//! a tint of our own, and stays while the window is inactive (the system
//! backdrop Tauri lays turns to a flat grey then, and is as light or dark as
//! the window's theme only). Statistics and the HUD's pieces both use it.
use windows::core::{s, w};
use windows::Win32::Foundation::HWND;
use windows::Win32::System::LibraryLoader::{GetModuleHandleW, GetProcAddress};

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

/// Lays Acrylic under `hwnd` with a faint tint of the look (`Some(dark)`),
/// or takes it away (`None`). The page lays the look's own colour over it,
/// as solid as its transparency.
pub(crate) fn acrylic(hwnd: HWND, look: Option<bool>) {
    let Some(set) = composition() else {
        return;
    };
    let mut accent = Accent {
        // ACCENT_ENABLE_ACRYLICBLURBEHIND, or ACCENT_DISABLED.
        state: if look.is_some() { 4 } else { 0 },
        // No flags: with 2 the tint is laid as good as solid (a dark one
        // near black, a light one a pale wash), which hid the desktop.
        flags: 0,
        gradient: match look {
            Some(true) => 0x18_00_00_00,
            _ => 0x18_F7_F5_F5,
        },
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
/// no import library, so linking it by name fails. None leaves the window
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
