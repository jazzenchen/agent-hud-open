//! Provider account readings on one worker, one at a time, with one result
//! cache outside the Runtime mutex. A reading holds the collection gate, so it
//! never overlaps a local pass either.
//! Cadence (`schedule`), by each provider's pace (`agents::account::pace`,
//! chosen in Settings): by default 180 s quiet, 120 s running, each plus a
//! random spread of 0–60 s; 5–15 s after the last turn that ended; >= 60 s
//! per account. Other steps scale these; a provider read only on Refresh
//! has no timer.
//!
//! Each provider states its own facts (`agents::account::Provider`): how it
//! is read, whose work spends its windows, what a failure means. Everything
//! here is the same for every provider: when to read, how long a reading
//! that missed an answer keeps the last one, how far apart retries are, and
//! when the vendor's status page is asked.
use agent_hud_core::l10n::tr;
use reqwest::blocking::Client;
use serde_json::{json, Value};
use std::{
    collections::{BTreeMap, HashMap, HashSet},
    path::PathBuf,
    process::Child,
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc, Condvar, Mutex, PoisonError, Weak,
    },
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

mod credentials;
mod engine;
mod homes;
mod hook_reviews;
mod host;
pub(crate) mod http;
pub(crate) mod page;
mod projection;
mod restart_copy;
mod schedule;
mod settle;
mod sign_in;
mod sources;
mod status;
mod web;
mod worker;

pub use sign_in::WebSignInDesk;
use worker::run;

#[derive(Clone)]
pub(super) struct AccountContext {
    page_reader: Arc<std::sync::OnceLock<PageReader>>,
    pub home: PathBuf,
    pub data_dir: PathBuf,
    pub env: HashMap<String, String>,
    pub account_homes: HashMap<String, Vec<PathBuf>>,
    pub http: Client,
    pub children: Arc<Mutex<Vec<Weak<Mutex<Child>>>>>,
    hook_reviews: Arc<Mutex<hook_reviews::Reports>>,
    pub cancelled: Arc<AtomicBool>,
    pub copilot_consent: Arc<AtomicBool>,
    pub grok_bot_consent: Arc<AtomicBool>,
    /// The relay addresses the owner agreed to read (`relays::CONSENT`).
    pub relay_consent: Arc<Mutex<HashSet<String>>>,
    /// How far each agent's quota may be read (`quota_reading::SETTING`).
    pub quota_levels: Arc<Mutex<HashMap<String, agents::account::QuotaReading>>>,
    /// How often each clock reads on its own (`pace::SETTING`), by clock id;
    /// a clock not named keeps its default.
    pub paces: Arc<Mutex<HashMap<String, agents::account::Pace>>>,
    /// The way chosen for each provider's quota (`ways::SETTING`); a
    /// provider not named is read in its own order.
    pub quota_sources: Arc<Mutex<HashMap<String, String>>>,
    /// The providers whose accounts show as one (`together::SETTING`).
    pub accounts_together: Arc<Mutex<HashSet<String>>>,
    /// The routes the last readings were made on (`agents::access::route`).
    pub routes: Arc<Mutex<Vec<&'static agents::access::Route>>>,
    /// A web sign-in being tried before it is kept (`WebSignInDesk::accepts`):
    /// the provider and the session, the only one a reading then sees.
    pub trial_web: Option<(String, agents::account::WebSession)>,
    /// Why the account is read now.
    pub occasion: agents::account::Occasion,
}
use agent_hud_agents::account::Reading as AccountReading;

type PageReader = Box<dyn Fn(&str, &'static str, &dyn Fn() -> bool) -> Option<Value> + Send + Sync>;
type Waker = Arc<dyn Fn() + Send + Sync>;
use agent_hud_agents as agents;
use agents::account::Provider;
/// The providers a service reads, one at a time, in their order
/// (`agents::ACCOUNTS` outside tests).
type Providers = &'static [&'static Provider];

/// Held for every account reading and every local collection pass, so the two
/// never read at the same time. A host takes it before any lock that UI
/// requests also wait on.
/// Give a queued account read the next turn even when indexing takes longer
/// than the pass interval and the collector immediately asks again.
pub type CollectionGate = Arc<parking_lot::FairMutex<()>>;

