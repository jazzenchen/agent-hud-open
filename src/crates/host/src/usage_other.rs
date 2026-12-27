pub(crate) fn install(_: &tauri::AppHandle, _: &agent_hud_runtime::Runtime) {}
pub(crate) fn select(_: &tauri::AppHandle, _: &str) {}
pub(crate) fn menu_label(_: &tauri::AppHandle) -> Option<&'static str> {
    None
}
