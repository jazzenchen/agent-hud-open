//! Owner-only files on Windows: the owner SID and a protected per-user DACL.
use super::acl;
use std::{
    fs,
    io::{self, Read},
    path::Path,
};

/// A directory only this user can open, created when absent. A reparse point
/// or another user's directory is refused.
pub(crate) fn private_directory(path: &Path) -> Result<(), String> {
    acl::private_directory(path)
}

pub(crate) fn owned_by_user(path: &Path, _metadata: &fs::Metadata) -> bool {
    acl::owned_path(path)
}

/// A client's transcript this user may read: owned by this user, or by the
/// owner Windows gives this process's files (for an elevated administrator,
/// the Administrators group), as an elevated Claude Code's transcripts are.
/// Only transcript reads accept that; the app's own folders never do.
pub(crate) fn user_transcript(path: &Path, metadata: &fs::Metadata) -> bool {
    owned_by_user(path, metadata) || acl::owned_by_default_owner(path)
}

/// Files inherit the private directory's protected DACL, so ownership is the check.
pub(crate) fn owner_only(path: &Path, metadata: &fs::Metadata) -> bool {
    owned_by_user(path, metadata)
}

/// New files have an explicit current-user owner even in elevated processes.
pub(crate) fn private_file(path: &Path, create_new: bool) -> io::Result<fs::File> {
    acl::private_file(path, create_new)
}

/// Not read on Windows yet: no client whose rule asks for one (Kimi Code)
/// has its hooks launched here.
pub(crate) fn small_file(_path: &Path, _limit: u64) -> Option<Vec<u8>> {
    None
}

/// A private append-only handle for overlapping completion hooks.
pub(crate) fn private_append(path: &Path) -> io::Result<fs::File> {
    acl::append_file(path)
}

#[cfg(test)]
#[test]
fn overlapping_cursor_log_handles_append_in_write_order() {
    use std::io::Write;
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("turns.jsonl");
    let mut a = private_append(&path).unwrap();
    let mut b = private_append(&path).unwrap();
    b.write_all(b"second\n").unwrap();
    a.write_all(b"first\n").unwrap();
    assert_eq!(fs::read(path).unwrap(), b"second\nfirst\n");
}

/// A hook payload from stdin, or Err after five seconds or past `limit` bytes.
/// Windows console and pipe handles cannot be polled, so a thread reads.
///
/// A payload is one JSON object, and clients on Windows (Claude Code among
/// them) may write it without closing stdin, so the payload is taken as soon
/// as it is a complete JSON value instead of waiting out the five seconds.
pub(crate) fn read_stdin(bytes: &mut Vec<u8>, limit: usize) -> Result<(), ()> {
    use std::time::{Duration, Instant};
    let (sender, receiver) = std::sync::mpsc::channel::<Option<Vec<u8>>>();
    std::thread::spawn(move || {
        let mut stdin = io::stdin().lock();
        let mut chunk = vec![0u8; 64 * 1024];
        loop {
            match stdin.read(&mut chunk) {
                Ok(0) | Err(_) => {
                    let _ = sender.send(None);
                    return;
                }
                Ok(count) => {
                    if sender.send(Some(chunk[..count].to_vec())).is_err() {
                        return;
                    }
                }
            }
        }
    });
    let deadline = Instant::now() + Duration::from_secs(5);
    let mut input = Vec::new();
    loop {
        let left = deadline.saturating_duration_since(Instant::now());
        match receiver.recv_timeout(left) {
            Ok(Some(chunk)) => {
                input.extend_from_slice(&chunk);
                if input.len() > limit {
                    return Err(());
                }
                if complete_json(&input) {
                    break;
                }
            }
            // End of input: whatever arrived is the payload.
            Ok(None) | Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => break,
            Err(std::sync::mpsc::RecvTimeoutError::Timeout) => return Err(()),
        }
    }
    *bytes = input;
    Ok(())
}

/// Whether the bytes are one whole JSON value, surrounding whitespace aside.
fn complete_json(bytes: &[u8]) -> bool {
    serde_json::from_slice::<serde::de::IgnoredAny>(bytes).is_ok()
}

/// Render the handler using the client's Windows launch contract.
pub(crate) fn hook_configuration(
    source: &str,
    flag: &str,
    current: &serde_json::Value,
    executable: Option<&Path>,
    environment: &super::Environment,
) -> Result<serde_json::Value, String> {
    // The desktop client running the hook may not inherit the HUD's environment.
    let data_dir = super::environment_value(environment, agent_hud_agents::DATA_DIR_VARIABLE)
        .filter(|value| !value.is_empty());
    agent_hud_agents::patch_configuration_for_windows_with_data_dir(
        source,
        flag,
        current,
        executable.and_then(Path::to_str),
        data_dir,
    )
}

/// A client whose settings are text has no Windows launch contract yet:
/// its handlers can only be taken out here.
pub(crate) fn hook_text(
    source: &str,
    flag: &str,
    original: &str,
    executable: Option<&Path>,
) -> Result<String, String> {
    if executable.is_some() {
        return Err(format!(
            "{source} has no verified Windows hook launch contract; its configuration was not changed"
        ));
    }
    agent_hud_agents::patch_text(source, flag, original, None)
}