struct Entry {
    reading: AccountReading,
    checked_at: Option<String>,
    attempted: Instant,
    attempted_ms: i64,
    notice: Option<String>,
    /// The last reading failed and is shown so: its rows stale, why under it.
    failed: bool,
    spread: u64,
    /// From the restart copy and not yet read in this run: due at once.
    restored: bool,
    /// Readings that failed in a row, shown or not (within the grace).
    failures: u32,
    /// Keep the reason for Settings even during the panel's grace period.
    failure: Option<agent_hud_agents::account::Unread>,
    /// Since when the readings fail, in ms.
    failing_since: Option<i64>,
    /// Not before this, as the service asked.
    retry_at: Option<Instant>,
}
/// A vendor's status page, as last read.
struct PageReading {
    attempted: Instant,
    checked_at: Option<String>,
    summary: Option<Value>,
}
struct Control {
    stopped: bool,
    force: HashSet<String>,
    /// The forced ones the person asked for (`refresh`), and no one else: a
    /// callback, a setting or a sign-in forces a reading without a word here.
    asked: HashSet<String>,
    /// The provider being read because the person asked, while it is.
    asking: Option<&'static str>,
    /// Invalidate jobs and open sign-in windows even after an off/on cycle.
    web_versions: HashMap<&'static str, u64>,
    enabled: HashSet<String>,
    /// Sources with a turn running that was heard from in the last 300 s.
    running: HashSet<String>,
    finished: HashMap<String, i64>,
    /// Each provider's pace, as `AccountContext::paces` holds it.
    paces: HashMap<String, agents::account::Pace>,
    entries: BTreeMap<&'static str, Entry>,
    /// Status pages by address.
    pages: HashMap<&'static str, PageReading>,
    account_homes: HashMap<String, Vec<PathBuf>>,
    waker: Option<Waker>,
}
impl Control {
    fn invalidate_reading(&mut self, provider: &str) {
        if let Some(facts) = agents::account_provider(provider).filter(|p| p.live_web_only) {
            *self.web_versions.entry(facts.id).or_default() += 1;
        }
        self.entries.remove(provider);
    }
}

struct Shared {
    #[cfg(test)]
    before_publish: std::sync::OnceLock<Waker>,
    #[cfg(test)]
    before_save: std::sync::OnceLock<Waker>,
    state: Mutex<Control>,
    wake: Condvar,
}
pub struct AccountService {
    shared: Arc<Shared>,
    context: AccountContext,
    gate: CollectionGate,
    /// The providers its worker reads.
    readers: Providers,
}

