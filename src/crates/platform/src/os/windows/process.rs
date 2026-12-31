//! Windows process ancestry through the tool-help snapshot and the limited
//! information a process handle gives, as Antigravity's discovery reads it
//! (`antigravity.rs`): a PowerShell/CIM probe took seconds on some machines,
//! longer than a client's hook may wait. Read only this user's parents, stop at
//! a reused PID, and never read process environments.
use super::super::ProcessAncestor;
use super::antigravity::{command_line, image_path, sid, token_user};
use std::{
    collections::{HashMap, HashSet},
    path::PathBuf,
};
use windows_sys::Win32::{
    Foundation::{CloseHandle, INVALID_HANDLE_VALUE},
    Security::EqualSid,
    System::{
        Diagnostics::ToolHelp::{
            CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W,
            TH32CS_SNAPPROCESS,
        },
        Threading::{GetCurrentProcess, OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION},
    },
};

/// Process IDs and their parents from one snapshot of this machine.
fn parent_ids() -> Option<HashMap<u32, u32>> {
    let mut parents = HashMap::new();
    // SAFETY: a process snapshot takes no pointers; the handle is closed below.
    let snapshot = unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) };
    if snapshot == INVALID_HANDLE_VALUE || snapshot.is_null() {
        return None;
    }
    // SAFETY: PROCESSENTRY32W is plain data; dwSize is set before first use.
    let mut entry: PROCESSENTRY32W = unsafe { std::mem::zeroed() };
    entry.dwSize = std::mem::size_of::<PROCESSENTRY32W>() as u32;
    // SAFETY: `entry` is a valid, sized PROCESSENTRY32W for the snapshot.
    let mut more = unsafe { Process32FirstW(snapshot, &mut entry) } != 0;
    while more {
        parents.insert(entry.th32ProcessID, entry.th32ParentProcessID);
        // SAFETY: as above.
        more = unsafe { Process32NextW(snapshot, &mut entry) } != 0;
    }
    // SAFETY: the snapshot handle is owned here and closed once.
    unsafe { CloseHandle(snapshot) };
    Some(parents)
}

/// The hook's parent processes, nearest first, up to 16 or the first one that
/// is not this user's, cannot be opened, started after its child (a reused
/// PID) or whose image path or command line cannot be read.
pub(crate) fn parent_processes() -> Vec<ProcessAncestor> {
    let Some(me) = token_user(unsafe { GetCurrentProcess() }) else {
        return Vec::new();
    };
    let Some(mut child_started) = creation_ticks(unsafe { GetCurrentProcess() }) else {
        return Vec::new();
    };
    let Some(parents) = parent_ids() else {
        return Vec::new();
    };
    let mut child = std::process::id();
    let mut seen = HashSet::new();
    let mut result = Vec::new();
    while result.len() < 16 {
        let Some(&parent) = parents.get(&child) else {
            break;
        };
        if parent == 0 || !seen.insert(parent) {
            break;
        }
        // SAFETY: OpenProcess only requests limited query access to `parent`.
        let handle = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, parent) };
        if handle.is_null() {
            break;
        }
        let handle = ProcessHandle(handle);
        let Some(started) = creation_ticks(handle.0) else {
            break;
        };
        // A parent that started after its child is a reused PID, not its parent.
        if started > child_started {
            break;
        }
        let Some(owner) = token_user(handle.0) else {
            break;
        };
        // SAFETY: each call points at a SID inside a TOKEN_USER buffer it owns.
        if unsafe { EqualSid(sid(&owner), sid(&me)) } == 0 {
            break;
        }
        let Some(executable) = image_path(handle.0).filter(|path| !path.is_empty()) else {
            break;
        };
        let Some(command) = command_line(handle.0).filter(|line| !line.is_empty()) else {
            break;
        };
        let Some(arguments) = arguments(&command) else {
            break;
        };
        result.push(ProcessAncestor {
            pid: Some(parent),
            executable: PathBuf::from(executable),
            arguments,
            bundle: None,
        });
        child = parent;
        child_started = started;
    }
    result
}

