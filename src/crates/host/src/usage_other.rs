pub(crate) fn install(_: &tauri::AppHandle, _: &agent_hud_runtime::Runtime) {}
pub(crate) fn select(_: &tauri::AppHandle, _: &str) {}
pub(crate) fn menu_items(_: &tauri::AppHandle) -> Vec<(&'static str, &'static str)> {
    vec![]
}