impl AccountService {
    pub fn new(
        home: PathBuf,
        data_dir: PathBuf,
        enabled: HashSet<String>,
        gate: CollectionGate,
    ) -> Result<Self, String> {
        Self::with_readers(home, data_dir, enabled, gate, agents::ACCOUNTS)
    }
    fn with_readers(
        home: PathBuf,
        data_dir: PathBuf,
        enabled: HashSet<String>,
        gate: CollectionGate,
        readers: Providers,
    ) -> Result<Self, String> {
        // Never follow a redirect carrying credentials to a different origin.
        let http = Client::builder()
            .redirect(reqwest::redirect::Policy::none())
            .connect_timeout(Duration::from_secs(10))
            .timeout(Duration::from_secs(20))
            .user_agent("AgentHUD/0.1")
            .build()
            .map_err(|_| tr!("Account HTTP client could not start"))?;
        let restored = restart_copy::load(&data_dir, readers);
        let entries = restored
            .readings
            .into_iter()
            .map(|saved| {
                let attempted_ms = date_ms(&saved.checked_at).unwrap_or_default();
                let provider = saved.reading.provider;
                let entry = Entry {
                    notice: saved.notice,
                    reading: saved.reading,
                    checked_at: Some(saved.checked_at),
                    attempted: Instant::now(),
                    attempted_ms,
                    failed: saved.failed,
                    spread: 0,
                    restored: true,
                    failures: u32::from(saved.failed),
                    failure: saved.failure,
                    failing_since: saved.failing_since,
                    retry_at: None,
                };
                (provider, entry)
            })
            .collect();
        let context = AccountContext {
            page_reader: Arc::default(),
            home,
            data_dir,
            env: std::env::vars().collect(),
            account_homes: HashMap::new(),
            http,
            children: Arc::new(Mutex::new(Vec::new())),
            hook_reviews: Default::default(),
            cancelled: Arc::new(AtomicBool::new(false)),
            copilot_consent: Arc::new(AtomicBool::new(false)),
            grok_bot_consent: Arc::new(AtomicBool::new(false)),
            relay_consent: Arc::new(Mutex::new(HashSet::new())),
            quota_levels: Arc::new(Mutex::new(HashMap::new())),
            quota_sources: Arc::new(Mutex::new(HashMap::new())),
            paces: Arc::new(Mutex::new(HashMap::new())),
            accounts_together: Arc::new(Mutex::new(HashSet::new())),
            routes: Arc::new(Mutex::new(agents::access::route::all_on())),
            trial_web: None,
            occasion: Default::default(),
        };
        let shared = Arc::new(Shared {
            #[cfg(test)]
            before_publish: Default::default(),
            #[cfg(test)]
            before_save: Default::default(),
            state: Mutex::new(Control {
                stopped: false,
                force: HashSet::new(),
                asked: HashSet::new(),
                asking: None,
                web_versions: HashMap::new(),
                enabled,
                running: HashSet::new(),
                finished: HashMap::new(),
                paces: HashMap::new(),
                entries,
                pages: HashMap::new(),
                account_homes: restored.account_homes,
                waker: None,
            }),
            wake: Condvar::new(),
        });
        let worker = Arc::clone(&shared);
        let worker_context = context.clone();
        let worker_gate = Arc::clone(&gate);
        std::thread::Builder::new()
            .name("agenthud-accounts".into())
            .spawn(move || run(worker_context, worker, worker_gate, readers))
            .map_err(|_| tr!("Account worker could not start"))?;
        Ok(Self {
            shared,
            context,
            gate,
            readers,
        })
    }
    pub fn set_page_reader(
        &self,
        reader: impl Fn(&str, &'static str, &dyn Fn() -> bool) -> Option<Value> + Send + Sync + 'static,
    ) {
        let _ = self.context.page_reader.set(Box::new(reader));
    }
    /// Called under CollectionGate when the user changes page consent.
    /// Never resurrect a previous sign-in via the restart cache.
    pub fn forget_page(&self, id: &str) {
        let copy = {
            let mut state = self
                .shared
                .state
                .lock()
                .unwrap_or_else(PoisonError::into_inner);
            state.enabled.remove(id);
            state.asked.remove(id);
            state.force.remove(id);
            state.entries.remove(id);
            restart_copy::copy(&state.entries, &state.account_homes)
        };
        restart_copy::save(&self.context.data_dir, &copy);
    }
    pub fn set_waker(&self, waker: Waker) {
        self.shared
            .state
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .waker = Some(waker);
    }
    pub fn stop(&self) {
        self.context.cancelled.store(true, Ordering::Release);
        {
            let mut state = self
                .shared
                .state
                .lock()
                .unwrap_or_else(PoisonError::into_inner);
            // The next launch starts from what the app shows now.
            if !state.stopped {
                // Shutdown cannot wait for the collection gate. Finish the final
                // write under the state lock so forget_page cannot clear it first.
                let copy = restart_copy::copy(&state.entries, &state.account_homes);
                restart_copy::save(&self.context.data_dir, &copy);
            }
            state.stopped = true;
            self.shared.wake.notify_all();
        }
        let children = self
            .context
            .children
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .iter()
            .filter_map(Weak::upgrade)
            .collect::<Vec<_>>();
        for child in children {
            let _ = child.lock().unwrap_or_else(PoisonError::into_inner).kill();
        }
    }
    /// Ask for one provider, or every enabled reader for a global refresh.
    pub fn refresh(&self, provider: Option<&str>) {
        let mut state = self
            .shared
            .state
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        // Only what the worker reads: an agent on with no reader of its own
        // (Pi, read through Codex's) would stay asked for, and the panel's
        // refresh turn, until the end of its wait.
        let enabled: Vec<String> = self
            .readers
            .iter()
            .map(|facts| facts.id)
            .filter(|id| provider.is_none_or(|one| one == *id) && state.enabled.contains(*id))
            .map(str::to_owned)
            .collect();
        state.force.extend(enabled.iter().cloned());
        state.asked.extend(enabled);
        self.shared.wake.notify_all();
    }
}
impl Drop for AccountService {
    fn drop(&mut self) {
        self.stop();
    }
}

/// How long a window the provider stopped reporting keeps its last reading
/// (agent-hud-native-open QuotaHistoryStore.retention).
const WINDOW_RETENTION_MS: i64 = 30 * 86_400_000;

fn date_ms(value: &str) -> Option<i64> {
    chrono::DateTime::parse_from_rfc3339(value)
        .ok()
        .map(|date| date.timestamp_millis())
}

#[cfg(test)]
mod tests;