/// A running process of this user: its executable path and raw FILETIME
/// creation ticks.
fn same_user_program(pid: u32, me: &[u64]) -> Option<(PathBuf, u64)> {
    use windows_sys::Win32::System::Threading::PROCESS_SYNCHRONIZE;

    if pid <= 1 {
        return None;
    }
    // SAFETY: Only query and check the wait state of this process.
    let handle = unsafe {
        OpenProcess(
            PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_SYNCHRONIZE,
            0,
            pid,
        )
    };
    if handle.is_null() {
        return None;
    }
    let handle = ProcessHandle(handle);
    let started = creation_ticks(handle.0)?;
    let owner = token_user(handle.0)?;
    // SAFETY: each call points at a SID inside a TOKEN_USER buffer it owns.
    if unsafe { EqualSid(sid(&owner), sid(me)) } == 0 {
        return None;
    }
    let executable = image_path(handle.0).filter(|path| !path.is_empty())?;
    handle_runs(handle.0).then(|| (PathBuf::from(executable), started))
}

/// Walk parents while they run the same executable path as `start`, of which
/// `process` gives the parent, path and raw FILETIME creation ticks. Stop at
/// a different program, a later-started parent (a reused PID, even within one
/// clock second), a cycle, a missing process or 16 ancestors.
fn ancestors_of_same_program(
    start: u32,
    mut process: impl FnMut(u32) -> Option<(u32, PathBuf, u64)>,
) -> Vec<u32> {
    let Some((mut parent, start_path, mut child_started)) = process(start) else {
        return Vec::new();
    };
    let program = super::path_key(&start_path).into_owned();
    let mut seen = HashSet::new();
    seen.insert(start);
    let mut result = Vec::new();
    while result.len() < 16 {
        if parent <= 1 || seen.contains(&parent) {
            break;
        }
        let Some((above, path, started)) = process(parent) else {
            break;
        };
        if started > child_started || super::path_key(&path).as_ref() != program.as_str() {
            break;
        }
        seen.insert(parent);
        result.push(parent);
        parent = above;
        child_started = started;
    }
    result
}

/// The parents of `pid` that run the same executable of this user, nearest
/// first. Only a windowed desktop program named by TRAE's or TRAE CN's
/// discovery metadata is treated as an application: its window, helpers and
/// MCP servers are separate processes of one executable, so a relay's parent
/// can meet its session's hooks at the app process above both. Console hosts,
/// interpreters and other applications never qualify. A different path, user
/// or process start order ends the walk; nothing here identifies a session by
/// itself.
pub(crate) fn app_ancestors(pid: u32) -> Vec<u32> {
    if pid <= 1 {
        return Vec::new();
    }
    let Some(me) = token_user(unsafe { GetCurrentProcess() }) else {
        return Vec::new();
    };
    let Some((start_path, start_ticks)) = same_user_program(pid, &me) else {
        return Vec::new();
    };
    if !agent_hud_agents::trae::process::windows_desktop_application(&start_path)
        || !super::apps::windowed(&start_path)
    {
        return Vec::new();
    }
    let Some(parents) = parent_ids() else {
        return Vec::new();
    };
    ancestors_of_same_program(pid, |process| {
        let parent = *parents.get(&process)?;
        let (path, started) = same_user_program(process, &me)?;
        // The relay's parent may have exited while its image was being checked.
        if process == pid && (path != start_path || started != start_ticks) {
            return None;
        }
        Some((parent, path, started))
    })
}

