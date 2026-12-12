//! Archiving a Codex thread in Codex itself, and restoring it: through a
//! short-lived app-server (`thread/archive`, `thread/unarchive`), one for all
//! the threads asked about. Codex turns down a thread a program has open, so
//! one whose writer lock is held is not asked about now.
use super::*;

pub(super) fn pass(
    route: &QueueRoute,
    data: &Path,
    threads: &[String],
    archived: bool,
    timeout: Duration,
) -> Vec<Passed> {
    let free = |thread: &String| valid_uuid(thread) && !(archived && thread_open(data, thread));
    let waiting = threads
        .iter()
        .map(|thread| match valid_uuid(thread) {
            true if free(thread) => Passed::Later,
            true => Passed::InUse,
            false => Passed::Refused,
        })
        .collect::<Vec<_>>();
    if !threads.iter().any(free) {
        return waiting;
    }
    let mut too_old = false;
    'programs: for program in route.programs() {
        let Ok(mut server) =
            process::StdioServer::open(&program, data, &route.environment, timeout)
        else {
            continue;
        };
        let mut passed = waiting.clone();
        for (thread, passed) in threads.iter().zip(&mut passed) {
            if !free(thread) {
                continue;
            }
            match ask(&mut server, data, thread, archived) {
                Asked::Passed(answer) => *passed = answer,
                Asked::TooOld => {
                    server.finish();
                    too_old = true;
                    continue 'programs;
                }
                Asked::Lost => break,
            }
        }
        server.finish();
        return passed;
    }
    match too_old {
        // No Codex here knows how.
        true => vec![Passed::Refused; threads.len()],
        false => waiting,
    }
}

enum Asked {
    Passed(Passed),
    /// This Codex has no such request.
    TooOld,
    /// The server stopped answering.
    Lost,
}

fn ask(server: &mut process::StdioServer, data: &Path, thread: &str, archived: bool) -> Asked {
    let method = match archived {
        true => "thread/archive",
        false => "thread/unarchive",
    };
    let params = serde_json::json!({"threadId":thread});
    match server.request(method, params) {
        Ok(_) => Asked::Passed(Passed::Done),
        Err(Failure::Rejected(reason)) => {
            let unknown = reason.contains("unknown variant") || reason.contains("not support");
            if unknown && reason.contains(method) {
                return Asked::TooOld;
            }
            Asked::Passed(refusal(&reason, archived, thread_archived(data, thread)))
        }
        Err(_) => Asked::Lost,
    }
}

/// What Codex's `reason` for turning it down means, where the thread stands
/// as `there` (archived) now.
fn refusal(reason: &str, archived: bool, there: bool) -> Passed {
    if reason.contains("active writer") {
        Passed::InUse
    } else if archived == there {
        // Codex finds no thread to move: it is where it should be.
        Passed::Done
    } else {
        Passed::Refused
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn codex_refusals_read_as_what_to_do_next() {
        let held = "thread 01a already has an active writer";
        assert_eq!(refusal(held, true, false), Passed::InUse);
        let missing = "no rollout found for thread id 01a";
        assert_eq!(refusal(missing, true, true), Passed::Done);
        assert_eq!(refusal(missing, true, false), Passed::Refused);
        let restored = "no archived rollout found for thread id 01a";
        assert_eq!(refusal(restored, false, false), Passed::Done);
    }
}
