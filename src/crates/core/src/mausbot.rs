//! MausBot's authorized session list and native turn ledger.
use crate::{iso, metering, session_usage, AgentHudCore};
pub use agent_hud_agents::Usage;
use serde_json::{json, Value};
use std::{collections::HashMap, sync::Arc};

pub use agent_hud_agents::mausbot::{Turn, ID as SOURCE};
pub(crate) const PRICE_PREFIX: &str = "mausbot-model:";

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Data {
    pub enabled: bool,
    pub detected: bool,
    pub sessions: Vec<Value>,
    pub turns: Option<Arc<[Turn]>>,
}

#[derive(Default)]
struct Totals {
    tokens: Usage,
    priced: Option<f64>,
    unpriced: u64,
    count: usize,
}

impl Totals {
    fn add(&mut self, turn: &Turn) {
        self.tokens.add(turn.tokens);
        self.count += 1;
        if let Some(cost) = turn.cost {
            *self.priced.get_or_insert(0.0) += cost;
        } else {
            self.unpriced += turn.tokens.total();
        }
    }

    fn cost(&self) -> Option<f64> {
        self.priced.filter(|_| self.unpriced == 0)
    }
}

/// The HUD's rolling recent-usage row, from the ledger's time-ordered turns.
pub fn recent(turns: &[Turn], now: i64) -> Option<Value> {
    let start = turns.partition_point(|turn| turn.ended <= now - metering::RECENT_MS);
    let mut totals = Totals::default();
    for turn in turns[start..].iter().take_while(|turn| turn.ended <= now) {
        totals.add(turn);
    }
    let tokens = totals.tokens.total();
    (tokens > 0).then(|| {
        metering::Recent {
            tokens,
            costs: totals
                .priced
                .into_iter()
                .map(|usd| ("USD".into(), (usd * 1e12).round() as i128))
                .collect(),
            unpriced_tokens: totals.unpriced,
        }
        .json()
    })
}

impl Data {
    pub fn apply_usage(&mut self) {
        let Some(turns) = &self.turns else { return };
        let mut by_session = HashMap::<&str, Totals>::new();
        for turn in turns.iter() {
            by_session.entry(&turn.session).or_default().add(turn);
        }
        for row in &mut self.sessions {
            let Some(total) = row["id"].as_str().and_then(|id| by_session.get(id)) else {
                continue;
            };
            row["usage"] = total.tokens.json();
            row["tokens"] = json!(total.tokens.total());
            row["turnCount"] = json!(total.count);
            row["cost"] = json!(total.cost());
            row["pricedCost"] = json!(total.priced);
            row["unpricedTokens"] = json!(total.unpriced);
            row["usageStatus"] = json!("available");
        }
    }

    pub(crate) fn session(&self, id: &str) -> Option<&Value> {
        self.sessions.iter().find(|session| session["id"] == id)
    }

    pub(crate) fn detail(&self, id: &str, selected: Option<&str>) -> Option<Value> {
        let session = self.session(id)?;
        let mut total = Totals::default();
        let mut entries = Vec::new();
        for turn in self
            .turns
            .iter()
            .flat_map(|turns| turns.iter())
            .filter(|turn| turn.session == id)
        {
            total.add(turn);
            let mut entry =
                session_usage::json::entry(turn.id.clone(), total.count, turn.started, turn.tokens);
            entry["end"] = iso(turn.ended);
            entry["context"] = json!(turn.context);
            entry["listCost"] = json!(turn.cost);
            entries.push(entry);
        }
        let turn = selected.and_then(|id| entries.iter().find(|entry| entry["id"] == id));
        Some(json!({
            "session": session, "usage": total.tokens.json(), "turns": entries,
            "turnsBy": "prompt", "turnCount": total.count, "selectedTurn": turn,
            "calls": [], "parent": null, "children": [],
        }))
    }
}

impl AgentHudCore {
    pub fn set_mausbot(&mut self, data: Data) {
        if self.mausbot != data {
            self.sessions_revision = self.sessions_revision.wrapping_add(1);
            self.statistics.revision = self.statistics.revision.wrapping_add(1);
            self.mausbot = data;
            self.render.last = None;
        }
    }
}
