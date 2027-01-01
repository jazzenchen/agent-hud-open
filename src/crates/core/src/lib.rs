//! Portable domain engine. No Tauri, Swift, system frameworks or process execution.
//! Source directories and operating-system actions are supplied by the platform boundary.
//! Files are streamed and cached by offset; incomplete trailing records are retried.
use crate::l10n::tr;
use chrono::{DateTime, Utc};
use rusqlite::Connection;
use serde_json::{json, Value};
use std::{
    collections::{BTreeMap, HashMap, HashSet, VecDeque},
    fs::{self, File},
    io::{BufRead, BufReader, Seek, SeekFrom},
    path::{Path, PathBuf},
};

mod accounts;
mod agent_routes;
mod archive;
mod background;
mod billing_metrics;
mod client_spends;
mod client_switches;
mod clients;
mod compressed;
mod conversation;
pub use conversation::native::{
    Feed as ConversationFeed, History as ConversationHistory, Location as ConversationLocation,
};
mod conversation_collect;
pub mod conversation_feed;
mod data_version;
mod database;
pub mod demo;
mod directory;
mod discovery;
mod dispatch;
mod guide;
mod hook_events;
mod host;
mod ingestion;
mod island_events;
mod legacy;
mod log_files;
mod plan_value;
mod presentation;
mod prices;
mod pricing;
pub use pricing::{estimate_model_cost, ModelCost};
pub mod projects;
mod quota_history;
pub mod replies;
mod reply_seen;
pub mod requests;
mod session_breakdown;
mod session_usage;
mod sessions;
mod settings;
mod snapshot;
mod source_batches;
mod source_db;
pub mod starters;
mod statistics;
mod usage;
mod usage_buckets;
mod window_shares;

pub use accounts::AccountProjection;
pub(crate) use agent_hud_agents::claude::jobs as claude_jobs;
pub use agent_hud_agents::grok::cache as grok_cache;
#[cfg(test)]
pub(crate) use agent_hud_agents::transcript::live as live_facts;
pub use agent_hud_agents::{by_id, naming, protobuf, split, ALL};
pub(crate) use agent_hud_agents::{
    LiveLog, Log, TimelineBucket, Usage, DATA_VERSION, PARSER_VERSION,
};
pub use agent_hud_l10n as l10n;
pub(crate) use database::{
    checkpoints::{self, LogHead, ParserCache},
    metering, staging,
};
pub use discovery::ProviderDiscovery;
pub(crate) use ingestion::{line, needs_read};
pub use island_events::{MessagePhase, SessionAction, StandardEvent};
pub(crate) use legacy::{carried_usage, legacy_database, legacy_quota};
pub(crate) use log_files::{FileStamp, LogFiles};
pub(crate) use usage::UsageProjection;

/// A discovered source supplied by a platform adapter, never a frontend path.
pub struct SourceRoot {
    pub path: PathBuf,
    pub provider: &'static str,
}

pub(crate) const MAX_LINE: usize = 1024 * 1024;
/// How often a working Grok Bot turn is looked at again, in ms.
pub(crate) const BOT_POLL_MS: i64 = 10_000;

/// A time in Unix ms as RFC 3339 text; null out of range.
pub(crate) fn iso(at: i64) -> Value {
    json!(DateTime::<Utc>::from_timestamp_millis(at).map(|at| at.to_rfc3339()))
}

