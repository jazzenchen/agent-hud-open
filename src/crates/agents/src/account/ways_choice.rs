//! The person's choice of engine for a provider's quota (`brand::Choice`),
//! as the setting `quotaSource` holds it, and what earlier builds saved.
use super::{one, told, Host, Provider, QuotaReading, Reading, Unread, Way};
use crate::l10n::tr;
use serde_json::{json, Value};

/// What the person chose for a provider's quota.
#[derive(Clone, Copy)]
pub enum Chosen {
    /// The provider's own order.
    Smart,
    /// One engine's ways alone, in the provider's order.
    Engine(crate::brand::Kind),
    /// One way alone, as an earlier build saved it.
    Way(&'static Way),
}

/// The engines a provider's quota can be read through alone, in the order
/// its brand lists its engines: smart first, then each; none where its
/// ways reach fewer than two engines.
pub fn engine_choices(provider: &Provider) -> Vec<crate::brand::Choice> {
    use crate::brand::{Choice, Kind};
    let order: Vec<Kind> = crate::brand::ALL
        .iter()
        .find(|brand| brand.quota.contains(&provider.id))
        .map(|brand| brand.engines.iter().map(|engine| engine.kind).collect())
        .unwrap_or_default();
    let mut kinds: Vec<Kind> = Vec::new();
    for kind in order
        .into_iter()
        .chain([Kind::Desktop, Kind::Ide, Kind::Cli])
    {
        let read = provider.ways.iter().any(|way| way.engines.contains(&kind));
        if read && !kinds.contains(&kind) {
            kinds.push(kind);
        }
    }
    if kinds.len() < 2 {
        return vec![];
    }
    std::iter::once(Choice::Smart)
        .chain(kinds.into_iter().map(Choice::only))
        .collect()
}

/// What `saved` (the setting's value for `provider`) chooses: an engine it
/// offers, a way of its own, else its own order.
pub fn chosen_of(saved: Option<&str>, provider: &Provider) -> Chosen {
    use crate::brand::Choice;
    let Some(saved) = saved else {
        return Chosen::Smart;
    };
    let engine = Choice::from_id(saved).filter(|choice| engine_choices(provider).contains(choice));
    match (engine.and_then(Choice::kind), provider.way(saved)) {
        (Some(kind), _) => Chosen::Engine(kind),
        (None, Some(way)) => Chosen::Way(way),
        (None, None) => Chosen::Smart,
    }
}

/// A strictly local, explicitly selected record may be read when the
/// legacy quota level is Off. Never grant this to automatic discovery.
pub fn local_only(provider: &Provider, saved: Option<&str>) -> bool {
    matches!(chosen_of(saved, provider), Chosen::Way(way)
        if way.level == QuotaReading::Off && way.kind == super::Kind::ClientRecord)
}

/// What is kept of the choice for `provider` in `setting`: an engine's or a
/// way's id; none for its own order.
pub fn kept(setting: &Value, provider: &Provider) -> Option<String> {
    match chosen_of(setting[provider.id].as_str(), provider) {
        Chosen::Smart => None,
        Chosen::Engine(kind) => Some(crate::brand::Choice::only(kind).id().to_owned()),
        Chosen::Way(way) => Some(way.id.to_owned()),
    }
}

/// The setting with each way an earlier build saved turned into the engine
/// it reads for, where the provider offers that choice and the way is all
/// that engine reads by; any other way (Pi's sign-in for Codex, one of two
/// ways of an engine) stays as it was, so it reads as before.
pub fn migrate(setting: &Value, providers: &[&Provider]) -> Value {
    let mut next = setting.clone();
    let Some(saved) = next.as_object_mut() else {
        return next;
    };
    for provider in providers {
        let Some(Chosen::Way(way)) = saved
            .get(provider.id)
            .and_then(Value::as_str)
            .map(|id| chosen_of(Some(id), provider))
        else {
            continue;
        };
        // The first engine it reads for, in the order the choices are
        // offered: where it reads for two (Antigravity's language server,
        // for its app and its IDE), both read the same.
        // Only where that way is all the engine reads by: an engine with
        // more ways would read otherwise than the way the person chose
        // (Antigravity's command line: its status line besides `/usage`).
        let alone = |kind: crate::brand::Kind| {
            let reads = |other: &&&Way| other.engines.contains(&kind);
            provider.ways.iter().filter(reads).count() == 1
        };
        let first = engine_choices(provider).into_iter().find(|choice| {
            choice
                .kind()
                .is_some_and(|kind| way.engines.contains(&kind) && alone(kind))
        });
        if let Some(choice) = first {
            saved.insert(provider.id.to_owned(), json!(choice.id()));
        }
    }
    next
}

/// Why nothing was read where one engine alone is chosen: the choice named,
/// then why.
pub(super) fn naming_the_choice(kind: crate::brand::Kind, unread: Unread) -> Unread {
    use crate::brand::Kind::*;
    let why = unread.reason().to_owned();
    let said = match kind {
        Desktop => tr!(
            "Only the desktop app is chosen for this quota in Settings, and it read nothing: {{why}}",
            why = why
        ),
        Ide => tr!(
            "Only the IDE is chosen for this quota in Settings, and it read nothing: {{why}}",
            why = why
        ),
        Cli => tr!(
            "Only the command line is chosen for this quota in Settings, and it read nothing: {{why}}",
            why = why
        ),
    };
    match unread {
        Unread::SignedOut(_) => Unread::SignedOut(said),
        Unread::Transient { retry_after, .. } => Unread::Transient {
            reason: said,
            retry_after,
        },
        Unread::Failed(_) => Unread::Failed(said),
    }
}

/// The reading of the ways chosen alone, `group`, tried in order: the first
/// that reads is shown. If all fail, keep the first failure. Never probe
/// sources outside the choice, even for diagnostics.
pub(super) fn read_chosen(
    facts: &'static Provider,
    host: &dyn Host,
    level: QuotaReading,
    group: &[&'static Way],
) -> Result<Reading, Unread> {
    // A reading that failed and brings what the agent last recorded
    // (`Reading::failure`) is unread all the same.
    let state = |way: &Way, result: &Result<Reading, Unread>| match result {
        Ok(reading) => match &reading.failure {
            Some(unread) => told(way, "unread", Some(unread), None),
            None => told(way, "read", None, Some(reading)),
        },
        Err(_) if !level.allows(way.level) => told(way, "notAllowed", None, None),
        Err(unread) => told(way, "unread", Some(unread), None),
    };
    let in_group = |way: &Way| group.iter().any(|one| one.id == way.id);
    let others = facts.ways.iter().copied().filter(|other| !in_group(other));
    let not_asked = |way: &Way| told(way, "notAsked", None, None);
    let mut tried = Vec::new();
    let mut failed: Option<Reading> = None;
    for (index, way) in group.iter().copied().enumerate() {
        let result = one(way, host, level);
        tried.push(state(way, &result));
        match result {
            Ok(mut reading) if reading.failure.is_none() => {
                let rest = group[index + 1..].iter().copied().chain(others);
                tried.extend(rest.map(not_asked));
                reading.tried = tried;
                return Ok(reading);
            }
            Ok(reading) => {
                failed.get_or_insert(reading);
            }
            Err(unread) => {
                failed.get_or_insert_with(|| {
                    let mut reading = Reading::empty(facts.id);
                    reading.failure = Some(unread);
                    reading
                });
            }
        }
    }
    let mut reading = failed.unwrap_or_else(|| {
        let mut reading = Reading::empty(facts.id);
        reading.failure = Some(Unread::Failed("Nothing reads this quota this way.".into()));
        reading
    });
    tried.extend(others.map(not_asked));
    reading.tried = tried;
    Ok(reading)
}
