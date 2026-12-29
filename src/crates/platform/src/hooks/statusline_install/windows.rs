//! agy uses cmd /c. Never interpolate payload data or a user's renderer.
use super::{InstallContext, FLAG};
use serde_json::{json, Value};
use std::path::Path;

pub(super) fn callback(
    context: &InstallContext,
    data: &Path,
    settings: &Path,
) -> Result<String, String> {
    fn quote(path: &Path) -> Result<String, String> {
        let text = path.to_str().ok_or("Invalid status-line path")?;
        if !path.is_absolute()
            || text.chars().any(char::is_control)
            || text.contains(['"', '%', '!', '^', '&', '|', '<', '>'])
            || text.ends_with(['\\', '/'])
        {
            return Err("Unsupported command characters in status-line path".into());
        }
        Ok(format!("\"{text}\""))
    }
    // Rust canonicalizes a drive path with a prefix cmd cannot
    // launch as a command name. Strip the verbatim prefix only for drive
    // paths and verify that the ordinary spelling still names the owner.
    // Keep the original data and settings arguments for the receiver.
    let owner = context
        .executable
        .to_str()
        .ok_or("Invalid status-line owner")?;
    let owner = owner.strip_prefix(r"\\?\").unwrap_or(owner);
    let executable = Path::new(owner);
    if !matches!(executable.components().next(),
        Some(std::path::Component::Prefix(p)) if matches!(p.kind(),std::path::Prefix::Disk(_)))
        || owner.contains(['?', '*'])
        || (executable != context.executable
            && executable.canonicalize().as_ref().ok() != Some(&context.executable))
    {
        return Err("The status-line owner must be a usable local drive path".into());
    }
    // Prefix the quoted executable so cmd /c does not strip the outer quotes.
    let line = format!(
        "@{} {FLAG} {} {}",
        quote(executable)?.replace('/', "\\"),
        quote(data)?,
        quote(settings)?
    );
    if line.encode_utf16().count() > 8000 {
        return Err("Status-line command too long".into());
    }
    Ok(line)
}

pub(super) fn installed_line(original: Option<&Value>, callback: &str) -> Result<Value, String> {
    if original.is_some_and(|v| !v.is_object() || v["enabled"] != false) {
        return Err(
            "An existing status line cannot be chained safely here. Settings unchanged.".into(),
        );
    }
    // Only the HUD runs here. Its diagnostics and failures must never
    // reach agy or disable the default line if the owner disappears.
    let mut installed = original.cloned().unwrap_or_else(|| json!({}));
    installed["enabled"] = json!(true);
    installed["type"] = json!("command");
    installed["command"] = json!(format!("({callback}) >NUL 2>&1 || ver >NUL"));
    installed["stack_with_default"] = json!(true);
    Ok(installed)
}

#[test]
fn cmd_silences_only_the_hud_callback_even_when_it_fails() {
    use std::{os::windows::process::CommandExt, process::Command};

    let root = tempfile::tempdir().unwrap();
    let cmd = Path::new(&std::env::var_os("SystemRoot").unwrap())
        .join("System32")
        .join("cmd.exe");
    let run = |line: &str| {
        Command::new(&cmd)
            .raw_arg(format!("/d /c {line}"))
            .creation_flags(0x08000000)
            .current_dir(root.path())
            .output()
            .unwrap()
    };
    let noisy = format!(
        r#"@"{}" /d /c "echo out & echo err >&2 & exit /b 19""#,
        cmd.display()
    );
    let control = run(&noisy);
    assert_eq!(control.status.code(), Some(19));
    assert!(!control.stdout.is_empty() && !control.stderr.is_empty());
    for callback in [noisy.as_str(), r#"@".\missing (x86)\HUD.exe""#] {
        let line = installed_line(None, callback).unwrap();
        let result = run(line["command"].as_str().unwrap());
        assert!(result.status.success(), "{result:?}");
        assert!(result.stdout.is_empty() && result.stderr.is_empty());
    }
}

#[test]
fn generated_callback_passes_json_and_quoted_arguments_to_the_owner() {
    use std::{
        fs,
        io::Write,
        os::windows::process::CommandExt,
        process::{Command, Stdio},
    };

    let root = tempfile::tempdir().unwrap();
    let home = root.path().join("HUD (test owner)");
    fs::create_dir(&home).unwrap();
    let exe = home.join("callback helper.cmd");
    // Use a fixed fixture. Neither a command nor a file name comes from stdin.
    fs::write(
        &exe,
        concat!(
            "@echo off\r\n",
            "if not \"%~1\"==\"--antigravity-statusline-hook\" exit /b 7\r\n",
            "if not exist \"%~2\\data.marker\" exit /b 8\r\n",
            "if not exist \"%~3\" exit /b 9\r\n",
            "\"%SystemRoot%\\System32\\findstr.exe\" /L \"fixture\" > received.json\r\n",
            "echo not for display\r\n",
            "echo diagnostic >&2\r\n",
            "exit /b 19\r\n"
        ),
    )
    .unwrap();
    let settings = home.join("test settings.json");
    fs::write(&settings, b"{}").unwrap();
    fs::write(home.join("data.marker"), b"").unwrap();
    let owner = exe.canonicalize().unwrap();
    let mut context = InstallContext {
        home: home.clone(),
        environment: Default::default(),
        executable: owner.clone(),
        canonical_executable: Some(owner),
    };
    let cb = callback(&context, &home, &settings.canonicalize().unwrap()).unwrap();
    let line = installed_line(None, &cb).unwrap();
    let mut child = Command::new(
        Path::new(&std::env::var_os("SystemRoot").unwrap())
            .join("System32")
            .join("cmd.exe"),
    )
    .raw_arg(format!("/d /c {}", line["command"].as_str().unwrap()))
    .creation_flags(0x08000000)
    .current_dir(&home)
    .stdin(Stdio::piped())
    .stdout(Stdio::piped())
    .stderr(Stdio::piped())
    .spawn()
    .unwrap();
    let input = b"{\"fixture\":\"a & b (100%)\"}\r\n";
    child.stdin.take().unwrap().write_all(input).unwrap();
    let out = child.wait_with_output().unwrap();
    assert!(
        out.status.success() && out.stdout.is_empty() && out.stderr.is_empty(),
        "{out:?}"
    );
    assert_eq!(fs::read(home.join("received.json")).unwrap(), input);
    context.executable = home.join("invalid?.exe");
    assert!(callback(&context, &home, &settings).is_err());
}
