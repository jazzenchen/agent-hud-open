//! Per-user access control on Windows: the current user's SID, a protected
//! DACL for that user and SYSTEM, and the directories and files made with it.
use std::{
    ffi::{c_void, OsStr},
    io,
    path::Path,
};
use windows_sys::Win32::{
    Foundation::{
        CloseHandle, LocalFree, ERROR_ACCESS_DENIED, ERROR_ALREADY_EXISTS, GENERIC_READ,
        GENERIC_WRITE, HANDLE, INVALID_HANDLE_VALUE,
    },
    Security::{
        Authorization::{
            ConvertSidToStringSidW, ConvertStringSecurityDescriptorToSecurityDescriptorW,
            GetNamedSecurityInfoW, SE_FILE_OBJECT,
        },
        GetSidSubAuthority, GetSidSubAuthorityCount, GetTokenInformation, SetFileSecurityW,
        TokenIntegrityLevel, TokenOwner, TokenUser, DACL_SECURITY_INFORMATION,
        OWNER_SECURITY_INFORMATION, PROTECTED_DACL_SECURITY_INFORMATION, PSID, SECURITY_ATTRIBUTES,
        TOKEN_MANDATORY_LABEL, TOKEN_OWNER, TOKEN_QUERY, TOKEN_USER,
    },
    Storage::FileSystem::{
        CreateDirectoryW, CreateFileW, CREATE_NEW, FILE_ATTRIBUTE_REPARSE_POINT,
        FILE_FLAG_OPEN_REPARSE_POINT, FILE_SHARE_DELETE, FILE_SHARE_READ, FILE_SHARE_WRITE,
        OPEN_ALWAYS,
    },
    System::Threading::{GetCurrentProcess, OpenProcessToken},
};
pub(super) fn wide(value: &OsStr) -> Vec<u16> {
    use std::os::windows::ffi::OsStrExt;
    value.encode_wide().chain(Some(0)).collect()
}
pub(super) struct Local(pub(super) *mut c_void);
impl Drop for Local {
    fn drop(&mut self) {
        if !self.0.is_null() {
            unsafe { LocalFree(self.0) };
        }
    }
}
pub(super) fn sid() -> Result<String, String> {
    token_sid(TokenUser)
}
/// The owner Windows gives what this process creates: the user, or for an
/// elevated administrator the Administrators group.
fn default_owner() -> Option<&'static str> {
    static OWNER: std::sync::OnceLock<Option<String>> = std::sync::OnceLock::new();
    OWNER.get_or_init(|| token_sid(TokenOwner).ok()).as_deref()
}
/// One SID from this process's token (`TokenUser` or `TokenOwner`), as text.
fn token_sid(class: i32) -> Result<String, String> {
    unsafe {
        let mut token: HANDLE = std::ptr::null_mut();
        if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token) == 0 {
            return Err("Current-user token unavailable".into());
        }
        let mut bytes = 0;
        GetTokenInformation(token, class, std::ptr::null_mut(), 0, &mut bytes);
        let mut buffer = vec![0usize; (bytes as usize).div_ceil(size_of::<usize>())];
        let ok = GetTokenInformation(token, class, buffer.as_mut_ptr().cast(), bytes, &mut bytes);
        CloseHandle(token);
        if ok == 0 {
            return Err("Current-user identity unavailable".into());
        }
        let sid = if class == TokenUser {
            (*buffer.as_ptr().cast::<TOKEN_USER>()).User.Sid
        } else {
            (*buffer.as_ptr().cast::<TOKEN_OWNER>()).Owner
        };
        sid_text(sid).ok_or_else(|| "Current-user identity unavailable".into())
    }
}
/// Whether Windows runs this process below medium integrity. It does so for
/// a program started from a folder labelled Low, such as some sandboxed
/// agents' workspaces, and such a process may write nothing the user's
/// ordinary programs own: every write in `%LOCALAPPDATA%` is denied.
fn low_integrity() -> bool {
    /// SECURITY_MANDATORY_MEDIUM_RID.
    const MEDIUM: u32 = 0x2000;
    unsafe {
        let mut token: HANDLE = std::ptr::null_mut();
        if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token) == 0 {
            return false;
        }
        let mut bytes = 0;
        GetTokenInformation(
            token,
            TokenIntegrityLevel,
            std::ptr::null_mut(),
            0,
            &mut bytes,
        );
        let mut buffer = vec![0usize; (bytes as usize).div_ceil(size_of::<usize>())];
        let ok = GetTokenInformation(
            token,
            TokenIntegrityLevel,
            buffer.as_mut_ptr().cast(),
            bytes,
            &mut bytes,
        );
        CloseHandle(token);
        if ok == 0 {
            return false;
        }
        let sid = (*buffer.as_ptr().cast::<TOKEN_MANDATORY_LABEL>()).Label.Sid;
        let count = *GetSidSubAuthorityCount(sid);
        count > 0 && *GetSidSubAuthority(sid, u32::from(count) - 1) < MEDIUM
    }
}
/// A denied write in the app's own folders, with the reason and the way out
/// when this process runs at low integrity, where the bare "Access is denied"
/// says nothing about either.
fn denied(context: &str, error: io::Error) -> String {
    if error.raw_os_error() != Some(ERROR_ACCESS_DENIED as i32) || !low_integrity() {
        return format!("{context}: {error}");
    }
    let folder = std::env::current_exe()
        .ok()
        .and_then(|exe| exe.parent().map(Path::to_path_buf))
        .map(|folder| folder.display().to_string())
        .unwrap_or_else(|| "the folder it was started from".into());
    low_integrity_hint(context, &error, &folder)
}
fn low_integrity_hint(context: &str, error: &io::Error, folder: &str) -> String {
    format!(
        "{context}: {error}. Windows runs Agent HUD at low integrity, because it was started from a folder marked Low ({folder}), so it may not write its own data. Run the installer from another folder, such as Downloads, and start Agent HUD from the Start menu. To clear the mark, run in an administrator terminal: icacls \"{folder}\" /setintegritylevel Medium"
    )
}
/// A SID as text, such as `S-1-5-18`.
pub(super) fn sid_text(sid: PSID) -> Option<String> {
    let mut text = std::ptr::null_mut();
    if unsafe { ConvertSidToStringSidW(sid, &mut text) } == 0 {
        return None;
    }
    let text = Local(text.cast());
    let mut count = 0;
    unsafe {
        while *text.0.cast::<u16>().add(count) != 0 {
            count += 1;
        }
        Some(String::from_utf16_lossy(std::slice::from_raw_parts(
            text.0.cast::<u16>(),
            count,
        )))
    }
}
pub(super) fn security(inherit: bool) -> Result<Local, String> {
    let sid = sid()?;
    let flags = if inherit { "OICI" } else { "" };
    descriptor(&format!(
        "O:{sid}D:P(A;{flags};GA;;;{sid})(A;{flags};GA;;;SY)"
    ))
}
fn descriptor(sddl: &str) -> Result<Local, String> {
    let sddl = wide(OsStr::new(sddl));
    let mut descriptor = std::ptr::null_mut();
    if unsafe {
        ConvertStringSecurityDescriptorToSecurityDescriptorW(
            sddl.as_ptr(),
            1,
            &mut descriptor,
            std::ptr::null_mut(),
        )
    } == 0
    {
        return Err("Per-user IPC access control unavailable".into());
    }
    Ok(Local(descriptor))
}
pub(crate) fn owned_path(path: &Path) -> bool {
    path_owner(path).is_some_and(|owner| sid().is_ok_and(|sid| sid == owner))
}
/// Owned by this process's default owner. Only transcript reads accept this
/// (`files::user_transcript`); the app's own folders and inbox never do.
pub(crate) fn owned_by_default_owner(path: &Path) -> bool {
    path_owner(path).is_some_and(|owner| default_owner() == Some(owner.as_str()))
}
/// A file's owner SID, as text.
fn path_owner(path: &Path) -> Option<String> {
    let mut owner = std::ptr::null_mut();
    let mut descriptor = std::ptr::null_mut();
    let path = wide(path.as_os_str());
    let status = unsafe {
        GetNamedSecurityInfoW(
            path.as_ptr(),
            SE_FILE_OBJECT,
            OWNER_SECURITY_INFORMATION,
            &mut owner,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            &mut descriptor,
        )
    };
    let _descriptor = Local(descriptor);
    if status != 0 || owner.is_null() {
        return None;
    }
    sid_text(owner)
}
/// The directory that failed the owner check, and what to do about it, so a
/// failed start names the folder instead of only the rule.
fn ownership_hint(path: &Path) -> String {
    format!(
        "The IPC directory must belong to the current user: {}. Set the folder's owner to your Windows account in Properties > Security > Advanced, or remove the folder so Agent HUD creates it again.",
        path.display()
    )
}

