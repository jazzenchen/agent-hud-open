//! Wall time across launches, recorded only at run boundaries.
use super::*;

#[derive(Default, serde::Serialize, serde::Deserialize)]
pub(crate) struct Timing {
    pub started: Option<i64>,
    pub last_ms: Option<i64>,
}

impl Timing {
    pub fn load(db: &Connection) -> Self {
        db.query_row(
            "SELECT value FROM ingestion_meta WHERE key='index_timing'",
            [],
            |r| r.get::<_, String>(0),
        )
        .ok()
        .and_then(|raw| serde_json::from_str(&raw).ok())
        .unwrap_or_default()
    }

    pub fn save(&self, db: &Connection) -> rusqlite::Result<()> {
        db.execute(
            "INSERT INTO ingestion_meta(key,value) VALUES('index_timing',?1)
            ON CONFLICT(key) DO UPDATE SET value=excluded.value",
            [json!(self).to_string()],
        )?;
        Ok(())
    }
}

impl AgentHudCore {
    pub(crate) fn prepare_timing(&mut self) {
        let Some(db) = self.database.as_ref() else {
            return;
        };
        let timing = self.reads.timing.get_or_insert_with(|| Timing::load(db));
        if self.indexing_run.is_some() && timing.started.is_none() {
            // A manual run begun before timing was saved: use its first
            // committed checkpoint, never the timestamp of a previous run.
            timing.started = manual_cutoff(db)
                .and_then(|cutoff| {
                    db.query_row(
                        "SELECT min(updated_at_ms) FROM ingestion_logs WHERE updated_at_ms>?1",
                        [cutoff],
                        |row| row.get::<_, Option<i64>>(0),
                    )
                    .ok()
                    .flatten()
                })
                .or_else(|| Some(Utc::now().timestamp_millis()));
            if let Err(e) = timing.save(db) {
                eprintln!("Index timing: {e}");
            }
        }
    }

    pub(crate) fn recent_index_read(&self) -> Option<Value> {
        self.indexing_run?;
        let path = self.reads.recent_input.as_ref()?;
        let log = self.logs.get(path)?;
        let source = &log.source;
        let agent = agent_hud_agents::ALL
            .iter()
            .find(|a| a.id == source)
            .map_or(source.as_str(), |a| a.name);
        let title = (!log.live.is_internal && !log.id.is_empty()).then(|| {
            let title = self
                .usage_projection
                .as_ref()
                .and_then(|p| p.titles.get(&log.id))
                .unwrap_or(&log.title);
            let label = if title.trim().is_empty() {
                &log.id
            } else {
                title
            };
            label
                .lines()
                .next()
                .unwrap_or_default()
                .chars()
                .take(80)
                .collect::<String>()
        });
        Some(json!({"agent":agent,"title":title}))
    }
}
