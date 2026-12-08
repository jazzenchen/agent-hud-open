//! A steer into a Codex turn whose app takes none from outside (#178): left
//! in the hook channel for the turn's own hooks (`crate::steers`), which tell
//! it that a message waits. Only with "Steer Codex through its hooks" on, and
//! only when neither the desktop app nor the CLI daemon answered. Its receipt
//! is kept current by the journal's refresh, as a stop hook's is. One left
//! with words to queue (`send_or_queue`) is queued by the refresh that finds
//! its turn ended without reading it.
use super::*;
use crate::steers::{Reading, Steered, Steers};
use std::sync::atomic::Ordering;

impl LocalClients {
    /// Steering through Codex's hooks as the settings say now: `setting`
    /// ("Steer Codex through its hooks", with client hooks on) and
    /// `messages` (other agents may message Codex's sessions). The hooks
    /// steer only with both: while messages are off they return at once and
    /// write nothing (`turns/on.json` is gone), and turning messages back on
    /// counts as turning steering on, so a session opened meanwhile, which
    /// has no `read_message`, is not told of what it cannot read.
    pub fn set_hook_steer(&self, setting: bool, messages: bool) {
        let on = setting && messages;
        self.hook_steer.store(on, Ordering::Release);
        self.codex_messages.store(messages, Ordering::Release);
        self.steers().turned(on, millis(SystemTime::now()) as i64);
    }

    fn steers(&self) -> Steers {
        Steers::new(self.deliveries.as_deref().unwrap_or(&self.paths.receipts))
    }

    /// Whether the Codex thread's turn in progress takes a steer through its
    /// hooks now: they ran in it, and its app still runs.
    pub fn codex_hooks_take_steer(&self, thread: &str) -> bool {
        self.hook_steer.load(Ordering::Acquire)
            && self.codex_reads_steers(thread)
            && self.steers().in_progress(thread).is_some()
    }

    /// Whether Codex opened the thread after "Steer Codex through its hooks"
    /// was turned on, so it has the tool to read a message with.
    pub fn codex_reads_steers(&self, thread: &str) -> bool {
        let opened = thread_opened(&self.paths.codex_data, thread);
        self.codex_lists_read() && self.steers().reads(opened)
    }

    /// Whether Codex gives its sessions Agent HUD's `read_message` at all:
    /// its `config.toml` lists Agent HUD's server with the tool left in.
    pub fn codex_lists_read(&self) -> bool {
        crate::hud_tools::codex_lists_tool(&self.paths.codex_data, "read_message")
    }

    /// The messages waiting for the thread's turn, now read by it, under
    /// the name of the call that reads them (`call`), if any.
    pub fn read_steers(
        &self,
        thread: &str,
        turn: Option<&str>,
        call: Option<&str>,
    ) -> Vec<Reading> {
        self.steers().read(thread, turn, call)
    }

    /// What the call named `call` read, in any Codex thread.
    pub fn steers_read_by(&self, call: &str) -> Vec<Reading> {
        self.steers().read_by(None, call)
    }

    /// The receipt of a steer left for a Codex turn's hooks, as its file in
    /// the hook channel says now; None for any other receipt. One whose turn
    /// ended without reading it, left with words to queue, is queued here by
    /// the one refresh that ended it.
    pub(super) fn hook_steer_now(&self, receipt: &Receipt, now: SystemTime) -> Option<Receipt> {
        let thread = waits_for_hooks(receipt)?;
        let mut now_is = receipt.clone();
        let (state, reason) = match self.steers().state(thread, &receipt.request_id, now) {
            Steered::Waiting => (DeliveryState::Waiting, receipt.reason.clone()),
            Steered::Read(_) => (DeliveryState::Steered, None),
            Steered::Withdrawn => (DeliveryState::Cancelled, None),
            Steered::Missed => (DeliveryState::Expired, Some(STEER_MISSED.into())),
            Steered::Unread(words) => return Some(self.queue_unread(receipt, thread, words)),
        };
        now_is.state = state;
        now_is.reason = reason;
        Some(now_is)
    }

