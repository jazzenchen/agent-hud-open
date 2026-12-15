//! Fallback image downscaler for non-macOS hosts: shrinks large PNGs through
//! the shared pure-Rust PNG thumbnailer.
use std::{fs, path::Path};

const MAX_PNG_BOX: (u32, u32) = (1440, 1080);

pub(super) fn shrink(path: &Path, mime: &str) -> Option<(Vec<u8>, &'static str)> {
    if mime != "image/png" {
        return None;
    }
    let bytes = fs::read(path).ok()?;
    let url = crate::inspect::thumbnail::data_url_within(&bytes, MAX_PNG_BOX)?;
    let encoded = url.strip_prefix("data:image/png;base64,")?;
    let decoded =
        base64::Engine::decode(&base64::engine::general_purpose::STANDARD, encoded).ok()?;
    Some((decoded, "image/png"))
}
