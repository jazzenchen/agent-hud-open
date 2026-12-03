//! A list's families: a session started from another, or a side chat, is
//! listed with the session it came from.
use crate::*;
use agent_hud_agents::claude::transcript::ClaudeDesktopIndex;

/// The sessions a list shows: those it `keeps` that are in its `window`,
/// each with its family. One member in the window brings in the others, so
/// a starter is never listed without the sessions it started, nor they
/// without it (owner, 2026-12-03).
pub(super) fn listed<'l>(
    desktop: &ClaudeDesktopIndex,
    ids: &HashSet<(&str, &str)>,
    logs: &[&'l LogHead],
    window: impl Fn(&LogHead) -> bool,
    keeps: impl Fn(&LogHead) -> bool,
) -> Vec<&'l LogHead> {
    let kept = logs.iter().copied().filter(|log| keeps(log));
    let families = kept
        .clone()
        .filter(|log| window(log))
        .map(|log| top(desktop, ids, log))
        .collect::<HashSet<_>>();
    kept.filter(|log| window(log) || families.contains(&top(desktop, ids, log)))
        .collect()
}

/// The top of a session's family, by its source and id: the session it is a
/// side chat of or was started from in the desktop app (`sideChatOf`,
/// `startedBy`), and that one's, and so on up among the sessions listed.
fn top<'a>(
    desktop: &'a ClaudeDesktopIndex,
    ids: &HashSet<(&str, &str)>,
    log: &'a LogHead,
) -> (&'a str, &'a str) {
    let source = log.source.as_str();
    let above = |id: &str| {
        (source == "claude")
            .then(|| {
                desktop
                    .side_chats
                    .get(id)
                    .or_else(|| desktop.started_by.get(id))
            })
            .flatten()
            .map(String::as_str)
            .filter(|above| ids.contains(&(source, *above)))
    };
    let mut top = log.id.as_str();
    let mut seen = HashSet::from([top]);
    while let Some(next) = above(top) {
        if !seen.insert(next) {
            break;
        }
        top = next;
    }
    (source, top)
}
