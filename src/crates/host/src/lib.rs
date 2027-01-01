use agent_hud_runtime::Runtime;
use std::sync::Arc;
use tauri::Manager;

use agent_hud_hud::{bots, presentation, vendors};

mod activity;
mod appearance;
mod auxiliary;
mod backend;
mod capture;
mod claude_plugin;
mod cli;
mod client_cli;
mod coordinator;
mod custom_bridge_host;
mod deepseek_plugin;
mod demo;
pub mod extension;
mod glass_lab;
#[cfg(target_os = "macos")]
mod glass_window;
mod held;
mod hud;
mod hud_image;
mod inspect;
mod instance;
mod launch_check;
mod mcp_clients;
mod messages;
mod phones;
mod picture;
mod placement;
mod requests;
mod screens;
mod service;
mod session_actions;
mod shell;
mod system;
mod tools;
mod tray;
#[cfg(target_os = "windows")]
#[path = "usage_windows.rs"]
mod usage;
#[cfg(not(target_os = "windows"))]
#[path = "usage_other.rs"]
mod usage;
mod web_sign_in;
mod window_caption;
mod window_events;

use service::Service;

/// Immutable process-wide startup mode, shared by Settings, Statistics and every HUD.
#[derive(Clone, Copy, serde::Serialize)]
struct AppState {
    demo: bool,
}

#[tauri::command]
fn startup_mode(state: tauri::State<'_, AppState>) -> AppState {
    *state.inner()
}

#[derive(Clone, Default)]
pub struct HostOptions {
    /// The program client integrations call back into for this launch.
    pub canonical_executable: Option<std::path::PathBuf>,
}

impl HostOptions {
    fn desktop() -> Self {
        Self {
            canonical_executable: agent_hud_runtime::desktop_integration_executable(),
        }
    }
}