/// Decode the command line using Windows' native quoting rules.
fn arguments(command: &str) -> Option<Vec<String>> {
    use windows_sys::Win32::Foundation::LocalFree;
    #[link(name = "shell32")]
    unsafe extern "system" {
        fn CommandLineToArgvW(command: *const u16, count: *mut i32) -> *mut *mut u16;
    }
    if command.is_empty() || command.contains('\0') {
        return None;
    }
    let command = command.encode_utf16().chain(Some(0)).collect::<Vec<_>>();
    let mut count = 0;
    let values = unsafe { CommandLineToArgvW(command.as_ptr(), &mut count) };
    if values.is_null() {
        return None;
    }
    let mut result = Vec::new();
    for index in 0..count {
        let value = unsafe { *values.add(index as usize) };
        let mut length = 0;
        unsafe {
            while *value.add(length) != 0 {
                length += 1;
            }
            result.push(String::from_utf16_lossy(std::slice::from_raw_parts(
                value, length,
            )));
        }
    }
    unsafe { LocalFree(values.cast()) };
    Some(result)
}

/// Another process's environment is not read on Windows. A daemon-served Codex
/// TUI therefore has no terminal target from a listening port.
pub(crate) fn codex_cli_on_port(
    _port: u16,
    _wanted_env: &[&str],
) -> Option<(Vec<String>, HashMap<String, String>)> {
    None
}

const WINDOWS_TO_UNIX_EPOCH_SECS: u64 = 11_644_473_600;
const TICKS_PER_SECOND: u64 = 10_000_000;

struct ProcessHandle(windows_sys::Win32::Foundation::HANDLE);
impl Drop for ProcessHandle {
    fn drop(&mut self) {
        // SAFETY: `self.0` is a valid non-null handle returned by OpenProcess.
        unsafe { windows_sys::Win32::Foundation::CloseHandle(self.0) };
    }
}

fn filetime_to_unix_seconds(ticks: u64) -> Option<i64> {
    let secs = ticks / TICKS_PER_SECOND;
    let unix = secs.checked_sub(WINDOWS_TO_UNIX_EPOCH_SECS)?;
    i64::try_from(unix).ok()
}

/// The process's creation time as raw FILETIME ticks (100 ns), so ancestry
/// comparisons can reject a reused PID even within one second.
fn creation_ticks(handle: windows_sys::Win32::Foundation::HANDLE) -> Option<u64> {
    use windows_sys::Win32::{Foundation::FILETIME, System::Threading::GetProcessTimes};
    let mut created = FILETIME {
        dwLowDateTime: 0,
        dwHighDateTime: 0,
    };
    let mut exited = FILETIME {
        dwLowDateTime: 0,
        dwHighDateTime: 0,
    };
    let mut kernel = FILETIME {
        dwLowDateTime: 0,
        dwHighDateTime: 0,
    };
    let mut user = FILETIME {
        dwLowDateTime: 0,
        dwHighDateTime: 0,
    };
    // SAFETY: `handle` is a valid process handle with PROCESS_QUERY_LIMITED_INFORMATION.
    let ok = unsafe { GetProcessTimes(handle, &mut created, &mut exited, &mut kernel, &mut user) };
    (ok != 0).then_some(((created.dwHighDateTime as u64) << 32) | created.dwLowDateTime as u64)
}

pub(super) fn creation_unix_seconds(handle: windows_sys::Win32::Foundation::HANDLE) -> Option<i64> {
    filetime_to_unix_seconds(creation_ticks(handle)?)
}

fn handle_runs(handle: windows_sys::Win32::Foundation::HANDLE) -> bool {
    use windows_sys::Win32::{Foundation::WAIT_TIMEOUT, System::Threading::WaitForSingleObject};
    // SAFETY: `handle` is a valid process handle opened with SYNCHRONIZE.
    // Checking the handle's wait state avoids misclassifying a process whose
    // exit code happens to equal STILL_ACTIVE (259).
    unsafe { WaitForSingleObject(handle, 0) == WAIT_TIMEOUT }
}

