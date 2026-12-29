use super::*;

const UNAVAILABLE: &str = "Sharing Codex Desktop is only available on macOS";
pub(super) fn ready(_: &Path) -> std::result::Result<StdioServer, String> {
    Err(UNAVAILABLE.into())
}
pub(super) fn publish(_: &Path) -> std::result::Result<bool, String> {
    Err(UNAVAILABLE.into())
}
pub(super) fn withdraw(_: &Path) -> std::result::Result<(), String> {
    Ok(())
}
pub(super) fn open(_: &Path, _: Duration) -> Result<StdioServer> {
    Err(Failure::Unsupported(UNAVAILABLE.into()))
}