pub fn run_with_context(
    context: tauri::Context<tauri::Wry>,
    extension: Option<Arc<dyn extension::ProductExtension>>,
) {
    run_with_options(context, extension, HostOptions::desktop())
}
pub fn run_with_options(
    mut context: tauri::Context<tauri::Wry>,
    extension: Option<Arc<dyn extension::ProductExtension>>,
    options: HostOptions,
) {
    let arguments = std::env::args().collect::<Vec<_>>();
    if let Some(status) = cli::entry(&arguments) {
        std::process::exit(status);
    }
    if let Some(status) = agent_hud_runtime::hooks::entry(&arguments) {
        std::process::exit(status);
    }
    let demo = demo::wanted(&arguments);
    let mut demo_script = match demo::script(&arguments) {
        Ok(script) => script,
        Err(error) => {
            eprintln!("{error}");
            std::process::exit(2);
        }
    };
    agent_hud_runtime::l10n::set_system_languages(&shell::system_languages());
    // The system's language until the stored settings are read.
    agent_hud_runtime::l10n::follow(&serde_json::Value::Null);
    let instance = if demo {
        None
    } else {
        match instance::claim(options.canonical_executable.is_some()) {
            instance::Launch::Run(locks) => Some(locks),
            instance::Launch::HandOver(lock) => {
                if !agent_hud_runtime::instance::hand_over(&lock) {
                    instance::refuse(None);
                }
                std::process::exit(0);
            }
            instance::Launch::Refused(holder) => {
                instance::refuse(holder.as_deref());
                std::process::exit(0);
            }
            instance::Launch::Unavailable(error) => {
                instance::unavailable(&error);
                std::process::exit(2);
            }
        }
    };
    let initial_window = appearance::defer_main(&mut context.config_mut().app.windows);
    tauri::Builder::default()
        .manage(appearance::Appearance::load(demo))
        .manage(options.clone())
        .manage(AppState { demo })
        .manage(tools::CoordinatorGrants::default())
        .invoke_handler({
            let commands: fn(tauri::ipc::Invoke<tauri::Wry>) -> bool = tauri::generate_handler![
                requests::native_request,
                backend::cached_snapshot,
                startup_mode,
                appearance::window_appearance,
                window_caption::window_caption,
                window_caption::window_caption_center,
                appearance::glass_available,
                appearance::system_glass_tint,
                glass_lab::glass_lab_apply,
                glass_lab::open_glass_lab,
                requests::presentation_request,
                mcp_clients::native_mcp_clients,
                claude_plugin::native_claude_plugin,
                launch_check::native_launch_check,
                deepseek_plugin::native_deepseek_plugin,
                picture::picture_payload,
                picture::picture_complete,
                picture::picture_resize,
                capture::native_capture_webview,
                system::native_system_status,
                system::native_gemini_accessibility,
                activity::window_activity,
                hud::hud_monitors,
                hud::hud_geometry,
                hud::hud_report_regions,
                hud::hud_set_depth,
                hud::hud_glass,
                hud::hud_drag_start,
                hud::hud_text_focus,
                hud_image::hud_read_image,
                inspect::inspect_request,
                held::held_request,
                auxiliary::hud_show_main,
                auxiliary::quit_app,
                auxiliary::open_statistics,
                auxiliary::take_statistics_target,
                auxiliary::take_settings_page,
                coordinator::hud_bot_directions,
                coordinator::hud_bot_looked,
                coordinator::hud_update_notice,
                coordinator::open_update,
                web_sign_in::web_sign_in,
            ];
            // Sign-in pages do not use desktop commands.
            move |invoke| {
                let label = invoke.message.webview_ref().label();
                if web_sign_in::foreign(label) {
                    invoke
                        .resolver
                        .reject("Agent HUD's commands are not open to this page");
                    return true;
                }
                commands(invoke)
            }
        })
        .setup(move |app| {
            // A product can register a scheme used by the first window.
            if let Some(product) = &extension {
                product.setup_native(app.handle())?;
            }
            appearance::open_initial(app.handle(), initial_window.as_ref())?;
            glass_lab::open_if_asked(app.handle());
            // Hear about the system's shutdown before any background reading
            // starts. Without it the app still runs; helpers just are not held
            // back while Windows ends the session.
            if let Err(error) = shell::prepare(app.handle()) {
                eprintln!("Agent HUD session-end monitor: {error}");
            }
            app.manage(system::System::new(app.config().identifier.clone()));
            app.manage(mcp_clients::Clients::default());
            app.manage(launch_check::LaunchCheck::default());
            app.manage(claude_plugin::ClaudePlugin::new(
                extension
                    .as_ref()
                    .and_then(|product| product.claude_plugin_paths()),
            )?);
            app.manage(deepseek_plugin::DeepSeekPlugin::new()?);
            claude_plugin::repair_on_launch(app.handle());
            deepseek_plugin::repair_on_launch(app.handle());
            app.manage(picture::Pictures::default());
            let directory = agent_hud_runtime::local_tools_directory()?;
            let demo_data = directory.join("demo-run");
            let legacy = if app.state::<AppState>().demo {
                None
            } else {
                agent_hud_runtime::legacy_preferences()
            };
            let presentation = presentation::Presentation::new(if app.state::<AppState>().demo {
                directory.join("demo")
            } else {
                directory
            })?;
            if let Some(value) = legacy.as_ref().and_then(|v| v.get("presentation")) {
                presentation.seed_if_absent(value)?;
            }
            app.manage(presentation);
            coordinator::prepare(app.handle());
            app.manage(activity::WindowActivity::default());
            activity::notify(app.handle(), "main");
            if app.state::<AppState>().demo {
                // The demo goes through the real Core, in a folder of its own.
                let runtime =
                    agent_hud_runtime::Runtime::demo(demo_data.clone(), demo_script.take())?;
                let service = Service::start(
                    app.handle().clone(),
                    runtime,
                    extension.clone(),
                    demo_data,
                    None,
                )?;
                demo::play(app.handle().clone(), &service);
                app.manage(service);
            } else {
                let mut runtime = Runtime::new_with_preferences(
                    None,
                    true,
                    legacy.as_ref().and_then(|v| v.get("settings")).cloned(),
                )?;
                usage::install(app.handle(), &runtime);
                runtime.install_standard_plugins();
                // Client hooks add to the app; it starts without them, and Settings says what is missing (Open #16).
                if let Some(path) = &options.canonical_executable {
                    if let Err(error) = runtime.delegate_hook_owner(path.clone()) {
                        eprintln!("Agent HUD client hooks: {error}");
                    }
                }
                // The PATH the person's shell has now, which an app started
                // from the Dock or at login lacks: read once, off the launch
                // path, for every later lookup of a client's command line.
                std::thread::spawn(agent_hud_runtime::refresh_installs);
                let launch_at_login = runtime.launch_at_login_enabled();
                let data = agent_hud_runtime::local_tools_directory()?;
                let service = Service::start(
                    app.handle().clone(),
                    runtime,
                    extension.clone(),
                    data.clone(),
                    Some(data.join("local-network")),
                )?;
                if launch_at_login {
                    app.state::<system::System>().register_if_never_registered();
                }
                app.manage(service);
            }
            // Once the hooks are in and the service answers: what is in each
            // agent, adding what is missing.
            launch_check::at_startup(app.handle());
            inspect::install(app.handle(), app.state::<AppState>().demo)?;
            app.manage(hud::HudWindows::default());
            app.manage(auxiliary::AuxiliaryWindows::default());
            app.manage(tray::TrayState::default());
            tray::install(app)?;
            screens::install(app)?;
            shell::install(app.handle());
            coordinator::start(app.handle())?;
            // Keep the claimed lock throughout setup, but accept handovers
            // only once Settings and every command owner can answer them.
            if let Some(lock) = instance {
                let handle = app.handle().clone();
                app.manage(lock.listen(Arc::new(move || auxiliary::show(&handle))));
            }
            Ok(())
        })
        .on_window_event(window_events::handle)
        .build(context)
        .expect("Agent HUD could not start")
        .run(|app, event| {
            // The app lives in the menu bar: closing its last window does not quit it.
            if let tauri::RunEvent::ExitRequested {
                code: None, api, ..
            } = &event
            {
                api.prevent_exit();
            }
            if matches!(event, tauri::RunEvent::Exit) {
                agent_hud_runtime::stop_codex_sharing();
                coordinator::stop(app);
                screens::shutdown(app);
                inspect::shutdown(app);
                if let Some(service) = app.try_state::<Service>() {
                    service.stop();
                }
                if let Some(windows) = app.try_state::<hud::HudWindows>() {
                    windows.stop();
                }
            }
            if shell::reopened(&event) {
                auxiliary::show(app);
            }
        });
}