pub(crate) fn private_directory(path: &Path) -> Result<(), String> {
    if let Some(parent) = path
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
    {
        // A later store may protect a missing ancestor too. Give every newly
        // created directory the user's ownership, leaving existing parents alone.
        if !parent
            .try_exists()
            .map_err(|_| "The private IPC directory is unavailable")?
        {
            private_directory(parent)?;
        }
    }
    let descriptor = security(true)?;
    let wide_path = wide(path.as_os_str());
    // The default owner of an elevated process may be Administrators. Set this
    // new leaf's owner explicitly at creation; never take ownership of an
    // existing directory, including one owned by another administrator.
    create_directory(&wide_path, &descriptor)?;
    let metadata = std::fs::symlink_metadata(path)
        .map_err(|error| format!("The private IPC directory is unavailable: {error}"))?;
    use std::os::windows::fs::MetadataExt;
    if !metadata.is_dir() || metadata.file_attributes() & 0x400 != 0 {
        return Err("The IPC directory cannot be a reparse point".into());
    }
    if !owned_path(path) {
        return Err(ownership_hint(path));
    }
    // A directory made just now, or by an earlier launch, already has this
    // DACL. Writing it again changes nothing, and some security software
    // refuses that write to an unsigned app, which then could not start.
    if super::dacl::private(path, &sid()?) {
        return Ok(());
    }
    if unsafe {
        SetFileSecurityW(
            wide_path.as_ptr(),
            DACL_SECURITY_INFORMATION | PROTECTED_DACL_SECURITY_INFORMATION,
            descriptor.0,
        )
    } == 0
    {
        return Err(denied(
            "The private IPC directory ACL could not be set",
            io::Error::last_os_error(),
        ));
    }
    Ok(())
}

