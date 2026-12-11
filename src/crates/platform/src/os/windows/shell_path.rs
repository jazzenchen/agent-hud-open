//! The `PATH` the registry has now, which this app's own may be behind.
use super::{engines::dedup_paths, Environment};
use std::path::PathBuf;

/// What a program started now would get: the registry's `PATH`. Its other
/// variables are this app's already, from the same registry.
pub(crate) fn shell_reading() -> super::super::ShellReading {
    super::super::ShellReading {
        path: shell_path(),
        variables: Default::default(),
    }
}

/// The `PATH` a program started now would get: the machine's, then the
/// user's, as the registry has them. This app keeps the one it was started
/// with, so a folder an installer added since is only here.
pub(crate) fn shell_path() -> Vec<PathBuf> {
    use windows_sys::Win32::System::Registry::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE};
    let env: Environment = std::env::vars().collect();
    let mut folders = Vec::new();
    for (root, key) in [
        (
            HKEY_LOCAL_MACHINE,
            r"SYSTEM\CurrentControlSet\Control\Session Manager\Environment",
        ),
        (HKEY_CURRENT_USER, "Environment"),
    ] {
        if let Some(path) = registry_text(root, key, "Path") {
            folders.extend(
                std::env::split_paths(&expanded(&path, &env)).filter(|folder| folder.is_absolute()),
            );
        }
    }
    dedup_paths(&mut folders);
    folders
}

/// A registry string as it is stored, its `%NAME%` parts left in.
fn registry_text(
    root: windows_sys::Win32::System::Registry::HKEY,
    key: &str,
    value: &str,
) -> Option<String> {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::System::Registry::{
        RegGetValueW, RRF_NOEXPAND, RRF_RT_REG_EXPAND_SZ, RRF_RT_REG_SZ,
    };
    let wide = |text: &str| {
        std::ffi::OsStr::new(text)
            .encode_wide()
            .chain(Some(0))
            .collect::<Vec<u16>>()
    };
    let (key, value) = (wide(key), wide(value));
    // PATH is at most 32767 characters.
    let mut buffer = vec![0u16; 32768];
    let mut size = (buffer.len() * 2) as u32;
    // SAFETY: `key` and `value` are NUL-terminated and the buffer holds
    // `size` bytes.
    let read = unsafe {
        RegGetValueW(
            root,
            key.as_ptr(),
            value.as_ptr(),
            RRF_RT_REG_SZ | RRF_RT_REG_EXPAND_SZ | RRF_NOEXPAND,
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
    Some(String::from_utf16_lossy(&buffer[..length]))
}

/// `text` with each `%NAME%` replaced by that variable's value; one that is
/// not set stays as written.
pub(super) fn expanded(text: &str, env: &Environment) -> String {
    let mut out = String::new();
    let mut rest = text;
    while let Some(start) = rest.find('%') {
        out.push_str(&rest[..start]);
        let after = &rest[start + 1..];
        match after.find('%') {
            Some(end) if end > 0 && !after[..end].contains(';') => {
                match super::environment_value(env, &after[..end]) {
                    Some(value) => out.push_str(value),
                    None => out.push_str(&rest[start..start + end + 2]),
                }
                rest = &after[end + 1..];
            }
            _ => {
                out.push('%');
                rest = after;
            }
        }
    }
    out.push_str(rest);
    out
}

/// Whether two paths name the same place, as this host reads names: either
/// slash, in any case.
pub(crate) fn same_path(a: &std::path::Path, b: &std::path::Path) -> bool {
    let text = |path: &std::path::Path| path.to_string_lossy().replace('/', "\\").to_lowercase();
    text(a) == text(b)
}
