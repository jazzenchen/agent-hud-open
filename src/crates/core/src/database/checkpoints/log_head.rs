//! A log's persisted presentation head: what the session list shows of it without reading the log.
use crate::{database::metering, LiveLog, Log, TimelineBucket, Usage};
use agent_hud_agents::sessions::There;
use chrono::{DateTime, Utc};
use rusqlite::Connection;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{
    collections::{BTreeMap, HashMap},
    hash::{Hash, Hasher},
    path::PathBuf,
    time::SystemTime,
};

#[derive(Clone, Default, Deserialize)]
struct OldTurn {
    timestamp: Option<String>,
    #[serde(default)]
    input: u64,
    #[serde(default)]
    output: u64,
    #[serde(default)]
    cache: u64,
}

/// A catalog date survives restart. A price that depended on a custom
/// subscription route is valid only in this run. As an untagged unit it
/// serializes as null, which earlier checkpoints also read as unpriced.
#[derive(Clone, Serialize, Deserialize)]
#[serde(untagged)]
pub(crate) enum PriceStamp {
    Catalog(String),
    ThisRun,
}

#[derive(Clone, Serialize, Deserialize)]
pub(crate) struct LogHead {
    pub path: PathBuf,
    #[serde(default)]
    pub origin_path: Option<PathBuf>,
    pub source: String,
    pub id: String,
    pub title: String,
    pub model: String,
    pub cwd: Option<String>,
    /// The client that drives the session (`Log::client`).
    #[serde(default)]
    pub client: Option<String>,
    /// The session's first and latest prompts (`Log::prompts`).
    #[serde(default)]
    pub prompts: crate::naming::surfaces::PromptStamps,
    /// When its latest prompts came (`Log::prompted`).
    #[serde(default)]
    pub prompted: agent_hud_agents::acp::standing::Prompted,
    pub updated: String,
    pub usage: Usage,
    /// The database reader reached its end at least once in this generation.
    /// Later pages follow live writes, even when a writer never goes quiet.
    #[serde(default)]
    pub has_watermark: bool,
    pub offset: u64,
    pub length: u64,
    pub modified: Option<SystemTime>,
    #[serde(default)]
    pub titles: HashMap<String, String>,
    #[serde(default)]
    pub observed: bool,
    #[serde(default)]
    pub parser_version: u32,
    #[serde(default)]
    pub reader_version: u16,
    #[serde(default)]
    pub live: LiveLog,
    #[serde(default)]
    pub waiting_for_more: bool,
    #[serde(default)]
    pub decoded_complete: bool,
    /// Missing source files retain their counted usage, but leave the session list.
    #[serde(default)]
    pub gone: bool,
    /// What the log itself says of whether its client still lists it
    /// (`Log::there`); the client's own list may say more (`directory`).
    #[serde(default)]
    pub archived: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub archived_at: Option<i64>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub deleted: bool,
    #[serde(default)]
    pub meter_target_at: Option<i64>,
    #[serde(default)]
    pub buckets: BTreeMap<i64, TimelineBucket>,
    /// What the log's calls would cost at API list prices
    /// (`metering::list_cost`); None when unknown or not yet priced.
    #[serde(default)]
    pub costs: Option<metering::ListCost>,
    /// Catalog snapshot used for this estimate. Cleared when usage or
    /// pricing settings change. Older heads have no snapshot.
    #[serde(default)]
    pub priced_on: Option<PriceStamp>,
    /// How heads kept their cost before `costs` did, in pico US dollars, with
    /// yuan among the unpriced: read once (`take_old_costs`).
    #[serde(default, rename = "list_cost", skip_serializing)]
    old_list_cost: Option<i128>,
    #[serde(default, rename = "priced_cost", skip_serializing)]
    old_priced_cost: Option<i128>,
    #[serde(default, rename = "unpriced_tokens", skip_serializing)]
    old_unpriced_tokens: Option<u64>,
    /// A DeepSeek log's cost at the account's own prices, in pico units of
    /// US dollars and of yuan (`metering::account_cost`).
    #[serde(default)]
    pub account_cost: Option<[Option<i128>; 2]>,
    // Unknown JSON fields (especially messages) are skipped by serde rather than
    // materialized as Value. Old UI turns are discarded after deriving buckets.
    #[serde(default, rename = "turns", skip_serializing)]
    old_turns: Vec<OldTurn>,
    #[serde(skip)]
    pub updated_at: Option<i64>,
    #[serde(skip)]
    pub fact_hash: u64,
}

