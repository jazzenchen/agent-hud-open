use super::*;

const UNAVAILABLE: &str = "Sharing Codex Desktop is unavailable on this platform";
pub(super) fn ready(_: &Path, _: Duration) -> std::result::Result<StdioServer, String> {
    Err(UNAVAILABLE.into())
}
pub(super) fn publish(_: &Path) -> std::result::Result<bool, String> {
    Err(UNAVAILABLE.into())
}
pub(super) fn withdraw(_: &Path) -> std::result::Result<(), String> {
    Ok(())
}
pub(super) fn frames(_: &Path, _: Duration) -> Result<Box<dyn process::Frames>> {
    Err(Failure::Unsupported(UNAVAILABLE.into()))
}
