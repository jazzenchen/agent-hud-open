//! A program started for one errand: an agent's own server, asked on
//! loopback for something a person clicked, and ended with it. It ends as
//! this is dropped, and with the app should that be gone first, so nothing
//! of it is left running on any path.
use super::*;
use std::{
    io::BufRead,
    process::{Child, ChildStdin},
    sync::mpsc::{Receiver, RecvTimeoutError},
};

/// How long it has to end by itself, once told to.
const ENDS_WITHIN: Duration = Duration::from_secs(5);

/// Why an errand's program did not say what it was listened for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::delivery) enum Silent {
    /// It ended by itself.
    Ended,
    /// It still ran when the time was up.
    Late,
}

pub(in crate::delivery) struct Errand {
    child: Child,
    /// Ends its descendants with it, where the host can.
    job: Option<children::Job>,
    /// Closing it tells the program to end.
    input: Option<ChildStdin>,
    /// The lines it prints.
    lines: Receiver<String>,
}

impl Errand {
    /// Starts `plan`, whose timeout is not used: its caller ends it.
    pub fn start(plan: &CommandPlan) -> Result<Self> {
        if !plan.executable.is_absolute() {
            return Err(Failure::InvalidInput("Explicit executable required".into()));
        }
        let mut command = children::tethered(&plan.executable, &plan.arguments)?;
        command
            .envs(&plan.environment)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null());
        if let Some(folder) = &plan.directory {
            command.current_dir(folder);
        }
        crate::os::configure_command(&mut command);
        let job = children::Job::new()?;
        let mut child = crate::os::spawn(&mut command)?;
        let input = child.stdin.take();
        let stdout = child.stdout.take().expect("piped stdout");
        let (sender, lines) = std::sync::mpsc::channel();
        // It reads on to the end, so the program never waits for a reader.
        std::thread::spawn(move || {
            for line in std::io::BufReader::new(stdout).split(b'\n') {
                let Ok(line) = line else { break };
                let _ = sender.send(String::from_utf8_lossy(&line).into_owned());
            }
        });
        let errand = Self {
            child,
            job: Some(job),
            input,
            lines,
        };
        if let Some(job) = &errand.job {
            job.assign(&errand.child)?;
        }
        Ok(errand)
    }

    /// The first thing it prints that `read` makes something of, `within`
    /// this time.
    pub fn says<T>(
        &self,
        within: Duration,
        read: impl Fn(&str) -> Option<T>,
    ) -> std::result::Result<T, Silent> {
        let deadline = Instant::now() + within;
        loop {
            let left = deadline.saturating_duration_since(Instant::now());
            match self.lines.recv_timeout(left) {
                Ok(line) => {
                    if let Some(said) = read(&line) {
                        return Ok(said);
                    }
                }
                Err(RecvTimeoutError::Timeout) => return Err(Silent::Late),
                Err(RecvTimeoutError::Disconnected) => return Err(Silent::Ended),
            }
        }
    }

    /// Tells it to end and waits for that, then ends what is left of it.
    fn end(&mut self) {
        self.input.take();
        let deadline = Instant::now() + ENDS_WITHIN;
        while children::ENDS_BY_ITSELF && Instant::now() < deadline {
            match self.child.try_wait() {
                Ok(None) => std::thread::sleep(Duration::from_millis(10)),
                _ => break,
            }
        }
        if !matches!(self.child.try_wait(), Ok(Some(_))) {
            children::cut(&mut self.child);
        }
        self.job.take();
        let _ = self.child.wait();
    }
}

impl Drop for Errand {
    fn drop(&mut self) {
        self.end();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// This test program again, as the errand's: it says its pid, then waits.
    const CHILD: &str = "AGENT_HUD_TEST_ERRAND_CHILD";

    fn errand(mode: &str) -> Errand {
        let name = format!(
            "{}::an_errand_ends_with_its_owner",
            module_path!().split_once("::").unwrap().1
        );
        Errand::start(&CommandPlan {
            executable: std::env::current_exe().unwrap(),
            arguments: vec!["--exact".into(), name, "--nocapture".into()],
            directory: None,
            environment: BTreeMap::from([(CHILD.into(), mode.into())]),
            timeout: Duration::ZERO,
        })
        .unwrap()
    }

    fn pid(errand: &Errand) -> i32 {
        let said = errand.says(Duration::from_secs(20), |line| {
            line.split_once("pid ")?.1.trim().parse().ok()
        });
        said.expect("its pid")
    }

    #[test]
    fn an_errand_ends_with_its_owner() {
        if let Some(mode) = std::env::var_os(CHILD) {
            println!("\npid {}", std::process::id());
            if mode == "waits" {
                std::thread::sleep(Duration::from_secs(60));
            }
            return;
        }
        let waiting = errand("waits");
        let pid = pid(&waiting);
        assert!(crate::os::process_runs(pid, None));
        let began = Instant::now();
        drop(waiting);
        assert!(!crate::os::process_runs(pid, None), "it is gone");
        assert!(began.elapsed() < ENDS_WITHIN, "and was told to go");
        // One that ended by itself says nothing more, at once.
        let ended = errand("ends");
        let began = Instant::now();
        let said = ended.says(Duration::from_secs(30), |_| None::<()>);
        assert_eq!(said, Err(Silent::Ended));
        assert!(began.elapsed() < Duration::from_secs(20));
    }
}
