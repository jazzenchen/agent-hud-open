use std::path::Path;

// The product only creates junctions on Windows. Exercise real symlinks on Unix.
pub(super) fn link_folder(link: &Path, target: &Path) -> std::io::Result<()> {
    std::os::unix::fs::symlink(target, link)
}