/// Whether a process still runs on `pid` and started when `started` says (in
/// Unix seconds, +/- 2 s tolerance for PID-reuse checks). Matches Unix `pids`:
/// `pid <= 0` or an unopenable elevated/other-user process (`ERROR_ACCESS_DENIED`)
/// is taken on trust; exited or missing processes return `false`.
pub(crate) fn process_runs(pid: i32, started: Option<i64>) -> bool {
    use windows_sys::Win32::{
        Foundation::{GetLastError, ERROR_ACCESS_DENIED},
        System::Threading::{OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_SYNCHRONIZE},
    };
    if pid <= 0 {
        return true;
    }
    // SAFETY: OpenProcess only requests limited query + wait access to `pid`.
    let handle = unsafe {
        OpenProcess(
            PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_SYNCHRONIZE,
            0,
            pid as u32,
        )
    };
    if handle.is_null() {
        return unsafe { GetLastError() } == ERROR_ACCESS_DENIED;
    }
    let handle = ProcessHandle(handle);
    if !handle_runs(handle.0) {
        return false;
    }
    match (started, creation_unix_seconds(handle.0)) {
        (Some(said), Some(began)) => (said - began).abs() <= 2,
        _ => true,
    }
}

/// When the running process on `pid` started, in Unix seconds.
pub(crate) fn process_start(pid: i32) -> Option<i64> {
    use windows_sys::Win32::System::Threading::{
        OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_SYNCHRONIZE,
    };
    if pid <= 0 {
        return None;
    }
    // SAFETY: OpenProcess only requests limited query + wait access to `pid`.
    let handle = unsafe {
        OpenProcess(
            PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_SYNCHRONIZE,
            0,
            pid as u32,
        )
    };
    if handle.is_null() {
        return None;
    }
    let handle = ProcessHandle(handle);
    if !handle_runs(handle.0) {
        return None;
    }
    creation_unix_seconds(handle.0)
}

/// Not read on Windows yet: no client's hooks whose process is told by it
/// (Kimi Code's) are launched here.
pub(crate) fn process_stamp(_pid: u32) -> Option<String> {
    None
}

