//! A Store app must start through its package. Explorer's AppsFolder
//! activation cannot pass a private environment, but an app execution alias
//! can. Always use the alias in the registered package's own directory.
use super::super as windows;
use agent_hud_core::l10n::tr;
use std::{
    fs,
    os::windows::{fs::OpenOptionsExt, io::AsRawHandle},
    path::{Path, PathBuf},
    process::{Command, Stdio},
};
use windows::apps;
use windows_sys::Win32::Storage::FileSystem::{
    FileAttributeTagInfo, GetFileInformationByHandleEx, FILE_ATTRIBUTE_TAG_INFO,
    FILE_FLAG_OPEN_REPARSE_POINT, FILE_READ_ATTRIBUTES,
};

const FAMILY: &str = "OpenAI.Codex_2p2nqsd0c76g0";

pub(crate) fn launch_shared_codex_desktop(data: &Path, url: &str) -> Result<(), String> {
    let mut command = desktop_command(data, url, find_program, || {
        windows::app_running(apps::CODEX)
    })?;
    apps::allow_foreground();
    windows::spawn(&mut command)
        .map(|_| ())
        .map_err(|_| tr!("Could not start Codex Desktop."))
}

fn desktop_command(
    data: &Path,
    url: &str,
    find: impl FnOnce() -> Result<PathBuf, String>,
    running: impl Fn() -> bool,
) -> Result<Command, String> {
    // Even a tray-only instance will handle a second launch itself, without
    // inheriting its environment. Check again after package discovery.
    let quit = || tr!("Quit Codex Desktop from the system tray, then try again.");
    if running() {
        return Err(quit());
    }
    let program = find()?;
    if running() {
        return Err(quit());
    }
    let mut command = Command::new(&program);
    command
        .env("CODEX_HOME", data)
        .env("CODEX_APP_SERVER_WS_URL", url)
        .env_remove("CODEX_APP_SERVER_FORCE_CLI")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    Ok(command)
}

fn find_program() -> Result<PathBuf, String> {
    let home = windows::home_dir().map_err(|_| tr!("Could not find Codex Desktop."))?;
    let local = windows::local_app_data(&home);
    let registered = super::registered_applications();
    select_program(
        &local,
        &registered,
        is_execution_alias,
        windows::codex_applications,
    )
}

fn select_program(
    local: &Path,
    registered: &[PathBuf],
    alias_exists: impl Fn(&Path) -> bool,
    ordinary: impl FnOnce() -> Vec<PathBuf>,
) -> Result<PathBuf, String> {
    let directory = local.join("Microsoft/WindowsApps").join(FAMILY);
    let mut store = false;
    for app in registered {
        if !apps::desktop_program(apps::CODEX, app) {
            continue;
        }
        let Some((family, aliases)) = apps::execution_aliases(app) else {
            continue;
        };
        if !family.eq_ignore_ascii_case(FAMILY) {
            continue;
        }
        store = true;
        // Only accept names that the desktop application itself registered.
        // Do not resolve an unqualified alias through PATH or allow a manifest
        // string to redirect the launch outside the package family.
        for name in [
            "chatgpt-desktop.exe",
            "codex-desktop.exe",
            "codex.exe",
            "chatgpt.exe",
        ] {
            if aliases.iter().any(|alias| alias.eq_ignore_ascii_case(name)) {
                let path = directory.join(name);
                if path.is_absolute() && alias_exists(&path) {
                    return Ok(path);
                }
            }
        }
    }
    if store {
        return Err(tr!(
            "Enable the Codex Desktop app execution alias in Windows Settings, then try again."
        ));
    }

    // Never start a Store executable directly, even if a shortcut points to
    // it. The CLI has the same name as older desktop builds.
    ordinary()
        .into_iter()
        .find(|app| {
            app.is_absolute()
                && !app.ancestors().any(|part| {
                    part.file_name()
                        .is_some_and(|name| name.eq_ignore_ascii_case("WindowsApps"))
                })
                && !registered.contains(app)
                && apps::desktop_program(apps::CODEX, app)
                && app.with_file_name("resources/app.asar").is_file()
                && app.with_file_name("resources/codex.exe").is_file()
        })
        .ok_or_else(|| tr!("Could not find Codex Desktop."))
}

/// An ordinary file, symlink or junction placed in the user's WindowsApps
/// directory is not a Windows app execution alias.
fn is_execution_alias(path: &Path) -> bool {
    const IO_REPARSE_TAG_APPEXECLINK: u32 = 0x8000_001B;
    let Ok(file) = fs::OpenOptions::new()
        .access_mode(FILE_READ_ATTRIBUTES)
        .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT)
        .open(path)
    else {
        return false;
    };
    let mut info = FILE_ATTRIBUTE_TAG_INFO::default();
    // SAFETY: file stays open and the writable buffer matches the requested
    // FileAttributeTagInfo structure and size.
    let read = unsafe {
        GetFileInformationByHandleEx(
            file.as_raw_handle(),
            FileAttributeTagInfo,
            std::ptr::from_mut(&mut info).cast(),
            size_of::<FILE_ATTRIBUTE_TAG_INFO>() as u32,
        )
    };
    read != 0 && info.ReparseTag == IO_REPARSE_TAG_APPEXECLINK
}

