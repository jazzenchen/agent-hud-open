//! Checks of a sending call's arguments that need no client.
use super::*;
use deliver::Prepared;
use exchanges::reason;

/// A reply and a target that name different sessions: the caller has two
/// answers to where this goes. Sending it to `to` and filing it as a reply
/// to the other party's message was the wrong one, silently.
pub(crate) fn conflicting(
    named: Option<&str>,
    replied: Option<&Message>,
    (host, extras): (&Host<'_>, &[Value]),
    language: Language,
) -> Option<Prepared> {
    let (target, parent) = (named?, replied?);
    let found = find_any(host.snapshot, extras, target)?;
    let found_id = found["id"].as_str().unwrap_or(target);
    let found_client = found["source"].as_str().unwrap_or_default();
    let from = (parent.from.client.as_str(), parent.from.session_id.as_str());
    if same_identity((found_client, found_id), from) {
        return None;
    }
    let why = words::conflicting_targets(language, found_id, &parent.from.session_id);
    Some(refused_as(reason::INVALID, &why).into())
}