/// Writes a stand-in for a command line that tests name but never run.
/// Claude Code discovery asks Windows for the file's executable type.
#[cfg(any(test, feature = "fixtures"))]
pub(crate) fn stand_in_executable(path: &Path) -> io::Result<()> {
    if path
        .file_name()
        .is_some_and(|name| name.eq_ignore_ascii_case("claude.exe"))
    {
        let root = std::path::PathBuf::from(std::env::var_os("SystemRoot").unwrap());
        return fs::copy(root.join("System32/where.exe"), path).map(|_| ());
    }
    fs::write(path, b"stand-in, never run")
}

/// Writes a stand-in for an editor's launcher under a command line's name
/// in `dir`, as the Antigravity IDE installs one: a `.cmd` that starts the
/// editor. Never run.
#[cfg(test)]
pub(crate) fn stand_in_launcher(dir: &Path, name: &str) -> io::Result<std::path::PathBuf> {
    let path = dir.join(format!("{name}.cmd"));
    fs::write(&path, "@echo off\r\n\"%~dp0..\\Antigravity.exe\" %*\r\n")?;
    Ok(path)
}

#[cfg(test)]
mod tests {
    use super::{complete_json, user_transcript};

    /// Exercise the actual Windows PowerShell parser, including its smart quotes.
    /// This child writes only the value it inherited, never a real hook event.
    #[test]
    fn codex_powershell_passes_the_literal_data_folder_to_the_callback() {
        let temp = tempfile::tempdir().unwrap();
        let callback = temp.path().join("Agent HUD's.cmd");
        let result = temp.path().join("received.txt");
        std::fs::write(
            &callback,
            "@powershell.exe -NoProfile -NonInteractive -Command \"[IO.File]::WriteAllText($env:HUD_PROBE, $env:AGENTHUD_DATA_DIR)\"\r\n",
        )
        .unwrap();
        let folder = r"D:\O'Brien\下一个’s $folder\‘one’‚two‛\main";
        let environment =
            super::super::Environment::from([("AgentHud_Data_Dir".into(), folder.into())]);
        let config = super::hook_configuration(
            "codex",
            "--session-origin-hook",
            &serde_json::json!({}),
            Some(&callback),
            &environment,
        )
        .unwrap();
        let command = config["hooks"]["SessionStart"][0]["hooks"][0]["commandWindows"]
            .as_str()
            .unwrap();
        let mut parts = command.split_ascii_whitespace();
        assert_eq!(parts.next(), Some("powershell.exe"));
        let output = std::process::Command::new("powershell.exe")
            .args(parts)
            .env("HUD_PROBE", &result)
            .env(agent_hud_agents::DATA_DIR_VARIABLE, "inherited")
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        assert_eq!(std::fs::read_to_string(result).unwrap(), folder);
    }

    #[test]
    fn codex_hooks_take_only_the_data_override_from_the_host_environment() {
        let executable = std::path::Path::new(r"C:\Agent HUD.exe");
        let render = |env| {
            super::hook_configuration(
                "codex",
                "--permission-hook",
                &serde_json::json!({}),
                Some(executable),
                &env,
            )
            .unwrap()
        };
        let plain = render(Default::default());
        let mut env = super::super::Environment::from([
            ("Other".into(), "unrelated".into()),
            ("AgentHud_Data_Dir".into(), String::new()),
        ]);
        assert_eq!(render(env.clone()), plain);
        let folder = r"D:\HUD data";
        env.insert("AgentHud_Data_Dir".into(), folder.into());
        let custom = render(env);
        assert_ne!(custom, plain);
        assert_eq!(
            custom,
            render(super::super::Environment::from([(
                agent_hud_agents::DATA_DIR_VARIABLE.into(),
                folder.into()
            )]))
        );
    }

    /// What this process writes is owned by the user, or for an elevated
    /// process by the Administrators group; a transcript read accepts both.
    #[test]
    fn a_transcript_this_process_writes_is_readable_elevated_or_not() {
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("t.jsonl");
        std::fs::write(&path, b"{}\n").unwrap();
        let metadata = std::fs::metadata(&path).unwrap();
        assert!(user_transcript(&path, &metadata));
        assert!(!user_transcript(&temp.path().join("missing"), &metadata));
    }

    /// An elevated process's own folders belong to the Administrators group
    /// (as a channel an elevated run left behind does): such a channel is
    /// moved aside and made again, owned by the user. Run without elevation,
    /// the folder is the user's own and stays where it is.
    #[test]
    fn a_channel_another_owner_made_is_moved_aside_and_made_again() {
        let temp = tempfile::tempdir().unwrap();
        let channel = temp.path().join("deepseek-channel");
        std::fs::create_dir(&channel).unwrap();
        std::fs::write(channel.join("old.json"), b"{}").unwrap();
        let foreign = !super::owned_by_user(&channel, &std::fs::metadata(&channel).unwrap());
        crate::os::channel_directory(&channel).unwrap();
        assert!(super::owned_by_user(
            &channel,
            &std::fs::metadata(&channel).unwrap()
        ));
        let aside = std::fs::read_dir(temp.path())
            .unwrap()
            .flatten()
            .filter(|entry| {
                entry
                    .file_name()
                    .to_string_lossy()
                    .contains(".other-owner-")
            })
            .count();
        assert_eq!(aside, usize::from(foreign));
        assert_eq!(channel.join("old.json").exists(), !foreign);
    }

    #[test]
    fn a_payload_is_taken_once_its_json_is_whole() {
        assert!(complete_json(b"{\"a\":{\"b\":[1,2]}}\r\n"));
        assert!(!complete_json(b"{\"a\":{\"b\":[1,2]"));
        assert!(!complete_json(b""));
        assert!(!complete_json(b"{\"text\":\"a } inside\""));
    }
}
