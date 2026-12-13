//! Which Qwen Code process has a session open, as Qwen writes it. Two files
//! say so, and neither is proof by itself: a process killed outright leaves
//! both behind, so whoever reads them asks whether the process still runs.
//!
//! - `sessions/<pid>.json` (`<pid>-<hex>.json` for a process with several
//!   sessions) in its home: the sessions running now, kept up as a process
//!   goes from one to another, and removed as it exits. Since 0.22.
//! - `<session>.runtime.json` beside the session's log: the last process
//!   that opened it, "for external observers". It stays, also when that
//!   process went on to another session, so it counts only for a process the
//!   first says nothing of. Since 0.16.
//!
//! Read in Qwen Code's source and on 0.24.3 and 0.28.6, 2026-12-13.
use crate::Location;
use serde_json::Value;

/// The folder of the first.
pub const REGISTRY: Location = Location::home(&["QWEN_HOME"], &[".qwen"], "sessions");
/// The folders of the second: `<project>/chats` in each.
pub const PROJECTS: Location =
    Location::home(&["QWEN_RUNTIME_DIR", "QWEN_HOME"], &[".qwen"], "projects");

/// A process that said it has a session.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Running {
    pub pid: i32,
    pub session: String,
    /// When it said so, in Unix seconds: the process began before.
    pub at: Option<i64>,
}

impl Running {
    /// From a record of the registry.
    pub fn registered(record: &Value) -> Option<Self> {
        let at = record["startedAt"].as_f64().map(|at| (at / 1000.0) as i64);
        Self::of(&record["pid"], &record["sessionId"], at)
    }
    /// From the file beside a session's log.
    pub fn beside(record: &Value) -> Option<Self> {
        let at = record["started_at"].as_f64().map(|at| at as i64);
        Self::of(&record["pid"], &record["session_id"], at)
    }
    fn of(pid: &Value, session: &Value, at: Option<i64>) -> Option<Self> {
        let pid = i32::try_from(pid.as_i64()?).ok().filter(|pid| *pid > 0)?;
        let session = session.as_str()?.to_owned();
        Some(Self { pid, session, at })
    }
}

/// Whether one of the processes that run has `session` open: by the registry
/// (`registered`), else by the file beside its log (`beside`).
pub fn open(session: &str, registered: &[Running], beside: Option<&Running>) -> bool {
    registered.iter().any(|running| running.session == session)
        || beside.is_some_and(|running| {
            running.session == session && registered.iter().all(|other| other.pid != running.pid)
        })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn the_registry_goes_over_the_file_beside_the_log() {
        let registered = Running::registered(
            &json!({"schemaVersion":1,"pid":7,"sessionId":"a","startedAt":1797168717987i64,"kind":"tui"}),
        )
        .unwrap();
        assert_eq!(registered.at, Some(1_797_168_717));
        let beside = |pid: i64, session: &str| {
            let file = json!({"schema_version":1,"pid":pid,"session_id":session,"started_at":1797168717.83});
            Running::beside(&file).unwrap()
        };
        assert_eq!(beside(7, "a").at, registered.at);
        let registry = [registered];
        assert!(open("a", &registry, None));
        assert!(!open("b", &registry, None));
        // Process 7 went on from b to a; process 8 registers nothing.
        assert!(!open("b", &registry, Some(&beside(7, "b"))));
        assert!(open("b", &registry, Some(&beside(8, "b"))));
        assert!(open("b", &[], Some(&beside(7, "b"))));
        for broken in [json!({}), json!({"pid":"7","sessionId":"a"}), json!(null)] {
            assert_eq!(Running::registered(&broken), None);
        }
    }
}
