//! Only the desktop host installs this transport. CLI helpers cannot operate windows.
use super::{Failure, Result};

pub(super) fn available(id: Option<&str>) -> bool {
    #[cfg(target_os = "macos")]
    return crate::os::gemini::available(id);
    #[cfg(not(target_os = "macos"))]
    {
        let _ = id;
        false
    }
}
pub(super) fn bound(id: &str, call: &str) -> bool {
    #[cfg(target_os = "macos")]
    return crate::os::gemini::bound(id, call);
    #[cfg(not(target_os = "macos"))]
    {
        let _ = (id, call);
        false
    }
}
pub(super) fn submit(
    id: Option<&str>,
    text: &str,
    origin: Option<&str>,
) -> Result<(String, String)> {
    if !origin.map_or_else(|| available(id), |call| bound(id.unwrap_or_default(), call)) {
        return Err(Failure::Unavailable(
            "Enable Gemini Desktop window access and open Chat on this Mac".into(),
        ));
    }
    #[cfg(target_os = "macos")]
    return crate::os::gemini::submit(id, text, origin);
    #[cfg(not(target_os = "macos"))]
    {
        let _ = text;
        Err(Failure::Unsupported("Gemini Desktop requires macOS".into()))
    }
}
