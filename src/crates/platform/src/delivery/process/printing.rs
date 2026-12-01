//! A launched client that prints as it works, into files with no name left:
//! unlike a pipe they do not break when the app exits, so the client works
//! on, and the system frees them once it has ended too.
use super::*;
use std::{fs::File, io::Read};

/// How much of what it prints is kept.
const KEPT: usize = 256 * 1024;

pub(super) fn launch(plan: &CommandPlan, input: &str, folder: &Path) -> Result<Launched> {
    if !plan.executable.is_absolute() {
        return Err(Failure::InvalidInput("Explicit executable required".into()));
    }
    // A Windows shim runs as the program it names, as `run` does.
    let mut command = crate::os::engine_command(&plan.executable, &plan.arguments)
        .map_err(Failure::Unsupported)?;
    let (out, mut stdout) = unnamed(folder)?;
    let (err, mut stderr) = unnamed(folder)?;
    command
        .envs(&plan.environment)
        .stdin(Stdio::piped())
        .stdout(out)
        .stderr(err);
    if let Some(folder) = &plan.directory {
        command.current_dir(folder);
    }
    crate::os::configure_command(&mut command);
    children::detach(&mut command);
    let mut child = crate::os::spawn(&mut command)?;
    let mut stdin = child.stdin.take().expect("piped stdin");
    let launched = Launched::default();
    let watcher = launched.clone();
    let input = input.to_owned();
    std::thread::spawn(move || {
        use std::io::Write;
        let _ = stdin.write_all(input.as_bytes());
        drop(stdin);
        let code = loop {
            let ended = child.try_wait();
            // After it ended as well, for what it printed last.
            watcher.print(&more(&mut stdout, watcher.printed().len()));
            match ended {
                Ok(Some(status)) => break status.code(),
                Ok(None) => std::thread::sleep(Duration::from_millis(200)),
                Err(_) => break None,
            }
        };
        watcher.end(ProcessOutput {
            code,
            stdout: watcher.printed(),
            stderr: more(&mut stderr, 0),
            timed_out: false,
        });
    });
    Ok(launched)
}

/// A new file in `folder` to write into and to read, each from a place of
/// its own, whose name is gone already: on Windows it goes with the last of
/// its handles, where the file system keeps it until then.
fn unnamed(folder: &Path) -> Result<(File, File)> {
    let path = folder.join(format!("run-{}.out", uuid::Uuid::new_v4()));
    let write = host::new_file_options().open(&path)?;
    let read = File::open(&path);
    let removed = std::fs::remove_file(&path);
    let read = read?;
    removed?;
    Ok((write, read))
}

/// What was written since the last look, with `kept` bytes kept already.
fn more(file: &mut File, kept: usize) -> Vec<u8> {
    let mut bytes = Vec::new();
    let _ = file
        .take(KEPT.saturating_sub(kept) as u64)
        .read_to_end(&mut bytes);
    bytes
}

#[cfg(test)]
mod tests {
    use super::*;

    const MARK: &str = "AGENT_HUD_TEST_PRINTS_UNTIL";

    /// Not a test of its own: the program the test below launches, which is
    /// this one. It prints what it was given, then works until a file is there.
    #[test]
    fn prints_until_told() {
        use std::io::Write;
        let Some(stop) = std::env::var_os(MARK) else {
            return;
        };
        let mut given = String::new();
        std::io::stdin().read_to_string(&mut given).unwrap();
        writeln!(std::io::stdout(), "given {given}").unwrap();
        writeln!(std::io::stderr(), "on the side").unwrap();
        while !Path::new(&stop).exists() {
            std::thread::sleep(Duration::from_millis(20));
        }
        writeln!(std::io::stdout(), "told").unwrap();
    }

    #[test]
    fn what_a_client_prints_is_read_while_it_runs_and_no_file_is_left() {
        let temp = tempfile::tempdir().unwrap();
        let folder = temp.path().join("runs");
        std::fs::create_dir(&folder).unwrap();
        let stop = temp.path().join("stop");
        let plan = CommandPlan {
            executable: std::env::current_exe().unwrap(),
            arguments: [
                "--exact",
                "delivery::process::printing::tests::prints_until_told",
                "--nocapture",
            ]
            .map(String::from)
            .to_vec(),
            directory: Some(temp.path().to_path_buf()),
            environment: [(MARK.to_owned(), stop.to_string_lossy().into_owned())].into(),
            timeout: Duration::ZERO,
        };
        let launched = launch(&plan, "these words", &folder).unwrap();
        let waited = Instant::now();
        let holds = |bytes: &[u8], words| String::from_utf8_lossy(bytes).contains(words);
        while !holds(&launched.printed(), "given these words") {
            assert!(waited.elapsed() < Duration::from_secs(30));
            std::thread::sleep(Duration::from_millis(20));
        }
        assert!(launched.ended().is_none());
        assert!(!holds(&launched.printed(), "told"));
        std::fs::write(&stop, "").unwrap();
        let ended = loop {
            if let Some(ended) = launched.ended() {
                break ended;
            }
            assert!(waited.elapsed() < Duration::from_secs(60));
            std::thread::sleep(Duration::from_millis(20));
        };
        assert_eq!(ended.code, Some(0));
        assert!(holds(&ended.stdout, "told") && holds(&ended.stderr, "on the side"));
        assert_eq!(std::fs::read_dir(&folder).unwrap().count(), 0);
    }
}