#[cfg(test)]
mod tests {
    use super::*;

    fn program(path: &Path, subsystem: u16) {
        let mut bytes = [0_u8; 512];
        bytes[..2].copy_from_slice(b"MZ");
        bytes[60..64].copy_from_slice(&128_u32.to_le_bytes());
        bytes[128..132].copy_from_slice(b"PE\0\0");
        bytes[220..222].copy_from_slice(&subsystem.to_le_bytes());
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, bytes).unwrap();
    }

    #[test]
    fn only_the_desktop_alias_of_this_package_can_launch_the_store_app() {
        let temp = tempfile::tempdir().unwrap();
        let local = temp.path();
        let package = local.join("WindowsApps/OpenAI.Codex_26.1106.6628.0_x64__2p2nqsd0c76g0");
        let desktop = package.join("app/ChatGPT.exe");
        let cli = package.join("app/resources/codex.exe");
        program(&desktop, 2);
        program(&cli, 3);
        fs::write(
            package.join("AppxManifest.xml"),
            r#"<Package><Applications>
          <Application Id="Cli" Executable="app/resources/codex.exe">
            <Extensions><Extension Category="windows.appExecutionAlias">
              <AppExecutionAlias><ExecutionAlias Alias="codex.exe"/></AppExecutionAlias>
            </Extension></Extensions>
          </Application>
          <Application Id="Desktop" Executable="app/ChatGPT.exe">
            <Extensions><Extension Category="windows.appExecutionAlias">
              <AppExecutionAlias><ExecutionAlias Alias="chatgpt-desktop.exe"/></AppExecutionAlias>
            </Extension></Extensions>
          </Application>
        </Applications></Package>"#,
        )
        .unwrap();
        let entries = [cli, desktop];
        let expected = local
            .join("Microsoft/WindowsApps")
            .join(FAMILY)
            .join("chatgpt-desktop.exe");
        let lookup = |available| {
            select_program(
                local,
                &entries,
                |path| {
                    assert_eq!(path, expected);
                    available
                },
                || panic!("must not launch a Store executable directly"),
            )
        };
        assert_eq!(lookup(true).unwrap(), expected);
        assert!(lookup(false).is_err());
        fs::create_dir_all(expected.parent().unwrap()).unwrap();
        fs::write(&expected, b"ordinary file").unwrap();
        assert!(!is_execution_alias(&expected));
    }

    #[test]
    fn ordinary_installs_need_a_desktop_binary_and_its_resources() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path();
        let desktop = root.join("Programs/Codex/Codex.exe");
        let cli = desktop.with_file_name("resources/codex.exe");
        program(&desktop, 2);
        program(&cli, 3);
        let find = || select_program(root, &[], |_| false, || vec![cli.clone(), desktop.clone()]);
        assert!(find().is_err());
        fs::write(desktop.with_file_name("resources/app.asar"), b"app").unwrap();
        assert_eq!(find().unwrap(), desktop);
    }

    #[test]
    fn the_override_is_local_to_a_fresh_desktop_process() {
        use std::cell::Cell;
        use std::ffi::OsStr;
        let root = Path::new(r"C:\用户\My Codex");
        let exe = root.join("Codex.exe");
        let url = r"ws+unix:\\.\pipe\agenthud-codex-test:/rpc";
        let before = std::env::var_os("CODEX_APP_SERVER_WS_URL");
        let find = || Ok(exe.clone());
        assert!(desktop_command(root, url, || panic!("already running"), || true).is_err());
        let started = Cell::new(false);
        assert!(desktop_command(root, url, find, || started.replace(true)).is_err());
        let command = desktop_command(root, url, find, || false).unwrap();
        assert_eq!(command.get_program(), exe);
        assert_eq!(command.get_args().count(), 0);
        let env: std::collections::BTreeMap<_, _> = command.get_envs().collect();
        assert_eq!(env[OsStr::new("CODEX_HOME")], Some(root.as_os_str()));
        assert_eq!(
            env[OsStr::new("CODEX_APP_SERVER_WS_URL")],
            Some(OsStr::new(url))
        );
        assert_eq!(env[OsStr::new("CODEX_APP_SERVER_FORCE_CLI")], None);
        assert_eq!(std::env::var_os("CODEX_APP_SERVER_WS_URL"), before);
    }
}
