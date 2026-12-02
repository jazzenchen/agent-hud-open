//! A steer into a Codex turn whose app takes none from outside (#178): left
//! in the hook channel for the turn's own hooks (`crate::steers`), which tell
//! it that a message waits. Only with "Steer Codex through its hooks" on, and
//! only when neither the desktop app nor the CLI daemon answered. Its receipt
//! is kept current by the journal's refresh, as a stop hook's is.
use super::*;
use crate::steers::{Reading, Steered, Steers};
use std::sync::atomic::Ordering;

impl LocalClients {
    /// Whether the user lets a steer go through Codex's hooks.
    pub fn set_hook_steer(&self, on: bool) {
        self.hook_steer.store(on, Ordering::Release);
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
    /// the hook channel says now; None for any other receipt.
    pub(super) fn hook_steer_state(
        &self,
        receipt: &Receipt,
        now: SystemTime,
    ) -> Option<(DeliveryState, Option<String>)> {
        let thread = waits_for_hooks(receipt)?;
        Some(
            match self.steers().state(thread, &receipt.request_id, now) {
                Steered::Waiting => (DeliveryState::Waiting, receipt.reason.clone()),
                Steered::Read(_) => (DeliveryState::Steered, None),
                Steered::Withdrawn => (DeliveryState::Cancelled, None),
                Steered::Missed => (DeliveryState::Expired, Some(STEER_MISSED.into())),
            },
        )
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
                    Steered::Missed => DeliveryState::Expired,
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
        error: Failure,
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
        let left = self
            .steers()
            .leave(thread, &request.request_id, &request.text, now)?;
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
