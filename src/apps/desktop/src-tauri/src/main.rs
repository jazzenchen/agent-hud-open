#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    // This build installs its own hooks and MCP fittings: the canonical
    // executable is where clients should start it from. A packaged macOS
    // app names itself; AGENTHUD_CANONICAL_EXECUTABLE overrides it (a fork
    // installed beside the release); a bare development binary names
    // nothing, so a dev run never rewrites a client's settings to point
    // at a build directory.
    let canonical_executable = std::env::var_os("AGENTHUD_CANONICAL_EXECUTABLE")
        .map(std::path::PathBuf::from)
        .filter(|path| !path.as_os_str().is_empty())
        .or_else(|| {
            let exe = std::env::current_exe().ok()?;
            let text = exe.to_string_lossy();
            text.contains(".app/Contents/MacOS/").then_some(exe)
        });
    agent_hud_host::run_with_options(
        tauri::generate_context!(),
        None,
        agent_hud_host::HostOptions {
            canonical_executable,
        },
    );
}
