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
/// `startedBy`), or started from through Agent HUD (`starters`, which may be
/// another client's), and that one's, and so on up among the sessions listed.
fn top(
    desktop: &ClaudeDesktopIndex,
    ids: &HashSet<(&str, &str)>,
    log: &LogHead,
) -> (String, String) {
    let above = |(source, id): (&str, &str)| -> Option<(String, String)> {
        let desktop = (source == "claude")
            .then(|| {
                desktop
                    .side_chats
                    .get(id)
                    .or_else(|| desktop.started_by.get(id))
            })
            .flatten()
            .map(|above| (source.to_owned(), above.clone()));
        desktop
            .or_else(|| crate::starters::of(source, id))
            .filter(|(source, above)| ids.contains(&(source.as_str(), above.as_str())))
    };
    let mut top = (log.source.clone(), log.id.clone());
    let mut seen = HashSet::from([top.clone()]);
    while let Some(next) = above((&top.0, &top.1)) {
        if !seen.insert(next.clone()) {
            break;
        }
        top = next;
    }
    top
}
