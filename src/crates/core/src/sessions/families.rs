//! A list's families: a session started from another, or a side chat, is
//! listed with the session it came from.
use crate::*;
use agent_hud_agents::sessions::OwnLists;

/// The sessions a list shows: those it `keeps` that are in its `window`,
/// each with its family. One member in the window brings in the others, so
/// a starter is never listed without the sessions it started, nor they
/// without it (owner, 2026-12-03).
pub(super) fn listed<'l>(
    own: &OwnLists,
    ids: &HashSet<(&str, &str)>,
    logs: &[&'l LogHead],
    window: impl Fn(&LogHead) -> bool,
    keeps: impl Fn(&LogHead) -> bool,
) -> Vec<&'l LogHead> {
    let kept = logs.iter().copied().filter(|log| keeps(log));
    let families = kept
        .clone()
        .filter(|log| window(log))
        .map(|log| top(own, ids, log))
        .collect::<HashSet<_>>();
    kept.filter(|log| window(log) || families.contains(&top(own, ids, log)))
        .collect()
}

/// The top of a session's family, by its source and id: the session it comes
/// from (`directory::came_from`), and that one's, and so on up among the
/// sessions listed.
fn top(own: &OwnLists, ids: &HashSet<(&str, &str)>, log: &LogHead) -> (String, String) {
    let above = |(source, id): (&str, &str)| {
        crate::directory::came_from(own, source, id)
            .map(|above| (above.source, above.id))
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