/// Creates the directory with `descriptor`'s owner and DACL; one already
/// there is left as it is.
fn create_directory(path: &[u16], descriptor: &Local) -> Result<(), String> {
    let attributes = SECURITY_ATTRIBUTES {
        nLength: size_of::<SECURITY_ATTRIBUTES>() as u32,
        lpSecurityDescriptor: descriptor.0,
        bInheritHandle: 0,
    };
    if unsafe { CreateDirectoryW(path.as_ptr(), &attributes) } == 0 {
        let error = io::Error::last_os_error();
        if error.raw_os_error() != Some(ERROR_ALREADY_EXISTS as i32) {
            return Err(denied("The private IPC directory is unavailable", error));
        }
    }
    Ok(())
}

/// A protected file's DACL is inherited, but its owner is not: an elevated
/// process otherwise creates Administrators-owned files that our reader must
/// reject. Supply both at creation without taking ownership of existing files.
pub(crate) fn private_file(path: &Path, create_new: bool) -> io::Result<std::fs::File> {
    open_private(path, create_new, GENERIC_READ | GENERIC_WRITE)
}

/// Append at write time even if another Cursor conversation finishes first.
pub(super) fn append_file(path: &Path) -> io::Result<std::fs::File> {
    use windows_sys::Win32::Storage::FileSystem::FILE_APPEND_DATA;
    open_private(path, false, GENERIC_READ | FILE_APPEND_DATA)
}