    /// Queues the words of a steer its turn never read, as "Steer into a
    /// running turn: always" promises: the receipt then says how the queue
    /// went. Not while other agents may not message Codex.
    fn queue_unread(&self, receipt: &Receipt, thread: &str, words: String) -> Receipt {
        let mut queued = receipt.clone();
        queued.turn_id = None;
        if !self.codex_messages.load(Ordering::Acquire) {
            queued.state = DeliveryState::Expired;
            queued.reason = Some(STEER_MISSED.into());
            return queued;
        }
        let request = SendRequest {
            provider: Provider::Codex,
            session_id: receipt.session_id.clone(),
            // An id of its own: Codex has seen the steer's.
            request_id: format!("{}-queued", receipt.request_id),
            text: words,
            form: PromptForm::Labelled,
            operation: Operation::Enqueue,
            expected_turn_id: None,
            model: None,
            reasoning_effort: None,
            permission: None,
            images: Vec::new(),
        };
        let target = SessionTarget {
            provider: Provider::Codex,
            session_id: receipt.session_id.clone(),
            thread_id: Some(thread.to_owned()),
            parent_id: None,
        };
        let sent = self
            .codex
            .deliver(&self.paths.codex_data, &target, &request, self.timeout);
        (queued.state, queued.reason) = match sent {
            Ok(sent) if sent.state == DeliveryState::Queued => {
                (DeliveryState::Queued, Some(STEER_QUEUED.into()))
            }
            Ok(sent) => (sent.state, sent.reason),
            Err(Failure::AcceptanceUncertain) => (
                DeliveryState::Uncertain,
                Some(Failure::AcceptanceUncertain.to_string()),
            ),
            Err(error) => (
                DeliveryState::Expired,
                Some(format!("{STEER_MISSED}: {error}")),
            ),
        };
        queued
    }

    /// Asks that a steer left for a Codex turn's hooks not be read.
    pub(super) fn cancel_hook_steer(&self, receipt: &Receipt) -> Option<Result<DeliveryState>> {
        let thread = waits_for_hooks(receipt)?;
        Some(
            self.steers()
                .cancel(thread, &receipt.request_id)
                .map(|steered| match steered {
                    Steered::Withdrawn => DeliveryState::Cancelled,
                    Steered::Read(_) => DeliveryState::Steered,
                    Steered::Missed | Steered::Unread(_) => DeliveryState::Expired,
                    Steered::Waiting => DeliveryState::CancelRequested,
                }),
        )
    }

    /// Leaves a steer for the thread's hooks where the client's own ways
    /// (`error`, which sent nothing) do not answer.
    pub(super) fn leave_steer(
        &self,
        target: &SessionTarget,
        request: &SendRequest,
        (error, queue): (Failure, Option<&str>),
        now: SystemTime,
    ) -> Result<Receipt> {
        let (true, Failure::Unavailable(_), Some(thread)) = (
            request.operation == Operation::Steer
                && request.expected_turn_id.is_none()
                && self.hook_steer.load(Ordering::Acquire),
            &error,
            target.thread_id.as_deref(),
        ) else {
            return Err(error);
        };
        if !self.codex_hooks_take_steer(thread) {
            return Err(error);
        }
        let left =
            self.steers()
                .leave_queueing(thread, &request.request_id, &request.text, queue, now)?;
        let Some(turn) = left else {
            return Err(error);
        };
        Ok(Receipt {
            provider: request.provider,
            session_id: target.session_id.clone(),
            thread_id: target.thread_id.clone(),
            request_id: request.request_id.clone(),
            client_request_id: format!("agent-hud:{}", request.request_id),
            turn_id: Some(turn),
            owner_client_id: None,
            state: DeliveryState::Waiting,
            at_ms: millis(now),
            reason: None,
        })
    }
}

/// Why a steer left for a turn's hooks never went in (`list_sent_messages`).
pub const STEER_MISSED: &str =
    "The turn ended before it read this, so it did not go in and was not queued";
/// What became of a steer left for a turn's hooks that its turn did not
/// read, with words to queue (`list_sent_messages`).
pub const STEER_QUEUED: &str =
    "The turn ended before it read this, so it was queued for the session's next turn";

/// Whether a receipt is a steer that waits for a Codex turn's hooks, read
/// from the receipt alone.
pub(super) fn hook_steer_waits(receipt: &Receipt) -> bool {
    waits_for_hooks(receipt).is_some()
}

/// The Codex thread a receipt's steer waits in for the turn's hooks: only
/// such a steer is waiting with a turn named (`leave_steer`).
fn waits_for_hooks(receipt: &Receipt) -> Option<&str> {
    (receipt.provider == Provider::Codex
        && receipt.turn_id.is_some()
        && matches!(
            receipt.state,
            DeliveryState::Waiting | DeliveryState::CancelRequested
        ))
    .then_some(())?;
    receipt.thread_id.as_deref()
}

/// When the app that has the thread open opened it: Codex writes the
/// thread's writer lock anew as it loads the thread.
fn thread_opened(data: &std::path::Path, thread: &str) -> Option<std::time::SystemTime> {
    super::codex::thread_open(data, thread).then_some(())?;
    std::fs::metadata(
        data.join("thread-writer-locks")
            .join(format!("{thread}.lock")),
    )
    .and_then(|file| file.modified())
    .ok()
}