pub struct AgentHudCore {
    requests: requests::Requests,
    /// The sessions the person put away in Agent HUD.
    archive: archive::Archive,
    hook_events: hook_events::HookEvidence,
    island_events: island_events::Tracker,
    source_notice: Option<String>,
    provider_roots: Vec<(PathBuf, &'static str)>,
    settings_path: PathBuf,
    platform: String,
    /// Shows `--demo`'s sample sources rather than this machine's.
    pub(crate) demo: bool,
    settings: Value,
    enabled: HashMap<String, bool>,
    logs: HashMap<PathBuf, LogHead>,
    session_map: HashMap<(String, String), PathBuf>,
    last_synced_at_ms: i64,
    parser_cache: ParserCache,
    archives: compressed::Archives,
    conversations: compressed::Archives,
    conversation_context: conversation::Contexts,
    agent_projects: projects::AgentProjects,
    sessions_revision: u64,
    sessions_fingerprint: Option<u64>,
    /// What the session fingerprint was last worked out from, and when.
    sessions_checked: Option<((u64, u64, u64, u64, u64), i64)>,
    /// The listed session rows of the last render and what they were built
    /// from; a render with no session input changed reuses them.
    listed_rows: Option<(u64, snapshot::ListedRows)>,
    /// Each Claude session's share of its 5-hour window, and what it was
    /// worked out from.
    window_shares: Option<(u64, HashMap<PathBuf, f64>)>,
    /// Bumped each time the indexes sessions are presented from (Claude
    /// Desktop's tabs, Claude Code's jobs, WorkBuddy's metering) are read.
    projection_sources: u64,
    database: Option<Connection>,
    storage_issue: Option<String>,
    /// The data version the ledger records (`data_version`).
    data_version: Option<String>,
    /// Why the ledger is being read through, until it has been.
    indexing_run: Option<data_version::Run>,
    /// Whether a pass has listed every log since launch, so that nothing
    /// waiting means the ledger has been read through.
    listed_once: bool,
    discovery: Vec<ProviderDiscovery>,
    /// What was found of each client an agent is split into (`agents::split`).
    client_discovery: Vec<ProviderDiscovery>,
    /// What each client can do with Agent HUD, by client id (platform's).
    client_features: HashMap<String, Vec<String>>,
    closed_features: HashMap<String, Vec<(&'static str, agent_hud_agents::access::Why)>>,
    reads: ingestion::Reads,
    usage_projection: Option<UsageProjection>,
    accounts: AccountProjection,
    /// The platform each client's models are priced on, from `accounts`.
    price_regions: pricing::PriceRegions,
    meters: metering::Meters,
    legacy_quota_database: Option<PathBuf>,
    account_samples: HashMap<String, String>,
    statistics: statistics::State,
    /// What rates, forecasts and cost windows were last worked out from, and
    /// when (`metrics_clock`).
    metrics_clock: Option<(u64, i64)>,
    /// What the last snapshot was rendered from and when it falls due again
    /// (`render_if_changed`).
    render: snapshot::Rendered,
    /// The lists agents keep of their own sessions (`directory`).
    own_lists: agent_hud_agents::sessions::OwnLists,
    /// Whether the person saw each listed session's latest reply in its own
    /// app (`reply_seen`).
    reply_seen: reply_seen::ReplySeen,
    claude_desktop: crate::clients::claude_desktop::ClaudeDesktop,
    claude_projects_supported: bool,
    /// The host's way into a session (`replies`); None in the public build.
    session_replies: Option<std::sync::Arc<dyn replies::SessionReplies>>,
    turn_observer: Option<std::sync::Arc<dyn conversation_feed::TurnObserver>>,
    /// Each log's turn that started without the user's words, until its
    /// first prompt line names them (`conversation_collect::Gathered`).
    conversation_awaiting: HashMap<PathBuf, String>,
    /// Each log's tool calls whose results are still to come
    /// (`conversation_collect::Gathered::open`).
    conversation_calls:
        HashMap<PathBuf, std::collections::VecDeque<conversation_collect::OpenCall>>,
    workbuddy_metering: agent_hud_agents::buddy::transcript::WorkBuddyMeteringReading,
    /// Cached `plan_value` response keyed by `(statistics.revision, render.accounts, view.generation, hiddenModels)`.
    plan_value_cache: Option<(
        (u64, u64, u64, std::collections::BTreeSet<String>),
        i64,
        Value,
    )>,
    /// What each listed session's row shows of its breakdown (a key of its
    /// logs' read offsets, and the value), until its logs move.
    session_rows: std::cell::RefCell<HashMap<PathBuf, (u64, Value)>>,
}

impl AgentHudCore {
    pub fn new(roots: Vec<SourceRoot>, app_data: PathBuf) -> Self {
        let settings_path = app_data.join("settings.json");
        let stored: Value = fs::read(&settings_path)
            .ok()
            .and_then(|bytes| serde_json::from_slice(&bytes).ok())
            .unwrap_or(Value::Null);
        let mut settings = json!({"quotaDisplay":"consumed","codexHomes":[],"claudeHomes":[],"antigravityCliSettings":[],"appearance":"system","appearanceFollowsScreen":false,"language":"system","clientHooks":false,"optInApprovals":[],"readCopilotQuota":false,"quotaReading":{},"agentRoutes":{},"programPaths":{},"applicationPaths":{},"approvalWaitMinutes":10,"launchAtLogin":true,"animations":true,"hudVisible":true,"showMenuBarIcon":true,"hudTools":false,"claudeAnswers":true,"agentMessages":false,"agentMessagesAsUser":false,"agentMessagesReplies":"whenNeeded","agentMessagesSteer":"whenAsked","agentMessagesLimit":10,"agentStartFolders":[],"claudeMessages":true,"deepseekMessages":true,"liveStatus":true,"answerInHud":true,"answerOn":[],"answerOff":[],"autoApprove":false,"autoApproveOn":[],"autoApproveOff":[],"relayReading":[],"customPrices":{},"relayMultipliers":{},"localKinds":{},"guide":null});
        // Beside it: the macro takes no more keys.
        settings["takeOver"] = json!(true);
        settings["autoReleaseMinutes"] = json!(2);
        settings["takeOverOn"] = json!([]);
        settings["takeOverOff"] = json!([]);
        settings["customPlanPrices"] = json!({});
        settings[agent_hud_agents::gemini::WINDOW_ACCESS] = json!(false);
        settings[agent_hud_agents::grok::account::CONSENT] = json!(false);
        // The app's own look: no picture behind its windows until one is
        // chosen, that picture at half strength, and colours that tell levels
        // apart by hue as they always have. The picture itself is kept as a
        // file beside settings.json; only a short name is saved here.
        settings["appBackgroundImage"] = json!(null);
        settings["appBackgroundOpacity"] = json!(0.5);
        settings["colorblindMode"] = json!("off");
        // The way each provider's quota is read through, and whether its
        // accounts show apart or as one (agents `ways`, `together`).
        settings["quotaSource"] = json!({});
        settings["quotaAccounts"] = json!({});
        // How often each clock reads on its own (agents `pace`).
        settings[agent_hud_agents::account::pace::SETTING] = json!({});
        // The ways a vendor does not allow other programs, which the
        // person turned on (agents `brand::SWITCHES`).
        settings[agent_hud_agents::brand::SWITCHES] = json!({});
        settings[agent_hud_agents::brand::ENGINES] = json!({});
        settings[snapshot::apis::SETTING] = json!({});
        if let Some(values) = stored["settings"].as_object() {
            for (key, value) in values {
                if settings.get(key).is_some() {
                    settings[key] = value.clone();
                }
            }
            // "Ask for replies only when needed" turned off, before "Ask for
            // replies" had three choices: every labelled message asked.
            if values.get("agentMessagesReplies").is_none()
                && values.get("agentMessagesRequireReply") == Some(&Value::Bool(false))
            {
                settings["agentMessagesReplies"] = json!("always");
            }
            // "Let agents decide when to steer" turned on, before steering
            // had three choices.
            if values.get("agentMessagesSteer").is_none()
                && values.get("agentMessagesSteerOnOwn") == Some(&Value::Bool(true))
            {
                settings["agentMessagesSteer"] = json!("onOwn");
            }
        }
        // Antigravity's language server, where an earlier build had its
        // route on: its switch starts on, as the person chose then.
        let switches = agent_hud_agents::brand::SWITCHES;
        let service = agent_hud_agents::antigravity::brand::LANGUAGE_SERVER.id;
        if settings[switches].get(service).is_none()
            && agent_hud_agents::access::route::had_language_server(&settings["agentRoutes"])
        {
            settings[switches][service] = json!(true);
        }
        agent_routes::engine_settings(&mut settings);
        let quota_repaired = settings::preserve_local_quota_choice(&mut settings);
        if !guide::valid(&settings["guide"]) {
            settings["guide"] = guide::unseen(stored.is_null());
        }
        client_switches::always_on(&mut settings);
        let enabled = serde_json::from_value(stored["providers"].clone()).unwrap_or_default();
        let opened = database::open(&app_data);
        let (database, mut logs, session_map, last_synced_at_ms, storage_issue) = match opened {
            Ok((database, logs, session_map, last_synced_at_ms)) => {
                (Some(database), logs, session_map, last_synced_at_ms, None)
            }
            Err(error) => (
                None,
                HashMap::new(),
                HashMap::new(),
                0,
                Some(tr!(
                    "Checkpoint storage unavailable: {{error}}",
                    error = error
                )),
            ),
        };
        let recorded = database.as_ref().and_then(data_version::recorded);
        // Logs whose calls the ledger lost are read again, as a run of its own.
        let lost = database.as_ref().map_or(0, |db| {
            data_version::mark_lost_calls(db, &mut logs).unwrap_or(0)
        });
        let indexing_run = database
            .as_ref()
            .and_then(|_| data_version::run_at_launch(recorded.as_deref(), &logs))
            .or((lost > 0).then_some(data_version::Run::Again));
        let requests = requests::Requests::default();
        requests.apply_settings(&settings);
        let core = Self {
            requests,
            archive: archive::Archive::load(app_data.join("archived-sessions.json")),
            hook_events: hook_events::HookEvidence::default(),
            island_events: island_events::Tracker::new(),
            source_notice: None,
            provider_roots: roots
                .into_iter()
                .map(|source| (source.path, source.provider))
                .collect(),
            settings_path,
            platform: "Desktop".into(),
            demo: false,
            settings,
            enabled,
            logs,
            session_map,
            last_synced_at_ms,
            parser_cache: ParserCache::default(),
            archives: compressed::Archives::default(),
            conversations: compressed::Archives::default(),
            conversation_context: conversation::Contexts::default(),
            agent_projects: Default::default(),
            sessions_revision: 0,
            sessions_fingerprint: None,
            sessions_checked: None,
            listed_rows: None,
            window_shares: None,
            projection_sources: 0,
            database,
            storage_issue,
            data_version: recorded,
            indexing_run,
            listed_once: false,
            discovery: Vec::new(),
            client_discovery: Vec::new(),
            client_features: HashMap::new(),
            closed_features: HashMap::new(),
            reads: Default::default(),
            usage_projection: None,
            accounts: AccountProjection::default(),
            price_regions: pricing::PriceRegions::default(),
            meters: Default::default(),
            legacy_quota_database: None,
            account_samples: HashMap::new(),
            statistics: Default::default(),
            metrics_clock: None,
            render: Default::default(),
            own_lists: Default::default(),
            reply_seen: Default::default(),
            claude_desktop: Default::default(),
            claude_projects_supported: false,
            session_replies: None,
            turn_observer: None,
            conversation_awaiting: HashMap::new(),
            conversation_calls: HashMap::new(),
            workbuddy_metering: Default::default(),
            plan_value_cache: None,
            session_rows: Default::default(),
        };
        // A development build may have saved the source without the legacy
        // guard. Repair it before a later downgrade can use that setting.
        if quota_repaired {
            if let Err(error) = core.save() {
                eprintln!("Could not persist local quota preference: {error}");
            }
        }
        core
    }
}

#[cfg(test)]
mod tests;