impl LogHead {
    pub fn from_log(log: &Log) -> Self {
        let mut head = Self {
            path: log.path.clone(),
            origin_path: log.origin_path.clone(),
            source: log.source.clone(),
            id: log.id.clone(),
            title: log.title(),
            model: log.model.clone(),
            cwd: log.cwd.clone(),
            client: log.client.clone(),
            prompts: log.prompts.clone(),
            prompted: log.prompted,
            updated: log.updated.clone(),
            usage: log.usage,
            has_watermark: !log.source_state["watermark"].is_null(),
            offset: log.offset,
            length: log.length,
            modified: log.modified,
            titles: log.titles.clone(),
            observed: log.observed,
            parser_version: log.parser_version,
            reader_version: log.reader_version,
            live: log.live.head(),
            waiting_for_more: log.waiting_for_more,
            decoded_complete: log.decoded_complete,
            gone: false,
            archived: log.archived,
            archived_at: log.archived_at,
            deleted: log.deleted,
            meter_target_at: log.meter_target_at,
            buckets: log.buckets.clone(),
            costs: None,
            priced_on: None,
            old_list_cost: None,
            old_priced_cost: None,
            old_unpriced_tokens: None,
            account_cost: None,
            old_turns: Vec::new(),
            updated_at: None,
            fact_hash: 0,
        };
        head.prepare();
        head
    }

    pub fn there(&self) -> There {
        There::kept(self.archived, self.archived_at, self.deleted)
    }

    pub fn decode(payload: &str) -> Result<Self, serde_json::Error> {
        let mut head: Self = serde_json::from_str(payload)?;
        for turn in std::mem::take(&mut head.old_turns) {
            if let Some(at) = turn.timestamp.as_deref().and_then(metering::date_ms) {
                let key = at / 1000 / 3600 * 3600;
                head.buckets.entry(key).or_default().add(TimelineBucket {
                    input: turn.input,
                    output: turn.output,
                    cache: turn.cache,
                    entries: 1,
                });
            }
        }
        head.live = head.live.head();
        head.live.restore_questions(
            head.origin_path.as_deref().unwrap_or(&head.path),
            &head.source,
        );
        head.take_old_costs();
        head.prepare();
        Ok(head)
    }

    /// Shows what an earlier version worked out until the log is priced
    /// again against the current snapshot.
    fn take_old_costs(&mut self) {
        let unpriced_tokens = self.old_unpriced_tokens.take();
        let whole = self.old_list_cost.take();
        let part = self.old_priced_cost.take();
        if self.costs.is_some() {
            return;
        }
        let priced = match unpriced_tokens {
            Some(_) => part,
            None => whole,
        };
        let unpriced_tokens = unpriced_tokens.unwrap_or(0);
        if priced.is_none() && unpriced_tokens == 0 {
            return;
        }
        let tokens = self.usage.total().saturating_sub(unpriced_tokens);
        self.costs = Some(metering::ListCost {
            priced: [priced.map(|pico| metering::Priced { pico, tokens }), None],
            unpriced_tokens,
        });
    }

    fn prepare(&mut self) {
        self.updated_at = metering::date_ms(&self.updated);
        let mut hash = std::collections::hash_map::DefaultHasher::new();
        self.path.hash(&mut hash);
        self.source.hash(&mut hash);
        self.id.hash(&mut hash);
        self.title.hash(&mut hash);
        self.model.hash(&mut hash);
        self.cwd.hash(&mut hash);
        self.activity_at(None).hash(&mut hash);
        self.usage.total().hash(&mut hash);
        self.costs.hash(&mut hash);
        self.account_cost.hash(&mut hash);
        (self.prompted.at, self.prompted.desktop_at).hash(&mut hash);
        serde_json::to_vec(&self.live).unwrap().hash(&mut hash);
        self.live.hash_words(&mut hash);
        self.fact_hash = hash.finish();
    }

