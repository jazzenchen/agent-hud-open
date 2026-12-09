//! Which program has a file open, by name: asked of the Restart Manager,
//! which lists the processes using a file, and named through a snapshot of
//! the processes and their parents.
use std::{collections::HashMap, os::windows::ffi::OsStrExt, path::Path};
use windows_sys::Win32::{
    Foundation::{CloseHandle, ERROR_MORE_DATA, INVALID_HANDLE_VALUE},
    System::{
        Diagnostics::ToolHelp::{
            CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W,
            TH32CS_SNAPPROCESS,
        },
        RestartManager::{
            RmEndSession, RmGetList, RmRegisterResources, RmStartSession, CCH_RM_SESSION_KEY,
            RM_PROCESS_INFO,
        },
    },
};

/// The program that has `path` open, other than this one, by
/// `holder_name` (the terminal for a Codex started in one). None where none
/// has it open.
pub(crate) fn file_holder(path: &Path) -> Option<String> {
    let holder = holding(path)?;
    let processes = processes();
    super::super::holder_name(holder, false, |pid| {
        processes
            .get(&pid)
            .map(|(parent, name)| (*parent, std::path::PathBuf::from(name)))
    })
}

/// The process, other than this one, that the Restart Manager finds using
/// `path`.
fn holding(path: &Path) -> Option<u32> {
    let mut session = 0u32;
    let mut key = [0u16; CCH_RM_SESSION_KEY as usize + 1];
    if unsafe { RmStartSession(&mut session, 0, key.as_mut_ptr()) } != 0 {
        return None;
    }
    let wide: Vec<u16> = path
        .as_os_str()
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();
    let files = [wide.as_ptr()];
    let own = std::process::id();
    let found = (|| {
        let registered = unsafe {
            RmRegisterResources(
                session,
                1,
                files.as_ptr(),
                0,
                std::ptr::null(),
                0,
                std::ptr::null(),
            )
        };
        if registered != 0 {
            return None;
        }
        let mut infos: Vec<RM_PROCESS_INFO> = vec![unsafe { std::mem::zeroed() }; 8];
        let (mut needed, mut count, mut reasons) = (0u32, infos.len() as u32, 0u32);
        let status = unsafe {
            RmGetList(
                session,
                &mut needed,
                &mut count,
                infos.as_mut_ptr(),
                &mut reasons,
            )
        };
        if status != 0 && status != ERROR_MORE_DATA {
            return None;
        }
        infos[..(count as usize).min(infos.len())]
            .iter()
            .map(|info| info.Process.dwProcessId)
            .find(|pid| *pid != own)
    })();
    unsafe { RmEndSession(session) };
    found
}

/// Every process's parent and program file name, by process id.
fn processes() -> HashMap<u32, (u32, String)> {
    let mut found = HashMap::new();
    let snapshot = unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) };
    if snapshot == INVALID_HANDLE_VALUE {
        return found;
    }
    let mut entry: PROCESSENTRY32W = unsafe { std::mem::zeroed() };
    entry.dwSize = std::mem::size_of::<PROCESSENTRY32W>() as u32;
    let mut more = unsafe { Process32FirstW(snapshot, &mut entry) } != 0;
    while more {
        let end = entry
            .szExeFile
            .iter()
            .position(|unit| *unit == 0)
            .unwrap_or(entry.szExeFile.len());
        found.insert(
            entry.th32ProcessID,
            (
                entry.th32ParentProcessID,
                String::from_utf16_lossy(&entry.szExeFile[..end]),
            ),
        );
        more = unsafe { Process32NextW(snapshot, &mut entry) } != 0;
    }
    unsafe { CloseHandle(snapshot) };
    found
}
