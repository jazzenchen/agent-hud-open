//! Safe local image reader for custom HUD backgrounds and image controls.
//! Expands leading `~/`, checks allowed image extensions and size bounds,
//! downscales large 4K/8K raster images, and returns a `data:image/...;base64,...` URI.
use base64::Engine;
use std::{
    fs,
    path::{Component, Path, PathBuf},
    sync::{LazyLock, Mutex, PoisonError},
};

#[cfg(target_os = "macos")]
mod macos;
#[cfg(not(target_os = "macos"))]
mod other;

#[cfg(target_os = "macos")]
use macos as platform;
#[cfg(not(target_os = "macos"))]
use other as platform;

const MAX_BYTES: u64 = 40 * 1024 * 1024;
const SHRINK_OVER: u64 = 600_000;
const CACHE_CAP: usize = 16;

static CACHE: LazyLock<Mutex<Vec<(String, String)>>> = LazyLock::new(|| Mutex::new(Vec::new()));

fn mime_for(path: &Path) -> Option<&'static str> {
    match path.extension()?.to_str()?.to_ascii_lowercase().as_str() {
        "png" => Some("image/png"),
        "jpg" | "jpeg" => Some("image/jpeg"),
        "webp" => Some("image/webp"),
        "gif" => Some("image/gif"),
        "svg" => Some("image/svg+xml"),
        _ => None,
    }
}

fn expand(raw: &str) -> Result<PathBuf, String> {
    if raw.is_empty() || raw.contains('\0') {
        return Err("Image path is empty.".into());
    }
    let path = if let Some(rest) = raw.strip_prefix("~/") {
        let home = std::env::var_os("HOME")
            .or_else(|| std::env::var_os("USERPROFILE"))
            .ok_or("Home directory is unavailable.")?;
        PathBuf::from(home).join(rest)
    } else {
        PathBuf::from(raw)
    };
    if path
        .components()
        .any(|component| matches!(component, Component::ParentDir))
    {
        return Err("Image path may not contain parent (..) segments.".into());
    }
    if !path.is_absolute() {
        return Err("Image path must be absolute or start with ~/.".into());
    }
    Ok(path)
}

fn read_image_sync(src: &str) -> Result<String, String> {
    if src.starts_with("data:image/") {
        return Ok(src.to_owned());
    }
    if let Some(hit) = CACHE
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .iter()
        .find(|(k, _)| k == src)
        .map(|(_, v)| v.clone())
    {
        return Ok(hit);
    }
    let path = expand(src)?;
    let mime =
        mime_for(&path).ok_or("Unsupported image format; use png, jpg, jpeg, webp, gif or svg.")?;
    let meta = fs::metadata(&path).map_err(|e| format!("Image could not be read: {e}"))?;
    if !meta.is_file() {
        return Err("Image path does not point to a file.".into());
    }
    if meta.len() > MAX_BYTES {
        return Err("Image file exceeds the 40 MB limit.".into());
    }
    let (bytes, out_mime) = if meta.len() > SHRINK_OVER {
        if let Some((shrunk, shrunk_mime)) = platform::shrink(&path, mime) {
            if (shrunk.len() as u64) < meta.len() {
                (shrunk, shrunk_mime)
            } else {
                (
                    fs::read(&path).map_err(|e| format!("Image could not be read: {e}"))?,
                    mime,
                )
            }
        } else {
            (
                fs::read(&path).map_err(|e| format!("Image could not be read: {e}"))?,
                mime,
            )
        }
    } else {
        (
            fs::read(&path).map_err(|e| format!("Image could not be read: {e}"))?,
            mime,
        )
    };
    let data_url = format!(
        "data:{out_mime};base64,{}",
        base64::engine::general_purpose::STANDARD.encode(&bytes)
    );
    let mut cache = CACHE.lock().unwrap_or_else(PoisonError::into_inner);
    cache.retain(|(k, _)| k != src);
    cache.push((src.to_owned(), data_url.clone()));
    if cache.len() > CACHE_CAP {
        cache.remove(0);
    }
    Ok(data_url)
}

#[tauri::command]
pub(crate) async fn hud_read_image(path: String) -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(move || read_image_sync(&path))
        .await
        .map_err(|e| format!("Image worker failed: {e}"))?
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_traversal_relative_and_non_image_paths() {
        let traversal = std::env::temp_dir().join("..").join("secret.png");
        assert!(expand("").is_err());
        assert!(expand("relative/pic.png").is_err());
        assert!(expand("~/../secret.png").is_err());
        assert!(expand(traversal.to_str().unwrap()).is_err());
        assert!(mime_for(Path::new("x.txt")).is_none());
        assert_eq!(mime_for(Path::new("x.JPG")), Some("image/jpeg"));
        assert_eq!(mime_for(Path::new("x.svg")), Some("image/svg+xml"));
    }

    #[test]
    fn reads_small_svg_into_data_url() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("badge.svg");
        fs::write(&file, "<svg xmlns=\"http://www.w3.org/2000/svg\"/>").unwrap();
        let url = read_image_sync(file.to_str().unwrap()).unwrap();
        assert!(url.starts_with("data:image/svg+xml;base64,"), "{url}");
    }
}