    /// Takes back the turn text `earlier`, this log's head as this run held
    /// it, kept in memory (`LiveLog::keep_words`).
    pub fn keep_words(&mut self, earlier: &LogHead) {
        if self.live.keep_words(&earlier.live) {
            self.prepare();
        }
    }

    pub fn activity_at(&self, child: Option<i64>) -> Option<i64> {
        self.live.activity_at(self.updated_at, child)
    }

    /// When the log's last message was written (`LiveLog::last_message_at`),
    /// else its last event, for a client that records no messages or a log
    /// read before the time was kept: what lists order sessions by.
    pub fn last_message_at(&self) -> Option<i64> {
        self.live.last_message_at.or_else(|| self.activity_at(None))
    }

    pub(crate) fn list_cost_priced(&self) -> bool {
        match &self.priced_on {
            Some(PriceStamp::Catalog(date)) => date == crate::pricing::checked_on(),
            Some(PriceStamp::ThisRun) => true,
            None => false,
        }
    }

    /// Records the log's list cost (`metering::list_cost`).
    pub(crate) fn set_list_cost(&mut self, cost: Option<metering::ListCost>, subscription: bool) {
        self.costs = cost;
        self.priced_on = Some(if subscription {
            PriceStamp::ThisRun
        } else {
            PriceStamp::Catalog(crate::pricing::checked_on().to_owned())
        });
        self.prepare();
    }

    /// Works out the log's list cost and, for DeepSeek, its cost at the
    /// account's prices, from the ledger as it is now.
    pub fn price(&mut self, db: &Connection, path: &str) -> rusqlite::Result<()> {
        self.account_cost = metering::account_cost(db, path, &self.source)?;
        let (cost, subscription) = metering::list_cost(db, path)?;
        self.set_list_cost(cost, subscription);
        Ok(())
    }

    /// The account-priced cost in `currency` ("USD" or "CNY"), as sessions
    /// show it; None when unknown.
    pub fn account_cost_in(&self, currency: &str) -> Option<f64> {
        let index = match currency {
            "USD" => 0,
            "CNY" => 1,
            _ => return None,
        };
        self.account_cost?[index].map(|pico| pico as f64 / 1e12)
    }

    /// The folder a list puts it under (`projects::listed_folder`).
    pub fn listed_folder(&self) -> Option<String> {
        let path = self.origin_path.as_ref().unwrap_or(&self.path);
        crate::projects::listed_folder(&self.source, self.cwd.as_deref(), path)
    }

