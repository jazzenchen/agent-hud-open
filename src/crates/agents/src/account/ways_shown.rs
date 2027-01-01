//! What Settings shows of the ways a provider's quota is read.
use super::{origin, AUTO};
use crate::account::{Provider, QuotaReading};
use serde_json::{json, Value};

/// What Settings shows of a provider's ways: the choice, and each way with
/// what it is, whether the level allows it and what the last reading said
/// of it (`tried`). None for a provider read one way only.
pub fn status(
    facts: &Provider,
    level: QuotaReading,
    choice: Option<&str>,
    tried: &[Value],
) -> Option<Value> {
    if facts.ways.is_empty() {
        return None;
    }
    let chosen = super::chosen_of(choice, facts);
    let engine_choices = super::engine_choices(facts);
    let engine_choice = match chosen {
        super::Chosen::Engine(kind) => crate::brand::Choice::only(kind),
        _ => crate::brand::Choice::Smart,
    };
    let choice = match chosen {
        super::Chosen::Way(way) => way.id,
        super::Chosen::Engine(kind) => crate::brand::Choice::only(kind).id(),
        super::Chosen::Smart => AUTO,
    };
    let ways: Vec<Value> = facts
        .ways
        .iter()
        .copied()
        .map(|way| {
            let mut row = origin(way);
            row["level"] = json!(way.level.as_str());
            row["allowed"] = json!(
                (level != QuotaReading::Off && level.allows(way.level))
                    || (choice == way.id && super::local_only(facts, Some(choice)))
            );
            row["engines"] = json!(way.engines);
            let said = tried.iter().find(|row| row["id"] == way.id);
            for key in ["state", "failure", "reason", "accounts", "windows"] {
                row[key] = said.map_or(Value::Null, |said| said[key].clone());
            }
            row
        })
        .collect();
    let choices: Vec<&str> = std::iter::once(AUTO)
        .chain(facts.ways.iter().map(|way| way.id))
        .collect();
    Some(json!({
        "choice": choice,
        "choices": choices,
        // The choice by engine (`brand::Choice`), as on the brand's Messages
        // page: none offered where its ways reach fewer than two engines.
        "engineChoices": engine_choices,
        "engineChoice": engine_choice,
        "ways": ways,
    }))
}
