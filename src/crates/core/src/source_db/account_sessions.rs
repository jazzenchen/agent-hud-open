//! The sessions account readers report (Cursor's, Grok Bot's), written to
//! the ledger like the sessions read from a client's files.
use crate::{
    checkpoints::{self, LogHead},
    metering, AgentHudCore, Log, Usage,
};
use agent_hud_agents::sessions::There;
use serde_json::Value;
use std::{
    collections::{HashMap, HashSet},
    path::{Path, PathBuf},
};

impl AgentHudCore {
    pub(crate) fn ingest_account_sessions(&mut self, records: &[Value]) -> Result<(), String> {
        if records.is_empty() || self.database.is_none() {
            return Ok(());
        }
        let mut logs = HashMap::<PathBuf, Log>::new();
        // Real facts reported beside the tokens (credits, turn-aggregate,
        // live state), by the log contribution they belong to.
        let mut extras = HashMap::<PathBuf, Vec<metering::Extra>>::new();
        let mut superseded = HashSet::<PathBuf>::new();
        let mut mappings = Vec::<(String, String, PathBuf, Option<String>)>::new();
        for row in records {
            let source: &'static str = match row["source"].as_str() {
                Some("cursor") => "cursor",
                Some("grok-bot") => "grok-bot",
                Some("trae-cn") => "trae-cn",
                _ => continue,
            };
            let origin = if source == "trae-cn" {
                Path::new("/account/trae-cn")
            } else {
                Path::new("/account/cursor")
            };
            let Some(id) = row["id"].as_str() else {
                continue;
            };
            if source == "trae-cn" {
                // These four counters are mandatory on a TRAE receipt. An
                // incomplete projection must not replace a booked value with
                // zeros via the defaults used by other account readers.
                if ["input", "output", "read", "write"]
                    .iter()
                    .any(|key| row[*key].as_u64().is_none())
                {
                    continue;
                }
                let native = id.strip_prefix("trae-cn:").unwrap_or("");
                let hex = native.len() == 24
                    && native
                        .bytes()
                        .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b));
                let known = self.hook_events.has_evidence("trae-cn", id)
                    || self.hook_events.has_evidence("trae-cn", native)
                    || self
                        .known_sessions()
                        .contains(&("trae-cn".to_owned(), id.to_owned()));
                if !hex || !known {
                    continue;
                }
            }
            let Some(event_key) = row["key"].as_str() else {
                continue;
            };
            let Some(at) = row["at"].as_i64() else {
                continue;
            };
            let model = row["model"].as_str().unwrap_or("Unknown");
            let usage = Usage {
                input: row["input"].as_u64().unwrap_or(0),
                output: row["output"].as_u64().unwrap_or(0),
                read: row["read"].as_u64().unwrap_or(0),
                write: row["write"].as_u64().unwrap_or(0),
                reasoning: row["reasoning"].as_u64().unwrap_or(0),
            };
            let Some(key) = self.resolve_session_path(source, id, origin, &mut superseded) else {
                continue;
            };
            if !logs.contains_key(&key) {
                let log = if self.logs.contains_key(&key) {
                    self.load_parser(&key)?.0
                } else {
                    let mut log = Log::new(key.clone(), source);
                    log.id = id.to_owned();
                    log
                };
                logs.insert(key.clone(), log);
            }
            let log = logs.get_mut(&key).unwrap();
            if key.to_string_lossy().contains("#hud-session-") && log.origin_path.is_none() {
                log.origin_path = Some(origin.into());
            }
            if let Some(parent) = row["parent"].as_str() {
                log.live.parent_id = Some(parent.to_owned());
                log.live.is_subagent = true;
            }
            // A record that does not say leaves the session's archive state
            // alone (Grok Bot's daily tokens beside its roster's sessions).
            if let Some(archived) = row["archived"].as_bool() {
                log.set_there(There::archived_if(archived));
            }
            log.naming.name(0, row["title"].as_str());
            if let Some(fallback) = row["titleFallback"].as_str() {
                log.naming.fallback(fallback);
            }
            if source == "trae-cn" {
                // An account session is the same HUD hook session: keep the
                // original hook title and project (cwd) beside its metering so
                // it stays visible under its project and hook-backed state.
                let native = id.strip_prefix("trae-cn:").unwrap_or(id);
                let hook = self
                    .hook_events
                    .extra_sessions(chrono::Utc::now().timestamp_millis(), 30, &HashSet::new())
                    .into_iter()
                    .find(|row| {
                        row["source"] == "trae-cn" && (row["id"] == id || row["id"] == native)
                    });
                if let Some(hook) = hook {
                    if let Some(title) = hook["title"].as_str().filter(|t| !t.trim().is_empty()) {
                        log.naming.name(0, Some(title));
                    }
                    if log.cwd.is_none() {
                        log.cwd = hook["cwd"].as_str().map(str::to_owned);
                    }
                }
            }
            log.observed = true;
            log.clock(at);
            let clean_model = model.split('#').next().unwrap_or(model).to_owned();
            if clean_model != "Unknown" || log.model == "Unknown" {
                log.model = clean_model;
            }
            log.count_source(event_key.to_owned(), model, at, usage, false);
            let credits = row["credits"]
                .as_f64()
                .filter(|value| value.is_finite() && *value >= 0.0);
            let aggregate = row["aggregate"].as_bool().unwrap_or(false);
            if credits.is_some() || aggregate {
                extras
                    .entry(key.clone())
                    .or_default()
                    .push(metering::Extra {
                        key: metering::event_key(event_key),
                        credits,
                        aggregate,
                        state: row["state"].as_str().unwrap_or("").to_owned(),
                    });
            }
            mappings.push((
                source.to_owned(),
                id.to_owned(),
                key,
                log.live.parent_id.clone(),
            ));
        }
        if logs.is_empty() {
            return Ok(());
        }
        let mut encoded = Vec::new();
        for (_, log) in logs {
            let head = LogHead::from_log(&log);
            let payload = serde_json::to_string(&log)
                .map_err(|_| "Could not encode an account session checkpoint")?;
            let bytes = payload.len();
            encoded.push((log, head, payload, bytes));
        }
        let now_ms = self.next_timestamp_ms();
        let db = self
            .database
            .as_mut()
            .ok_or("Usage ledger is unavailable")?;
        let transaction = db
            .transaction()
            .map_err(|_| "Could not begin account session ingestion")?;
        for (log, head, payload, _) in &encoded {
            let log_path = log.path.to_string_lossy();
            metering::write(
                &transaction,
                &log_path,
                &log.source,
                &log.meter_events.values().cloned().collect::<Vec<_>>(),
            )
            .map_err(|_| "Could not write account usage ledger")?;
            if let Some(extra) = extras.get(&log.path) {
                metering::write_extras(&transaction, &log_path, extra)
                    .map_err(|_| "Could not write account usage credits")?;
            }
            if log.source == "trae-cn" {
                // Each fetched turn is one prompt mark so the session detail
                // draws per-turn bars; replay ignores marks already recorded.
                let marks = log
                    .meter_events
                    .values()
                    .map(|event| metering::Mark {
                        at: event.at,
                        kind: agent_hud_agents::transcript::metering::MarkKind::Prompt,
                    })
                    .collect::<Vec<_>>();
                metering::write_marks(&transaction, log_path.as_ref(), &marks)
                    .map_err(|_| "Could not write account turn marks")?;
            }
            let head =
                serde_json::to_string(head).map_err(|_| "Could not encode account session head")?;
            checkpoints::upsert_log(&transaction, log_path.as_ref(), payload, &head, now_ms)
                .map_err(|_| "Could not write account session checkpoint")?;
        }
        for (source, session_id, canonical_path, parent_id) in &mappings {
            checkpoints::upsert_session_mapping(
                &transaction,
                source,
                session_id,
                canonical_path.to_string_lossy().as_ref(),
                parent_id.as_deref(),
                now_ms,
            )
            .map_err(|_| "Could not write account session mapping")?;
        }
        transaction
            .commit()
            .map_err(|_| "Could not commit account sessions")?;
        for (mut log, _, _, bytes) in encoded {
            log.meter_events.clear();
            self.parser_cache.insert(log, bytes);
        }
        self.sync_from_database()?;
        self.usage_projection = None;
        self.meters.view = None;
        Ok(())
    }
}
