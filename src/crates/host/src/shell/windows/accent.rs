//! Acrylic laid with SetWindowCompositionAttribute's accent: undocumented,
//! but an Acrylic that takes a tint of our own and stays while the window is
//! inactive (the system backdrop Tauri lays turns to a flat grey then, and is
//! as light or dark as the window's theme only). It covers the whole window,
//! whatever its region, so only Statistics, a rectangle, uses it; the HUD's
//! rounded pieces draw the same blur through the compositor
//! (hud/windows/backdrop.rs). Both take their tint from `tint`.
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

/// Windows' glass in a look: light or dark, the regular glass or the clear.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Glass {
    pub(crate) dark: bool,
    pub(crate) regular: bool,
}

/// The tint over the glass's blur, as alpha, red, green, blue: the regular
/// glass carries the look's own light or dark, as Liquid Glass's regular
/// style does; the clear one only a breath of it.
pub(crate) fn tint(glass: Glass) -> (u8, u8, u8, u8) {
    let alpha = if glass.regular { 0x99 } else { 0x18 };
    if glass.dark {
        (alpha, 0x1C, 0x1C, 0x1E)
    } else {
        (alpha, 0xF5, 0xF5, 0xF7)
    }
}

/// Lays Acrylic under `hwnd` in `glass`'s tint, or takes it away (`None`).
/// The page lays the look's own colour over it, as solid as its
/// transparency.
pub(crate) fn acrylic(hwnd: HWND, glass: Option<Glass>) {
    let Some(set) = composition() else {
        return;
    };
    let mut accent = Accent {
        // ACCENT_ENABLE_ACRYLICBLURBEHIND, or ACCENT_DISABLED.
        state: if glass.is_some() { 4 } else { 0 },
        // No flags: with 2 the tint is laid as good as solid (a dark one
        // near black, a light one a pale wash), which hid the desktop.
        flags: 0,
        gradient: glass.map_or(0, |glass| {
            let (a, r, g, b) = tint(glass);
            u32::from_be_bytes([a, b, g, r])
        }),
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
