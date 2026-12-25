//! Taking a session over for the person's own message: the words go to
//! Agent HUD's side of it, whatever had it open.
//!
//! - Nothing has it open: it is taken, and the message goes in.
//! - A program has it alone in a process of its own (Claude Code in a
//!   terminal, the Claude app's process of that session, Codex in a
//!   terminal) and no turn runs: that process is ended, then the same.
//! - A turn runs there: the message waits here (`keep`), and all of that
//!   happens once the turn has ended. No turn is ever cut off.
//! - Anything else has it (the Codex app and the shared Codex server run
//!   every thread in one process; an editor's own): nothing is ended, and the
//!   message goes the usual way, into that program.
//!
//! Only for the person's words, never an agent's, and never for a steer or a
//! stop, which are about the turn that runs.
//!
//! What waits is a private file of its own beside the receipts, with its
//! words, so it outlives the app; its receipt says `Waiting` for `WAITS`.
//! Whoever sends it renames the file first, so it goes once, also with two
//! services over the same receipts.
use super::driver::Seize;
use super::journal::{read_attempt, write_attempt, Attempt};
use super::undelivered::TAKE_OVER_FAILED;
use super::*;
use serde_json::Value;
use std::{
    collections::HashMap,
    fs,
    path::Path,
    sync::{
        atomic::{AtomicBool, Ordering},
        Mutex, OnceLock, PoisonError, Weak,
    },
};

/// Default idle minutes before a taken-over session is automatically released.
pub const DEFAULT_AUTO_RELEASE_MINUTES: u64 = 2;

/// Why a message waits here: the turn in progress in the program that has its
/// session open has to end first.
pub const WAITS: &str = "takesOverAfterTurn";
/// How long a message may wait, as one left with a plugin may.
const LIFETIME: Duration = crate::claude_plugin::PROMPT_LIFETIME;
/// How often what waits is looked at.
const LOOK: Duration = Duration::from_secs(2);
/// How long a session just taken may need until its plugin is there.
const READY_WITHIN: Duration = Duration::from_secs(20);

/// What taking over needs, set once the drivers are there.
#[derive(Default)]
pub(super) struct Seizing {
    parts: OnceLock<(Weak<LocalClients>, Weak<SessionDrivers>)>,
    /// Whether a thread looks at what waits.
    looking: AtomicBool,
    /// Last active timestamp (ms) for each taken-over session, for idle auto-release.
    last_active: Mutex<HashMap<(Provider, String), u64>>,
}

#[derive(Serialize, Deserialize)]
struct Kept {
    request: SendRequest,
    target: SessionTarget,
    by: By,
    agent: Option<String>,
    at_ms: u64,
}

impl LocalClients {
    /// From now on the person's messages take sessions over through
    /// `drivers`; and what waited for a turn's end when the app quit is
    /// looked at again.
    pub fn take_over_with(self: &Arc<Self>, drivers: &Arc<SessionDrivers>) {
        let parts = (Arc::downgrade(self), Arc::downgrade(drivers));
        if self.seizing.parts.set(parts).is_ok() && !self.waiting_files().is_empty() {
            self.look_at_waiting();
        }
    }

    /// Whether a message of the person's would take `session` over, now or
    /// after its turn: it can then be sent although no program takes it.
    pub fn would_take_over(&self, provider: Provider, session: &str) -> bool {
        self.may_seize(provider, session) != Seize::No
    }

    fn may_seize(&self, provider: Provider, session: &str) -> Seize {
        let Some(drivers) = self.drivers() else {
            return Seize::No;
        };
        match self.takes_over() {
            true => drivers.may_seize(provider, session),
            false => Seize::No,
        }
    }

    fn drivers(&self) -> Option<Arc<SessionDrivers>> {
        self.seizing.parts.get()?.1.upgrade()
    }

    /// Reads the `settings` object from `<data>/settings.json`.
    fn stored_settings(&self) -> Value {
        fs::read(self.data().join("settings.json"))
            .ok()
            .and_then(|bytes| serde_json::from_slice::<Value>(&bytes).ok())
            .and_then(|mut root| Some(root.get_mut("settings")?.take()))
            .unwrap_or(Value::Null)
    }

    /// Whether auto-takeover on send is enabled (default: true).
    fn takes_over(&self) -> bool {
        self.stored_settings()["takeOver"].as_bool().unwrap_or(true)
    }

