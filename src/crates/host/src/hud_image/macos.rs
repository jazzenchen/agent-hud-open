//! Fast macOS image downscaling via Apple's native ImageIO (`sips`), keeping
//! 4K/8K backgrounds under a few hundred KB for instant HUD rendering and
//! offscreen screenshots without extra crate dependencies.
use std::{fs, path::Path, process::Command};

const MAX_EDGE: &str = "1440";

struct TempFile(std::path::PathBuf);
impl Drop for TempFile {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.0);
    }
}

pub(super) fn shrink(path: &Path, mime: &str) -> Option<(Vec<u8>, &'static str)> {
    let (format, out_mime, ext, quality) = match mime {
        "image/png" => ("png", "image/png", "png", None),
        "image/jpeg" | "image/webp" => ("jpeg", "image/jpeg", "jpg", Some("84")),
        _ => return None,
    };
    let out = TempFile(std::env::temp_dir().join(format!(
        "agent-hud-img-{}-{}.{ext}",
        std::process::id(),
        uuid::Uuid::new_v4()
    )));
    let mut cmd = Command::new("/usr/bin/sips");
    cmd.args(["-Z", MAX_EDGE, "-s", "format", format]);
    if let Some(q) = quality {
        cmd.args(["-s", "formatOptions", q]);
    }
    cmd.arg(path).arg("--out").arg(&out.0);
    let output = cmd.output().ok()?;
    if !output.status.success() {
        return None;
    }
    let bytes = fs::read(&out.0).ok()?;
    (!bytes.is_empty()).then_some((bytes, out_mime))
}
