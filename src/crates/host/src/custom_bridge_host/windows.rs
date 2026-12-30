use super::*;
pub(super) fn install(data: &Path, executable: &Path, allowed_ids: &[String]) {
    if let Err(error) = reconcile(data, executable, allowed_ids) {
        eprintln!("Agent HUD custom bridge host manifest: {error}");
        return;
    }
    let manifest_path = data.join(format!("{NAME}.json"));
    if let Some(path_str) = manifest_path.to_str() {
        register_windows_registry(path_str);
    }
}
const WINDOWS_BROWSER_HOST_KEYS: &[&str] = &[
    "Software\\Google\\Chrome\\NativeMessagingHosts\\app.agenthud.bridge",
    "Software\\Microsoft\\Edge\\NativeMessagingHosts\\app.agenthud.bridge",
    "Software\\BraveSoftware\\Brave-Browser\\NativeMessagingHosts\\app.agenthud.bridge",
    "Software\\Chromium\\NativeMessagingHosts\\app.agenthud.bridge",
];

fn register_windows_registry(manifest_path: &str) {
    use windows_registry::CURRENT_USER;
    for subkey in WINDOWS_BROWSER_HOST_KEYS {
        if let Ok(key) = CURRENT_USER.create(subkey) {
            if let Err(error) = key.set_string("", manifest_path) {
                eprintln!("Agent HUD custom bridge registry ({subkey}): {error}");
            }
        }
    }
}
pub(super) fn run_relay(data: &Path) -> i32 {
    agent_hud_runtime::hooks::custom_bridge::relay_stdio(data)
}