/// Not asked on Windows yet: no process counts as reading a terminal, so a
/// hook that waits only beside one leaves at once.
pub(crate) fn terminal_io(_pid: i32) -> bool {
    false
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::process::{Command, Stdio};

    #[test]
    fn native_argv_preserves_unicode_spaces_empty_values_and_backslashes() {
        assert_eq!(
            arguments(
                r#""C:\Program Files\Claude\claude.exe" --model "模型 one" "" "C:\my project\\""# // l10n-ignore: test data
            ),
            Some(vec![
                r"C:\Program Files\Claude\claude.exe".into(),
                "--model".into(),
                "模型 one".into(), // l10n-ignore: test data
                "".into(),
                "C:\\my project\\".into(),
            ])
        );
        assert!(arguments("").is_none());
        assert!(arguments("codex\0daemon").is_none());
    }

    /// The chain is read without a shell: the child test process finds the
    /// test binary that started it, with its pid, and stops where its own
    /// user's processes end.
    #[test]
    fn ancestry_reads_the_same_user_parent_in_a_real_windows_process() {
        if std::env::var_os("AGENT_HUD_TEST_ANCESTRY_CHILD").is_some() {
            let started = std::time::Instant::now();
            let parents = parent_processes();
            eprintln!(
                "ancestry: read {} parents in {}ms",
                parents.len(),
                started.elapsed().as_millis()
            );
            let parent = parents
                .first()
                .expect("the same-user test parent must be visible");
            assert_eq!(
                parent.executable.canonicalize().unwrap(),
                std::env::current_exe().unwrap().canonicalize().unwrap()
            );
            assert!(parent.pid.is_some_and(|pid| pid > 0));
            assert!(!parent.arguments.is_empty());
            return;
        }
        let name = format!(
            "{}::ancestry_reads_the_same_user_parent_in_a_real_windows_process",
            module_path!().split_once("::").unwrap().1
        );
        let output = Command::new(std::env::current_exe().unwrap())
            .args(["--exact", &name, "--nocapture"])
            .env("AGENT_HUD_TEST_ANCESTRY_CHILD", "1")
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "child status: {}\nstdout:\n{}\nstderr:\n{}",
            output.status,
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        );
    }

    fn same_program_ids(rows: &[(u32, u32, &str, u64)], start: u32) -> Vec<u32> {
        let Some(program) = rows.iter().find(|row| row.0 == start).map(|row| row.2) else {
            return Vec::new();
        };
        if !agent_hud_agents::trae::process::windows_desktop_application(std::path::Path::new(
            program,
        )) {
            return Vec::new();
        }
        let processes = rows
            .iter()
            .map(|(pid, parent, path, started)| (*pid, (*parent, PathBuf::from(*path), *started)))
            .collect::<HashMap<_, _>>();
        ancestors_of_same_program(start, |pid| processes.get(&pid).cloned())
    }

    #[test]
    fn app_ancestors_crosses_helpers_of_one_program_and_stops_at_the_app_boundary() {
        let trae = r"C:\Apps\Trae CN\Trae CN.exe";
        let rows = [
            (80, 70, trae, 300),
            (70, 50, trae, 200),
            (50, 40, trae, 100),
            (40, 30, r"C:\Windows\explorer.exe", 50),
            (30, 0, r"C:\Windows\explorer.exe", 10),
        ];
        // An Electron helper above another helper reaches the app process,
        // then stops at the program that launched the app.
        assert_eq!(same_program_ids(&rows, 80), vec![70, 50]);
        assert_eq!(same_program_ids(&rows, 70), vec![50]);
    }

    #[test]
    fn app_ancestors_do_not_bridge_console_hosts_or_interpreters() {
        for shell in [
            r"C:\Windows\System32\cmd.exe",
            r"C:\Windows\System32\WindowsPowerShell\v1.0\powershell.exe",
            r"C:\Program Files\nodejs\node.exe",
        ] {
            let rows = [
                (70, 50, shell, 200),
                (50, 40, shell, 100),
                (40, 0, shell, 50),
            ];
            assert!(same_program_ids(&rows, 70).is_empty(), "{shell}");
        }
    }

    #[test]
    fn app_ancestors_match_the_whole_executable_path_not_its_name() {
        let rows = [
            (20, 10, r"c:/apps/trae cn/TRAE CN.EXE", 200),
            (10, 0, r"C:\APPS\Trae CN\trae cn.exe", 100),
        ];
        assert_eq!(same_program_ids(&rows, 20), vec![10]);

        let other_folder = [
            (20, 10, r"C:\Apps\Trae CN\Trae CN.exe", 200),
            (10, 0, r"D:\Portable\Trae CN.exe", 100),
        ];
        assert!(same_program_ids(&other_folder, 20).is_empty());

        let same_folder = [
            (20, 10, r"C:\Apps\Trae CN\Trae CN.exe", 200),
            (10, 0, r"C:\Apps\Trae CN\electron.exe", 100),
        ];
        assert!(same_program_ids(&same_folder, 20).is_empty());

        let wrong_folder = [
            (20, 10, r"D:\Portable\Trae CN.exe", 200),
            (10, 0, r"D:\Portable\Trae CN.exe", 100),
        ];
        assert!(same_program_ids(&wrong_folder, 20).is_empty());
    }

    #[test]
    fn app_ancestors_stop_at_reused_pids_cycles_missing_processes_and_sixteen() {
        let trae = r"C:\Apps\Trae CN\Trae CN.exe";
        // 100 ns apart: a reused PID created in the same clock second.
        let reused = [(20, 10, trae, 10_000_000), (10, 0, trae, 10_000_001)];
        assert!(same_program_ids(&reused, 20).is_empty());

        let cycle = [(20, 10, trae, 200), (10, 20, trae, 100)];
        assert_eq!(same_program_ids(&cycle, 20), vec![10]);
        let own_parent = [(10, 10, trae, 100)];
        assert!(same_program_ids(&own_parent, 10).is_empty());

        let missing = [(20, 10, trae, 100)];
        assert!(same_program_ids(&missing, 20).is_empty());
        assert!(same_program_ids(&[], 20).is_empty());

        let long = (0..25)
            .map(|i| (200 - i, 199 - i, trae, 1000 - i as u64))
            .collect::<Vec<_>>();
        assert_eq!(
            same_program_ids(&long, 200),
            (184..=199).rev().collect::<Vec<_>>()
        );
    }

    #[test]
    fn app_ancestors_reads_the_same_program_parent_in_a_real_windows_process() {
        if std::env::var_os("AGENT_HUD_TEST_APP_ANCESTOR_CHILD").is_some() {
            let expected = std::env::var("AGENT_HUD_TEST_APP_ANCESTOR_PARENT")
                .unwrap()
                .parse::<u32>()
                .unwrap();
            let me = token_user(unsafe { GetCurrentProcess() }).unwrap();
            let parents = parent_ids().unwrap();
            let ancestors = ancestors_of_same_program(std::process::id(), |process| {
                let parent = *parents.get(&process)?;
                let (path, started) = same_user_program(process, &me)?;
                Some((parent, path, started))
            });
            assert_eq!(ancestors.first(), Some(&expected), "{ancestors:?}");
            return;
        }
        let name = format!(
            "{}::app_ancestors_reads_the_same_program_parent_in_a_real_windows_process",
            module_path!().split_once("::").unwrap().1
        );
        let output = Command::new(std::env::current_exe().unwrap())
            .args(["--exact", &name, "--nocapture"])
            .env("AGENT_HUD_TEST_APP_ANCESTOR_CHILD", "1")
            .env(
                "AGENT_HUD_TEST_APP_ANCESTOR_PARENT",
                std::process::id().to_string(),
            )
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "child status: {}\nstdout:\n{}\nstderr:\n{}",
            output.status,
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        );
    }

    #[test]
    fn filetime_converts_epoch_and_modern_timestamps() {
        assert_eq!(filetime_to_unix_seconds(0), None);
        assert_eq!(
            filetime_to_unix_seconds(WINDOWS_TO_UNIX_EPOCH_SECS * TICKS_PER_SECOND),
            Some(0)
        );
        let sample: u64 = 1_750_000_000;
        assert_eq!(
            filetime_to_unix_seconds((WINDOWS_TO_UNIX_EPOCH_SECS + sample) * TICKS_PER_SECOND),
            Some(sample as i64)
        );
    }

    #[test]
    fn a_pid_runs_while_its_process_does_and_started_when_said() {
        let own = std::process::id() as i32;
        let began = process_start(own).expect("current process start time is readable");
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_secs() as i64;
        assert!(began <= now + 2 && began >= now - 86_400, "began={began}");
        assert!(process_runs(own, None));
        assert!(process_runs(own, Some(began)), "the same process");
        assert!(process_runs(own, Some(began + 2)), "within tolerance");
        assert!(!process_runs(own, Some(began - 86_400)), "a reused pid");
        assert!(process_runs(0, None));
        assert!(process_runs(-1, None));
        assert_eq!(process_start(0), None);
        assert_eq!(process_start(-1), None);

        let system = std::env::var_os("SystemRoot").unwrap();
        let cmd = PathBuf::from(system).join("System32\\cmd.exe");
        for exit_code in [0i32, 259] {
            let mut child = Command::new(&cmd)
                .args(["/D", "/C", &format!("exit {exit_code}")])
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .spawn()
                .unwrap();
            let pid = child.id() as i32;
            let status = child.wait().unwrap();
            assert_eq!(status.code(), Some(exit_code));
            // While `child` still holds the process handle (even with exit code 259 == STILL_ACTIVE):
            assert!(
                !process_runs(pid, None),
                "exited process ({exit_code}) with open handle"
            );
            assert_eq!(process_start(pid), None);
            // After closing the handle:
            drop(child);
            assert!(
                !process_runs(pid, None),
                "exited process ({exit_code}) after close"
            );
        }
    }
}