    pub fn session(&self, now: i64, subagents_at: Option<i64>) -> Value {
        let updated = self
            .plausible_activity_at(now, subagents_at)
            .or_else(|| self.activity_at(subagents_at))
            .and_then(DateTime::<Utc>::from_timestamp_millis)
            .map(|at| at.to_rfc3339())
            .unwrap_or_else(|| self.updated.clone());
        let mut session = json!({"id":self.id,"title":self.title,"source":self.source,"model":self.model,"vendorName":crate::naming::model_names::vendor_name(&self.source),"modelName":(!self.model.is_empty()).then(||crate::naming::model_names::consumer_name(&format!("{}-model:{}",self.source,self.model))),"cwd":self.cwd,"updatedAt":updated,"state":self.live.session_state(now,&self.source,subagents_at),"tokens":self.usage.total(),"cost":null,"contextPercent":null,"logPath":self.origin_path.as_ref().unwrap_or(&self.path),"parentId":self.live.parent_id});
        if let Some((currency, pico)) = self.costs.and_then(|costs| costs.complete()) {
            session["cost"] = json!(pico as f64 / 1e12);
            metering::write_currency(&mut session, Some(currency));
        }
        if self.live.list_under_parent {
            session["listUnderParent"] = json!(true);
        }
        session["project"] = json!(crate::projects::project_id(self.cwd.as_deref()));
        session["folder"] = json!(self.listed_folder());
        // Beside the live facts, which a client's display can leave out.
        if self.prompted.at.is_some() {
            session["prompted"] = json!(self.prompted);
        }
        session["lastMessageAt"] = json!(self
            .plausible_message_at(now)
            .or_else(|| self.last_message_at())
            .and_then(DateTime::<Utc>::from_timestamp_millis)
            .map(|at| at.to_rfc3339())
            .unwrap_or_else(|| self.updated.clone()));
        // `tokens` by kind, from the same log: the Sessions page's Today card
        // splits its total by them (agent-hud-native-open `SessionsTodayCard`).
        // These are the log's own; `AgentHudCore::session_totals` adds its
        // sub-agents' wherever a session is shown.
        session["usage"] = self.usage.json();
        crate::client_switches::name_client(&mut session, &self.source, self.client.as_deref());
        // Where its first and latest prompts were typed, as the log tells;
        // the presentation adds what hooks and deliveries report.
        session["origins"] = crate::naming::surfaces::resolve(
            &self.source,
            &self.prompts,
            self.client.as_deref(),
            &Default::default(),
        )
        .json();
        // Its way back, as its agent says; without one an app link may stand
        // in (the presentation adds it).
        if let Some(target) = agent_hud_agents::session_target(
            &self.source,
            &self.id,
            self.cwd.as_deref(),
            self.client.as_deref(),
        ) {
            session["navigationTarget"] = target;
        }
        session
    }

    pub fn live_session(&self, now: i64, subagents_at: Option<i64>) -> Value {
        let mut session = self.session(now, subagents_at);
        if let Some(facts) = self.live.facts(&self.id, &self.source, now, subagents_at) {
            session["liveFacts"] = facts;
        }
        session
    }

    pub fn listed_recent(&self, now: i64, days: i64, child: Option<i64>) -> bool {
        matches!(
            self.live.session_state(now, &self.source, child),
            "running" | "waiting"
        ) || Self::within_recent_days(self.plausible_activity_at(now, child), now, days)
    }

    pub(crate) fn plausible_activity_at(&self, now: i64, child: Option<i64>) -> Option<i64> {
        if let Some(at) = Self::plausible_at(self.activity_at(child), now) {
            return Some(at);
        }
        let live = self.live.plausible_last_event(now).or_else(|| {
            let bucket = self
                .buckets
                .keys()
                .rev()
                .map(|sec| sec.saturating_mul(1000))
                .find(|at| Self::plausible_at(Some(*at), now).is_some());
            Self::plausible_at(self.prompted.at, now)
                .into_iter()
                .chain(Self::plausible_at(self.prompted.desktop_at, now))
                .chain(bucket)
                .max()
        });
        let primary = live.into_iter().chain(Self::plausible_at(child, now)).max();
        if primary.is_some() {
            return primary;
        }
        // Mirror `LiveLog::activity_at`: only fall back to `updated_at` when
        // the log carries no `live.last_event()` of its own.
        self.live
            .last_event()
            .is_none()
            .then(|| Self::plausible_at(self.updated_at, now))
            .flatten()
    }

    pub(crate) fn plausible_message_at(&self, now: i64) -> Option<i64> {
        Self::plausible_at(self.last_message_at(), now)
            .or_else(|| self.plausible_activity_at(now, None))
    }

    pub(crate) fn plausible_at(at: Option<i64>, now: i64) -> Option<i64> {
        at.filter(|at| *at <= now.saturating_add(agent_hud_agents::transcript::MAX_FUTURE_SKEW_MS))
    }

    pub(crate) fn within_recent_days(at: Option<i64>, now: i64, days: i64) -> bool {
        Self::plausible_at(at, now)
            .is_some_and(|at| at >= now.saturating_sub(days.saturating_mul(86_400_000)))
    }
}