fn open_private(path: &Path, create_new: bool, access: u32) -> io::Result<std::fs::File> {
    use std::os::windows::{fs::MetadataExt, io::FromRawHandle};
    let descriptor = security(false).map_err(io::Error::other)?;
    let attributes = SECURITY_ATTRIBUTES {
        nLength: size_of::<SECURITY_ATTRIBUTES>() as u32,
        lpSecurityDescriptor: descriptor.0,
        bInheritHandle: 0,
    };
    let handle = unsafe {
        CreateFileW(
            wide(path.as_os_str()).as_ptr(),
            access,
            FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE,
            &attributes,
            if create_new { CREATE_NEW } else { OPEN_ALWAYS },
            FILE_FLAG_OPEN_REPARSE_POINT,
            std::ptr::null_mut(),
        )
    };
    if handle == INVALID_HANDLE_VALUE {
        return Err(io::Error::last_os_error());
    }
    let file = unsafe { std::fs::File::from_raw_handle(handle) };
    let metadata = file.metadata()?;
    if !metadata.is_file()
        || metadata.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0
        || !owned_path(path)
    {
        return Err(io::Error::new(
            io::ErrorKind::PermissionDenied,
            "The private file must be a regular file of the current user",
        ));
    }
    Ok(file)
}

#[cfg(test)]
mod tests {
    use super::super::dacl;
    use super::{
        create_directory, denied, descriptor, low_integrity, low_integrity_hint, ownership_hint,
        private_directory, security, sid, wide,
    };
    use std::{io, path::Path};

    #[test]
    fn a_new_directory_is_private_from_its_creation() {
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("new");
        create_directory(&wide(path.as_os_str()), &security(true).unwrap()).unwrap();
        assert!(dacl::private(&path, &sid().unwrap()));
    }

    #[test]
    fn an_inherited_directory_is_made_private() {
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("inherited");
        // The user's own, as private_directory asks, with the DACL the
        // temporary folder passes on.
        let owner = descriptor(&format!("O:{}", sid().unwrap())).unwrap();
        create_directory(&wide(path.as_os_str()), &owner).unwrap();
        assert!(!dacl::private(&path, &sid().unwrap()));
        private_directory(&path).unwrap();
        assert!(dacl::private(&path, &sid().unwrap()));
    }

    #[test]
    fn ownership_hint_names_the_directory_and_the_remedy() {
        let message = ownership_hint(Path::new(r"C:\Users\me\AppData\Local\AgentHUD\ipc"));
        assert!(message.contains(r"C:\Users\me\AppData\Local\AgentHUD\ipc"));
        assert!(message.contains("Set the folder's owner"));
    }

    #[test]
    fn a_low_integrity_denial_names_the_folder_and_the_way_out() {
        let error = io::Error::from_raw_os_error(5);
        let message = low_integrity_hint(
            "The private IPC directory is unavailable",
            &error,
            r"D:\Codex\project013",
        );
        assert!(message.starts_with("The private IPC directory is unavailable: "));
        assert!(message.contains(r"(D:\Codex\project013)"));
        assert!(message.contains(r#"icacls "D:\Codex\project013" /setintegritylevel Medium"#));
    }

    #[test]
    fn other_failures_read_as_before() {
        // Tests run at medium integrity or above, so even a denial reads plainly.
        assert!(!low_integrity());
        let message = denied(
            "The private IPC directory is unavailable",
            io::Error::from_raw_os_error(5),
        );
        assert!(!message.contains("low integrity"));
        let message = denied(
            "The private IPC directory is unavailable",
            io::Error::from_raw_os_error(3),
        );
        assert!(!message.contains("low integrity"));
    }

    /// Run by hand from a folder labelled Low (`icacls <dir> /setintegritylevel Low`,
    /// then this test binary copied there and started with `--ignored`): a
    /// directory in `%LOCALAPPDATA%` is refused with the explanation.
    #[test]
    #[ignore]
    fn started_from_a_low_folder_the_denial_explains_itself() {
        assert!(low_integrity(), "not running at low integrity");
        let path = Path::new(&std::env::var("LOCALAPPDATA").unwrap())
            .join("agent-hud-low-integrity-probe")
            .join("ipc");
        let message = private_directory(&path).unwrap_err();
        println!("{message}");
        assert!(message.contains("low integrity"));
        assert!(message.contains("/setintegritylevel Medium"));
    }
}
