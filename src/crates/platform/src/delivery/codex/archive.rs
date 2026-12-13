//! Archiving a Codex thread in Codex itself, and restoring it: through a
//! short-lived app-server (`thread/archive`, `thread/unarchive`), one for all
//! the threads asked about. Codex turns down a thread a program has open, so
//! one whose writer lock is held is not asked about now.
use super::super::driver::Came;
use super::*;

pub(super) fn pass(
    route: &QueueRoute,
    data: &Path,
    threads: &[String],
    archived: bool,
    timeout: Duration,
) -> Vec<Came> {
    let free = |thread: &String| valid_uuid(thread) && !(archived && thread_open(data, thread));
    let waiting = threads
        .iter()
        .map(|thread| match valid_uuid(thread) {
            true if free(thread) => Came::NO_ANSWER,
            true => Came::IN_USE,
            false => Came::REFUSED,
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
        let mut came = waiting.clone();
        for (thread, came) in threads.iter().zip(&mut came) {
            if !free(thread) {
                continue;
            }
            match ask(&mut server, data, thread, archived) {
                Asked::Came(answer) => *came = answer,
                Asked::TooOld => {
                    server.finish();
                    too_old = true;
                    continue 'programs;
                }
                Asked::Lost => break,
            }
        }
        server.finish();
        return came;
    }
    match too_old {
        // No Codex here knows how.
        true => vec![Came::REFUSED; threads.len()],
        false => waiting,
    }
}

enum Asked {
    Came(Came),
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
        Ok(_) => Asked::Came(Came::Done),
        Err(Failure::Rejected(reason)) => {
            let unknown = reason.contains("unknown variant") || reason.contains("not support");
            if unknown && reason.contains(method) {
                return Asked::TooOld;
            }
            Asked::Came(refusal(&reason, archived, thread_archived(data, thread)))
        }
        Err(_) => Asked::Lost,
    }
}

/// What Codex's `reason` for turning it down means, where the thread stands
/// as `there` (archived) now.
fn refusal(reason: &str, archived: bool, there: bool) -> Came {
    if reason.contains("active writer") {
        Came::IN_USE
    } else if archived == there {
        // Codex finds no thread to move: it is where it should be.
        Came::Done
    } else {
        Came::REFUSED
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn codex_refusals_read_as_what_to_do_next() {
        let held = "thread 01a already has an active writer";
        assert_eq!(refusal(held, true, false), Came::IN_USE);
        let missing = "no rollout found for thread id 01a";
        assert_eq!(refusal(missing, true, true), Came::Done);
        assert_eq!(refusal(missing, true, false), Came::REFUSED);
        let restored = "no archived rollout found for thread id 01a";
        assert_eq!(refusal(restored, false, false), Came::Done);
    }
}
