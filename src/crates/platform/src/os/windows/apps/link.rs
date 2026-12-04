//! A session link whose scheme no program has registered, as when a Codex
//! copy was unpacked instead of installed (VirPoe, agent-hud-open#34).
use std::{
    ffi::{OsStr, OsString},
    os::windows::ffi::{OsStrExt, OsStringExt},
    path::PathBuf,
};
use windows_sys::Win32::System::Registry::{
    RegCloseKey, RegGetValueW, RegOpenKeyExW, HKEY_CLASSES_ROOT, KEY_READ, RRF_RT_REG_SZ,
};

/// The app that owns a session link's scheme.
fn owner(scheme: &str) -> Option<&'static str> {
    match scheme {
        "codex" => Some(super::CODEX),
        "claude" => Some("com.anthropic.claudefordesktop"),
        "antigravity" => Some("com.google.antigravity"),
        _ => None,
    }
}

/// Whether an installer registered a command for the scheme.
pub(crate) fn scheme_registered(scheme: &str) -> bool {
    let path = OsStr::new(&format!("{scheme}\\shell\\open\\command"))
        .encode_wide()
        .chain(Some(0))
        .collect::<Vec<_>>();
    let mut key = std::ptr::null_mut();
    // SAFETY: `path` is NUL-terminated and `key` a valid out pointer; an
    // opened key is closed right away.
    let opened =
        unsafe { RegOpenKeyExW(HKEY_CLASSES_ROOT, path.as_ptr(), 0, KEY_READ, &mut key) } == 0;
    if opened {
        unsafe { RegCloseKey(key) };
    }
    opened
}

/// The program an installer registered for the scheme: the first word of
/// its open command.
pub(crate) fn scheme_program(scheme: &str) -> Option<PathBuf> {
    let key = OsStr::new(&format!("{scheme}\\shell\\open\\command"))
        .encode_wide()
        .chain(Some(0))
        .collect::<Vec<_>>();
    let mut buffer = vec![0u16; 4096];
    let mut size = (buffer.len() * 2) as u32;
    // SAFETY: `key` is NUL-terminated; the buffer holds `size` bytes, and
    // RRF_RT_REG_SZ expands an expandable string into it.
    let read = unsafe {
        RegGetValueW(
            HKEY_CLASSES_ROOT,
            key.as_ptr(),
            std::ptr::null(),
            RRF_RT_REG_SZ,
            std::ptr::null_mut(),
            buffer.as_mut_ptr().cast(),
            &mut size,
        )
    } == 0;
    if !read {
        return None;
    }
    let units = (size as usize / 2).min(buffer.len());
    let length = buffer[..units]
        .iter()
        .position(|unit| *unit == 0)
        .unwrap_or(units);
    command_program(&OsString::from_wide(&buffer[..length]).to_string_lossy())
}

/// A command line's program: quoted, or up to `.exe`, or up to the first space.
fn command_program(command: &str) -> Option<PathBuf> {
    let command = command.trim();
    let program = if let Some(rest) = command.strip_prefix('"') {
        &rest[..rest.find('"')?]
    } else if let Some(end) = command.to_ascii_lowercase().find(".exe") {
        &command[..end + 4]
    } else {
        command.split(' ').next()?
    };
    (!program.is_empty()).then(|| PathBuf::from(program))
}

/// Opens a link nothing has registered by starting its app with the link: an
/// Electron app hands its command line to the copy already running. None
/// when the scheme is registered, no known app owns it or the app is a Store
/// one (whose package declares its links), so the link opens as any other.
pub(crate) fn open_unregistered(url: &str) -> Option<Result<(), String>> {
    let (scheme, _) = url.split_once(':')?;
    let app = owner(scheme)?;
    if scheme_registered(scheme) {
        return None;
    }
    let program = super::installed_executable(app)?;
    if super::package::app_user_model_id(&program).is_some() {
        return None;
    }
    Some(if super::start(&program, Some(url)) {
        Ok(())
    } else {
        Err("The native client could not open this session".into())
    })
}

#[cfg(test)]
mod tests {
    use super::command_program;
    use std::path::PathBuf;

    #[test]
    fn a_command_names_its_program_quoted_or_not() {
        let harness = r"C:\Users\me\AppData\Local\Programs\DeepSeek Harness\DeepSeek Harness.exe";
        assert_eq!(
            command_program(&format!("\"{harness}\" \"%1\"")),
            Some(PathBuf::from(harness))
        );
        assert_eq!(
            command_program(&format!("{harness} %1")),
            Some(PathBuf::from(harness))
        );
        assert_eq!(
            command_program(r"C:\Tools\app.EXE --open %1"),
            Some(PathBuf::from(r"C:\Tools\app.EXE"))
        );
        assert_eq!(command_program("opener %1"), Some(PathBuf::from("opener")));
        assert_eq!(command_program("\"unclosed"), None);
        assert_eq!(command_program("  "), None);
    }
}
