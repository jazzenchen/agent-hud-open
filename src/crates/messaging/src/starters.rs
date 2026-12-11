//! Which session started which through `start_session`, read from the
//! journal's starts and kept beside it for a month counted back from the
//! latest start: longer than the journal keeps the starts themselves, so a
//! session stays listed under its starter. The lists read them from
//! `agent_hud_core::starters`.
use super::journal::{Kind, Message};
use agent_hud_core::naming::surfaces::AGENT_HUD;
use agent_hud_core::starters::Key;
use agent_hud_platform::delivery;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::PathBuf;

const KEPT_MS: i64 = 30 * 86_400_000;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Row {
    source: String,
    id: String,
    starter_source: String,
    starter: String,
    started_at_ms: i64,
}

#[derive(Default, Serialize, Deserialize)]
struct File {
    rows: Vec<Row>,
}

pub(crate) struct Starters {
    path: PathBuf,
    rows: BTreeMap<Key, Row>,
}

impl Starters {
    /// The starters kept at `path`, told to the lists at once.
    pub(crate) fn load(path: PathBuf) -> Self {
        let rows = std::fs::read(&path)
            .ok()
            .and_then(|bytes| serde_json::from_slice::<File>(&bytes).ok())
            .unwrap_or_default()
            .rows
            .into_iter()
            .map(|row| ((row.source.clone(), row.id.clone()), row))
            .collect();
        let starters = Self { path, rows };
        starters.tell();
        starters
    }

    /// Adds the sessions `messages` started, forgets those started over a
    /// month before the latest start, and tells the lists when anything
    /// changed.
    pub(crate) fn note(&mut self, messages: &[Message]) {
        let mut rows = self.rows.clone();
        for message in messages {
            let Some(row) = started(message) else {
                continue;
            };
            rows.insert((row.source.clone(), row.id.clone()), row);
        }
        let latest = rows
            .values()
            .map(|row| row.started_at_ms)
            .max()
            .unwrap_or(0);
        rows.retain(|_, row| row.started_at_ms >= latest - KEPT_MS);
        if rows != self.rows {
            self.rows = rows;
            let _ = delivery::atomic_json(
                &self.path,
                &File {
                    rows: self.rows.values().cloned().collect(),
                },
            );
            self.tell();
        }
    }

    fn tell(&self) {
        agent_hud_core::starters::set(
            self.rows
                .iter()
                .map(|(key, row)| {
                    (
                        key.clone(),
                        (row.starter_source.clone(), row.starter.clone()),
                    )
                })
                .collect(),
        );
    }
}

/// The session `message` started and the session that asked, once its
/// client named the new one. A start the person made from Agent HUD itself
/// has no session above it.
fn started(message: &Message) -> Option<Row> {
    let named = |id: &str| !id.is_empty();
    (message.kind == Kind::Start
        && !message.never_went()
        && named(&message.to.session_id)
        && named(&message.from.session_id)
        && message.from.client != AGENT_HUD
        && (&message.from.client, &message.from.session_id)
            != (&message.to.client, &message.to.session_id))
        .then(|| Row {
            source: message.to.client.clone(),
            id: message.to.session_id.clone(),
            starter_source: message.from.client.clone(),
            starter: message.from.session_id.clone(),
            started_at_ms: message.sent_at_ms,
        })
}
