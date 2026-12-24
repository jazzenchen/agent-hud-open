//! Only the desktop host installs this transport. CLI helpers cannot operate windows.
use super::{Failure, Result};

pub(super) use crate::os::gemini::{available, bound};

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
    crate::os::gemini::submit(id, text, origin)
}
