//! SMAppService uses only public frameworks. The Mac never posts system
//! notifications: the HUD island is its alert surface.
pub(crate) use super::unix::{client_command_line, configure_client_command, stop_client};
use objc2::{
    msg_send,
    rc::Retained,
    runtime::{AnyClass, AnyObject, Bool},
};
use objc2_foundation::{NSBundle, NSError};
use serde_json::{json, Value};
use std::path::Path;
#[link(name = "ServiceManagement", kind = "framework")]
unsafe extern "C" {}
fn bundled() -> bool {
    let bundle = NSBundle::mainBundle();
    bundle.bundlePath().to_string().ends_with(".app") && bundle.bundleIdentifier().is_some()
}
fn service() -> Option<Retained<AnyObject>> {
    if !bundled() {
        return None;
    }
    let class = AnyClass::get(c"SMAppService")?;
    Some(unsafe { msg_send![class, mainAppService] })
}
fn login() -> Value {
    let Some(service) = service() else {
        return json!({"supported":false,"enabled":false,"status":"unavailable","notice":"Launch at login requires a real app bundle on macOS 13 or later."});
    };
    let status: isize = unsafe { msg_send![&*service, status] };
    let notice = match status {
        2 => Some(format!(
            "Approve {} in System Settings → General → Login Items.",
            app_name()
        )),
        3 => Some("The login service was not found in this app bundle.".to_owned()),
        _ => None,
    };
    json!({"supported":true,"enabled":status==1,"status":match status {1=>"enabled",2=>"requires-approval",0=>"disabled",_=>"unavailable"},"notice":notice})
}
/// The name Login Items lists: this app bundle's own, so each build says its own.
fn app_name() -> String {
    let path = NSBundle::mainBundle().bundlePath().to_string();
    Path::new(&path)
        .file_stem()
        .and_then(|stem| stem.to_str())
        .unwrap_or("Agent HUD")
        .to_owned()
}
/// Returns whether the login item status may have changed.
pub(super) fn register_if_never_registered() -> bool {
    let Some(service) = service() else {
        return true;
    };
    let current: isize = unsafe { msg_send![&*service, status] };
    if current == 0 {
        let mut error: *mut NSError = std::ptr::null_mut();
        let _: Bool = unsafe { msg_send![&*service, registerAndReturnError: &mut error] };
    }
    true
}
pub(super) fn set_login(_identifier: &str, enabled: bool) -> Result<(), String> {
    let service = service().ok_or("Launch at login requires a real macOS app bundle")?;
    let current: isize = unsafe { msg_send![&*service, status] };
    if enabled && current == 1 || !enabled && current == 0 {
        return Ok(());
    }
    let mut error: *mut NSError = std::ptr::null_mut();
    let success: Bool = unsafe {
        if enabled {
            msg_send![&*service,registerAndReturnError:&mut error]
        } else {
            msg_send![&*service,unregisterAndReturnError:&mut error]
        }
    };
    if success.as_bool() {
        Ok(())
    } else {
        Err("macOS could not update the login item; check Login Items in System Settings.".into())
    }
}
pub(super) fn status(_identifier: &str) -> Result<Value, String> {
    Ok(json!({"platform":"macos","launchAtLogin":login()}))
}

pub(crate) fn private_output(options: &mut std::fs::OpenOptions) {
    use std::os::unix::fs::OpenOptionsExt;
    options.mode(0o600);
}

/// This runs on a blocking worker. Present the panel on the main thread,
/// without holding the hook owner or backend locks while the user chooses.
pub(crate) fn pick_agent_path(app: &tauri::AppHandle, pick: &str) -> Result<Value, String> {
    let directory = match pick {
        "directory" | "agent_dir" => true,
        "executable" | "icon" => false,
        _ => return Err("Unknown agent path".into()),
    };
    let show_hidden = pick != "icon";
    let (send, receive) = std::sync::mpsc::channel();
    app.run_on_main_thread(move || {
        use objc2::MainThreadMarker;
        use objc2_app_kit::{NSModalResponseOK, NSOpenPanel};
        let panel = NSOpenPanel::openPanel(MainThreadMarker::new().expect("main thread"));
        panel.setCanChooseFiles(!directory);
        panel.setCanChooseDirectories(directory);
        panel.setCanCreateDirectories(directory);
        panel.setShowsHiddenFiles(show_hidden);
        panel.setTreatsFilePackagesAsDirectories(!directory);
        panel.setAllowsMultipleSelection(false);
        let path = (panel.runModal() == NSModalResponseOK)
            .then(|| panel.URL()?.path().map(|s| s.to_string()))
            .flatten();
        let _ = send.send(path);
    })
    .map_err(|e| e.to_string())?;
    let Some(selected) = receive.recv().map_err(|e| e.to_string())? else {
        return Ok(Value::Null);
    };
    match pick {
        "icon" => {
            let data_url =
                agent_hud_runtime::hooks::custom::load_icon_file(std::path::Path::new(&selected))?;
            Ok(Value::String(data_url))
        }
        "agent_dir" => {
            let info = agent_hud_runtime::hooks::custom_bridge::plugins::inspect_directory(
                std::path::Path::new(&selected),
            )?;
            serde_json::to_value(info).map_err(|e| e.to_string())
        }
        _ => Ok(Value::String(selected)),
    }
}
