//! The one hook process that waits beside a turn (`turns/<key>.waiter.json`).
use super::{read, Steers};
use crate::delivery::atomic_json;
use crate::hooks::rewake::Process;

impl Steers {
    fn waiter(&self, session: &str) -> Option<std::path::PathBuf> {
        Some(
            self.folder()
                .join(format!("{}.waiter.json", Self::key(session)?)),
        )
    }

    /// Whether another hook process already waits for messages for `turn`;
    /// when none does, `waiter` now does.
    pub(crate) fn stand(&self, session: &str, turn: &str, waiter: Process) -> bool {
        let Some(file) = self.waiter(session) else {
            return false;
        };
        if read::<(String, Process)>(&file).is_some_and(|(standing, process)| {
            standing == turn && process != waiter && process.runs()
        }) {
            return false;
        }
        atomic_json(&file, &(turn, waiter)).is_ok()
    }

    /// Whether `waiter` is still the one that waits: two hooks that started
    /// together both stood, and the later one stays.
    pub(crate) fn stands(&self, session: &str, turn: &str, waiter: Process) -> bool {
        self.waiter(session)
            .and_then(|file| read::<(String, Process)>(&file))
            .is_some_and(|(standing, process)| standing == turn && process == waiter)
    }

    /// Whether `waiter` goes on waiting for `turn`: it stands, or nobody does
    /// any more and it stands again. An earlier turn's waiter that left as
    /// this one stood can remove its record; only another waiter of the same
    /// turn that runs takes the place.
    pub(crate) fn keeps_standing(&self, session: &str, turn: &str, waiter: Process) -> bool {
        self.stands(session, turn, waiter) || self.stand(session, turn, waiter)
    }

    /// `waiter` no longer waits.
    pub(crate) fn stand_down(&self, session: &str, turn: &str, waiter: Process) {
        if self.stands(session, turn, waiter) {
            if let Some(file) = self.waiter(session) {
                let _ = std::fs::remove_file(file);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Read;

    /// Set in the child process `another_waiter` starts.
    const CHILD: &str = "AGENT_HUD_TEST_WAITER_CHILD";

    /// Another process that runs until the test lets it go: this test
    /// binary again, which waits for its input to close.
    fn another_waiter() -> std::process::Child {
        let name = format!(
            "{}::a_waiter_whose_record_was_removed_stands_again_but_never_over_another",
            module_path!().split_once("::").unwrap().1
        );
        let mut command = std::process::Command::new(std::env::current_exe().unwrap());
        crate::os::configure_command(&mut command);
        command
            .args(["--exact", &name, "--nocapture"])
            .env(CHILD, "1")
            .stdin(std::process::Stdio::piped())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .spawn()
            .unwrap()
    }

    #[test]
    fn a_waiter_whose_record_was_removed_stands_again_but_never_over_another() {
        if std::env::var_os(CHILD).is_some() {
            let _ = std::io::stdin().read_to_end(&mut Vec::new());
            return;
        }
        let data = tempfile::tempdir().unwrap();
        let steers = Steers::new(&data.path().join("data"));
        let me = Process::of(std::process::id() as i32);
        assert!(steers.stand("s1", "t2", me));
        // The last turn's waiter, leaving, removed the record.
        std::fs::remove_file(steers.waiter("s1").unwrap()).unwrap();
        assert!(steers.keeps_standing("s1", "t2", me));
        assert!(steers.stands("s1", "t2", me));
        // Another waiter of the same turn that runs keeps its place.
        let mut child = another_waiter();
        let other = Process::of(child.id() as i32);
        atomic_json(&steers.waiter("s1").unwrap(), &("t2", other)).unwrap();
        assert!(other.runs());
        assert!(!steers.keeps_standing("s1", "t2", me));
        drop(child.stdin.take());
        child.wait().unwrap();
        // Gone, it holds no place.
        assert!(steers.keeps_standing("s1", "t2", me));
    }
}