    /// Idle minutes before a taken-over session is automatically released (0 = off, default: 2).
    fn auto_release_minutes(&self) -> u64 {
        self.stored_settings()["autoReleaseMinutes"]
            .as_u64()
            .unwrap_or(DEFAULT_AUTO_RELEASE_MINUTES)
    }

    fn touch_taken(&self, provider: Provider, session: &str, now_ms: u64) {
        let mut map = self
            .seizing
            .last_active
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        map.insert((provider, session.to_string()), now_ms);
    }

    /// Releases taken-over sessions that have been idle longer than `autoReleaseMinutes`.
    pub(super) fn release_idle(&self, now: SystemTime) {
        let minutes = self.auto_release_minutes();
        if minutes == 0 {
            return;
        }
        let Some(drivers) = self.drivers() else {
            return;
        };
        let notes = drivers.taken_notes();
        if notes.is_empty() {
            return;
        }
        let now_ms = millis(now);
        let limit_ms = minutes.saturating_mul(60_000);
        let waiting = self.waiting_files();
        for (provider, session, note) in notes {
            let has_waiting = waiting.iter().any(|(_, kept)| {
                kept.target.provider == provider && kept.target.session_id == session
            });
            let running = match provider {
                Provider::Claude => self.claude_sessions.turn(&session).is_some(),
                Provider::Codex => codex::running(&self.paths.codex_data, &session),
                _ => false,
            };
            if running || has_waiting {
                self.touch_taken(provider, &session, now_ms);
                continue;
            }
            let last = {
                let mut map = self
                    .seizing
                    .last_active
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner);
                *map.entry((provider, session.clone())).or_insert(note.at_ms)
            };
            if now_ms.saturating_sub(last) >= limit_ms {
                let gate = self.gate(provider, &session);
                let _guard = gate.lock().unwrap_or_else(PoisonError::into_inner);
                if drivers.release(provider, &session).is_ok() {
                    let mut map = self
                        .seizing
                        .last_active
                        .lock()
                        .unwrap_or_else(PoisonError::into_inner);
                    map.remove(&(provider, session));
                }
            }
        }
    }

    /// What `request` does to its session first. One that comes while others
    /// wait for the same session waits behind them.
    pub(super) fn seizes(&self, request: &SendRequest, target: &SessionTarget, by: By) -> Seize {
        if !matches!(request.operation, Operation::Automatic | Operation::Enqueue)
            || (by == By::Agent && !self.own_codex(target) && !self.managed_claude(target))
        {
            return Seize::No;
        }
        let first = self.waiting_files().into_iter().any(|(_, kept)| {
            kept.target.provider == request.provider && kept.target.session_id == request.session_id
        });
        match first {
            true => Seize::AfterTurn,
            false => self.before_send(target, by),
        }
    }

    fn managed_claude(&self, target: &SessionTarget) -> bool {
        target.provider == Provider::Claude && self.claude_sessions.owns(&target.session_id)
    }

    fn own_codex(&self, target: &SessionTarget) -> bool {
        target.provider == Provider::Codex && self.taken_over(target.provider, &target.session_id)
    }

    // Manual takeovers also queue, even with automatic takeover switched off.
    // Never seize again or wake the desktop app for a thread we already run.
    fn before_send(&self, target: &SessionTarget, by: By) -> Seize {
        if self.managed_claude(target) {
            self.touch_taken(
                target.provider,
                &target.session_id,
                millis(SystemTime::now()),
            );
            return if self.claude_sessions.turn(&target.session_id).is_some() {
                Seize::AfterTurn
            } else {
                Seize::No
            };
        }
        if self.own_codex(target) {
            self.touch_taken(
                target.provider,
                &target.session_id,
                millis(SystemTime::now()),
            );
            return match target.thread_id.as_deref() {
                Some(id) if codex::running(&self.paths.codex_data, id) => Seize::AfterTurn,
                _ => Seize::No,
            };
        }
        if by == By::Agent {
            return Seize::No;
        }
        // A live channel can carry the words without ending its owner.
        if target.provider == Provider::Claude
            && ClaudeChannel::new(self.paths.claude_channel.clone())
                .loaded(SystemTime::now())
                .contains(&target.session_id)
        {
            return Seize::No;
        }
        if target.provider == Provider::Codex
            && (codex_pinned() == Some(agent_hud_agents::brand::Kind::Desktop)
                || target
                    .thread_id
                    .as_deref()
                    .is_some_and(|id| codex::thread_open(&self.paths.codex_data, id)))
        {
            return Seize::No;
        }
        self.may_seize(target.provider, &target.session_id)
    }

    /// Takes the session of `request` over. Where that fails the message goes
    /// the usual way; where there is none, why it was not taken over is what
    /// the person hears (`not_taken_over`).
    pub(super) fn seize(&self, request: &SendRequest) -> Result<()> {
        let Some(drivers) = self.drivers() else {
            return Ok(());
        };
        let (provider, session) = (request.provider, &request.session_id);
        if let Err(why) = drivers.seize(provider, session) {
            eprintln!("{} {session} was not taken over: {why}", provider.as_str());
            return Err(not_taken_over(why));
        }
        self.touch_taken(provider, session, millis(SystemTime::now()));
        if provider != Provider::Claude || self.claude_sessions.owns(session) {
            return Ok(());
        }
        let channel = ClaudeChannel::new(self.paths.claude_channel.clone());
        let began = std::time::Instant::now();
        while began.elapsed() < READY_WITHIN && !channel.loaded(SystemTime::now()).contains(session)
        {
            std::thread::sleep(Duration::from_millis(200));
        }
        Ok(())
    }

    /// Keeps `request` until the turn in its session has ended.
    pub(super) fn keep(
        &self,
        request: &SendRequest,
        target: &SessionTarget,
        asked: Asked<'_>,
        (file, mut attempt): (&Path, Attempt),
        message_id: Option<&str>,
    ) -> Result<Receipt> {
        attempt.receipt.state = DeliveryState::Waiting;
        attempt.receipt.reason = Some(WAITS.into());
        write_attempt(file, &attempt, true)?;
        events::submitted(file, request, asked, message_id);
        // The session gate orders arrivals, including several in one millisecond.
        // Keep that order on disk instead of breaking ties by directory order.
        let at_ms = self
            .waiting_files()
            .into_iter()
            .rev()
            .find(|(_, prior)| {
                prior.target.provider == target.provider
                    && prior.target.session_id == target.session_id
            })
            .map_or(attempt.receipt.at_ms, |(_, prior)| {
                attempt.receipt.at_ms.max(prior.at_ms.saturating_add(1))
            });
        let kept = Kept {
            request: request.clone(),
            target: target.clone(),
            by: asked.by,
            agent: asked.agent.map(str::to_owned),
            at_ms,
        };
        let path = self.waiting_path(file);
        let written = path
            .parent()
            .ok_or_else(|| Failure::InvalidInput("path".into()))
            .and_then(private_dir)
            .and_then(|()| atomic_json(&path, &kept));
        if let Err(why) = written {
            attempt.receipt.state = DeliveryState::Failed;
            attempt.receipt.reason = Some(why.to_string());
            write_attempt(file, &attempt, false)?;
            return Ok(attempt.receipt);
        }
        self.look_at_waiting();
        Ok(attempt.receipt)
    }

    /// Whether the message of the receipt file `file` waits here.
    pub(super) fn waits_here(&self, file: &Path) -> bool {
        self.waiting_path(file).is_file()
    }

    /// Takes the message of `file` away from those that wait, so nothing
    /// sends it: false where it does not wait here (any more).
    pub(super) fn withdraw_waiting(&self, file: &Path) -> bool {
        let path = self.waiting_path(file);
        let claimed = claim(&path);
        if let Some(claimed) = &claimed {
            let _ = fs::remove_file(claimed);
        }
        claimed.is_some()
    }

    fn waiting_folder(&self) -> PathBuf {
        self.paths.receipts.join("takeover-waiting")
    }

    fn waiting_path(&self, file: &Path) -> PathBuf {
        let name = file.file_name().unwrap_or_default();
        self.waiting_folder().join(name)
    }

    /// What waits, the oldest first.
    fn waiting_files(&self) -> Vec<(PathBuf, Kept)> {
        let Ok(entries) = fs::read_dir(self.waiting_folder()) else {
            return Vec::new();
        };
        let mut rows = entries
            .flatten()
            .map(|entry| entry.path())
            .filter(|path| path.extension().is_some_and(|ext| ext == "json"))
            .filter_map(|path| {
                let kept = serde_json::from_slice::<Kept>(&fs::read(&path).ok()?).ok()?;
                Some((path, kept))
            })
            .collect::<Vec<_>>();
        rows.sort_by_key(|(_, kept)| kept.at_ms);
        rows
    }

    /// Looks at what waits on a thread of its own until nothing does.
    fn look_at_waiting(&self) {
        let Some((clients, _)) = self.seizing.parts.get() else {
            return;
        };
        if self.seizing.looking.swap(true, Ordering::SeqCst) {
            return;
        }
        let clients = clients.clone();
        let looks = std::thread::Builder::new()
            .name("agenthud-takeover".into())
            .spawn(move || loop {
                std::thread::sleep(LOOK);
                let Some(clients) = clients.upgrade() else {
                    return;
                };
                clients.send_waiting(SystemTime::now());
                if clients.waiting_files().is_empty() {
                    clients.seizing.looking.store(false, Ordering::SeqCst);
                    // One kept just before that was said is looked at too.
                    if clients.waiting_files().is_empty()
                        || clients.seizing.looking.swap(true, Ordering::SeqCst)
                    {
                        return;
                    }
                }
            });
        if looks.is_err() {
            self.seizing.looking.store(false, Ordering::SeqCst);
        }
    }

    /// Sends what waits for a turn that has ended, each session's in order.
    pub(super) fn send_waiting(&self, now: SystemTime) {
        let mut held = std::collections::HashSet::new();
        for (path, kept) in self.waiting_files() {
            let session = (kept.target.provider, kept.target.session_id.clone());
            if held.contains(&session) {
                continue;
            }
            let gate = self.gate(session.0, &session.1);
            let _guard = gate.lock().unwrap_or_else(PoisonError::into_inner);
            let old = millis(now).saturating_sub(kept.at_ms) > LIFETIME.as_millis() as u64;
            let seize = self.before_send(&kept.target, kept.by);
            if !old && seize == Seize::AfterTurn {
                held.insert(session);
                continue;
            }
            let Some(claimed) = claim(&path) else {
                continue;
            };
            if let Err(why) = self.send_kept(&path, &kept, (old, seize), now) {
                eprintln!("A message that waited for a takeover: {why}");
            }
            let _ = fs::remove_file(claimed);
        }
    }

    fn send_kept(
        &self,
        path: &Path,
        kept: &Kept,
        (old, seize): (bool, Seize),
        now: SystemTime,
    ) -> Result<()> {
        let name = path.file_name().unwrap_or_default();
        let file = self.paths.receipts.join(name);
        let Some(mut attempt) = read_attempt(&file)? else {
            return Ok(());
        };
        attempt.receipt.reason = None;
        if old {
            attempt.receipt.state = DeliveryState::Expired;
            return write_attempt(&file, &attempt, false);
        }
        // From here on a crash leaves it uncertain, never sent again.
        attempt.receipt.state = DeliveryState::Uncertain;
        write_attempt(&file, &attempt, false)?;
        let seized = match seize {
            Seize::Now => self.seize(&kept.request),
            _ => Ok(()),
        };
        let asked = Asked {
            by: kept.by,
            agent: kept.agent.as_deref(),
        };
        let ready = self.check_ready(&kept.request, asked, now);
        if let Err(why) = ready.map_err(|not| seized.err().unwrap_or(not)) {
            attempt.receipt.state = DeliveryState::Failed;
            attempt.receipt.reason = Some(why.to_string());
            return write_attempt(&file, &attempt, false);
        }
        self.hand(
            &kept.request,
            &kept.target,
            asked,
            (&file, attempt),
            now,
            None,
        )
        .map(drop)
    }
}

/// Why a message went nowhere after its session could not be taken over:
/// `takeOverFailed`, then the takeover's own failure for the log.
fn not_taken_over(why: Failure) -> Failure {
    let why = match why {
        Failure::InvalidInput(why)
        | Failure::Unavailable(why)
        | Failure::Unsupported(why)
        | Failure::Rejected(why)
        | Failure::Protocol(why)
        | Failure::Io(why) => why,
        other => other.to_string(),
    };
    Failure::Rejected(format!("{TAKE_OVER_FAILED}: {why}"))
}

/// Takes a waiting file for oneself by renaming it: none where another did.
fn claim(path: &Path) -> Option<PathBuf> {
    let claimed = path.with_extension("taken");
    fs::rename(path, &claimed).ok()?;
    Some(claimed)
}
