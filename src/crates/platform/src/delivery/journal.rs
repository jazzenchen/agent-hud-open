//! The receipt journal: one private file per request, named by a digest of
//! its identity and written before any client is asked. It keeps the
//! request's fingerprint and receipt, never the message text.
use super::*;
use sha2::{Digest, Sha256};
use std::{fs, path::Path, sync::PoisonError};

impl Receipt {
    /// A mixed client can change writers between submission and polling.
    /// Follow the queue which accepted these particular words.
    pub fn in_channel(&self) -> bool {
        match self.channel {
            Some(agent_hud_agents::brand::Means::AgentHost) => false,
            Some(agent_hud_agents::brand::Means::Hooks) => true,
            _ => self.provider.queues_in_channel(),
        }
    }
}

pub(super) const RECEIPT_WINDOW: Duration = Duration::from_secs(7 * 86_400);

/// The receipt files read so far: each path's modified time and length as
/// read, its receipt, and whether it is settled.
#[derive(Default)]
pub(super) struct Known(HashMap<std::path::PathBuf, ((Option<SystemTime>, u64), Receipt, bool)>);

#[derive(Clone, Serialize, Deserialize)]
pub(super) struct Attempt {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) trace: Option<lifecycle::Trace>,
    pub(super) fingerprint: String,
    pub(super) receipt: Receipt,
    /// The receipt is the last word: the channel's file knows less. Nobody
    /// can tell what became of a message Agent HUD claimed and handed over
    /// itself (`acp::wake`), where the file says only that it was taken.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub(super) settled: bool,
}

impl LocalClients {
    /// Receipt facts remain the durable source for native turn ↔ client request
    /// identity. This does not read any client transcript or create a new writer.
    pub fn known_receipts(&self) -> Result<Vec<Receipt>> {
        let cutoff = millis(SystemTime::now()).saturating_sub(RECEIPT_WINDOW.as_millis() as u64);
        let mut rows = Vec::new();
        for (_, receipt, _) in self.attempts()? {
            if receipt.at_ms >= cutoff {
                rows.push(receipt);
            }
        }
        rows.sort_by_key(|row| row.at_ms);
        Ok(rows)
    }
    /// Every receipt file's receipt and whether it is settled, by its path.
    /// A file is read again only once its modified time or its length moved:
    /// the hand-off follow-up and the housekeeping each asked for all of them
    /// every few seconds, and opening every file was most of the product
    /// worker's time at rest (2026-12-07).
    fn attempts(&self) -> Result<Vec<(std::path::PathBuf, Receipt, bool)>> {
        let mut known = self.known.lock().unwrap_or_else(PoisonError::into_inner);
        let mut rows = Vec::new();
        let mut seen = std::collections::HashSet::new();
        for entry in fs::read_dir(&self.paths.receipts)? {
            let path = entry?.path();
            if !owned_attempt(&path) {
                continue;
            }
            let Ok(meta) = fs::metadata(&path) else {
                continue;
            };
            let stamp = (meta.modified().ok(), meta.len());
            seen.insert(path.clone());
            let kept = known.0.get(&path).filter(|kept| kept.0 == stamp);
            let (receipt, settled) = match kept {
                Some((_, receipt, settled)) => (receipt.clone(), *settled),
                None => {
                    let Some(attempt) = read_attempt(&path)? else {
                        continue;
                    };
                    let read = (attempt.receipt, attempt.settled);
                    known
                        .0
                        .insert(path.clone(), (stamp, read.0.clone(), read.1));
                    read
                }
            };
            rows.push((path, receipt, settled));
        }
        known.0.retain(|path, _| seen.contains(path));
        Ok(rows)
    }
    pub fn sweep_plugin(&self, now: SystemTime) -> Result<()> {
        if let Some(channel) = &self.deepseek {
            channel.sweep(now);
        }
        self.hook_channel().sweep(now)?;
        ClaudeChannel::new(self.paths.claude_channel.clone()).sweep(now)
    }
    pub fn maintain(&self, now: SystemTime) -> Result<()> {
        // Capture final plugin receipts before its source-compatible 60-second
        // taken-file cleanup. This is explicit housekeeping, never a new collector.
        // Only a receipt still open in a channel has anything to capture.
        for (file, receipt, settled) in self.attempts()? {
            if !settled && receipt.in_channel() && open(&receipt) {
                let gate = self.gate(receipt.provider, &receipt.session_id);
                let _guard = gate.lock().unwrap_or_else(PoisonError::into_inner);
                if let Some(latest) = read_attempt(&file)? {
                    let _ = self.refresh_receipt(latest, &file, now)?;
                }
            }
        }
        self.release_idle(now);
        self.sweep_plugin(now)
    }
    pub(super) fn refresh_receipt(
        &self,
        mut attempt: Attempt,
        file: &Path,
        now: SystemTime,
    ) -> Result<Receipt> {
        // No client has it yet (`seize`).
        if self.waits_here(file) {
            return Ok(attempt.receipt);
        }
        if !attempt.settled && attempt.receipt.in_channel() && open(&attempt.receipt) {
            let (session, request) = (&attempt.receipt.session_id, &attempt.receipt.request_id);
            let read = match (attempt.receipt.provider, &self.deepseek) {
                (Provider::DeepSeek, Some(channel)) => channel
                    .state(session, request, now)?
                    .map(|(state, reason)| (state, reason, None)),
                (Provider::DeepSeek, None) => None,
                (provider, _) if provider.uses_hook_channel() || provider.has_stop_hook() => {
                    match hook_session_key(provider, session) {
                        Some(key) => self.hook_channel().state(&key, request, now)?,
                        None => None,
                    }
                }
                _ => ClaudeChannel::new(self.paths.claude_channel.clone())
                    .state(session, request, now)?,
            };
            if let Some((state, reason, channel)) = read {
                if attempt.receipt.state != state || attempt.receipt.reason != reason {
                    // The shared mailbox has several consumers. Only the
                    // one which acknowledged it can name the transport.
                    if state == DeliveryState::Started {
                        attempt.receipt.channel = channel.or(attempt.receipt.channel);
                    }
                    attempt.receipt.state = state;
                    attempt.receipt.reason = reason;
                    // The turn a steer went into; one that began a turn of
                    // its own after all, or never went in, names none.
                    if state != DeliveryState::Taken {
                        attempt.receipt.turn_id = self.steered_into(&attempt.receipt)?;
                    }
                    write_attempt(file, &attempt, false)?;
                }
            } else if millis(now).saturating_sub(attempt.receipt.at_ms) > 3_600_000 {
                attempt.receipt.state = DeliveryState::Expired;
                write_attempt(file, &attempt, false)?;
            }
        }
        // A message that went straight to a client's ACP server started a
        // turn there, which may have failed since.
        let over_acp = attempt.receipt.state == DeliveryState::Started
            && !attempt.receipt.in_channel()
            && self.to_server(attempt.receipt.provider, &attempt.receipt.session_id);
        let failed = self.acp.as_ref().filter(|_| over_acp).and_then(|acp| {
            let receipt = &attempt.receipt;
            acp.failed_since(receipt.provider, &receipt.session_id, receipt.at_ms)
        });
        // One that waited for a turn's end in a run of the app that is over
        // never went: what waits is not kept beyond the run.
        let lost = attempt.receipt.state == DeliveryState::Queued
            && !attempt.receipt.in_channel()
            && self.to_server(attempt.receipt.provider, &attempt.receipt.session_id)
            && self.acp.as_ref().is_some_and(|acp| {
                let receipt = &attempt.receipt;
                !acp.waits(receipt.provider, &receipt.session_id, &receipt.request_id)
            });
        // What was written on its record as it went in comes before it is
        // taken off the queue: read again, it says what became of it.
        if lost {
            if let Some(now) = read_attempt(file)? {
                if now.receipt.state != DeliveryState::Queued {
                    return Ok(now.receipt);
                }
            }
        }
        let stopped =
            "This message never went: the turn it waited for was stopped, or Agent HUD quit first";
        if let Some(reason) = failed.or_else(|| lost.then(|| stopped.to_owned())) {
            attempt.receipt.state = DeliveryState::Failed;
            attempt.receipt.reason = Some(reason);
            attempt.settled = true;
            write_attempt(file, &attempt, false)?;
        }
        Ok(attempt.receipt)
    }
    /// The turn the steer of `receipt` went into, as its plugin says.
    fn steered_into(&self, receipt: &Receipt) -> Result<Option<String>> {
        let (session, request) = (&receipt.session_id, &receipt.request_id);
        match (receipt.state, receipt.provider) {
            (DeliveryState::Steered, Provider::Claude) => {
                ClaudeChannel::new(self.paths.claude_channel.clone()).steered_into(session, request)
            }
            (DeliveryState::Steered, Provider::DeepSeek) => {
                self.deepseek()?.steered_into(session, request)
            }
            _ => Ok(None),
        }
    }
    pub(super) fn attempt_path(&self, provider: Provider, session: &str, request: &str) -> PathBuf {
        self.paths.receipts.join(format!(
            "{}.json",
            digest(format!("{provider:?}\0{session}\0{request}").as_bytes())
        ))
    }
}

pub(super) fn digest(value: &[u8]) -> String {
    format!("{:x}", Sha256::digest(value))
}
pub(super) fn read_attempt(path: &Path) -> Result<Option<Attempt>> {
    match fs::read(path) {
        Ok(bytes) => serde_json::from_slice(&bytes)
            .map(Some)
            .map_err(|e| Failure::Protocol(e.to_string())),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e.into()),
    }
}
pub(super) fn write_attempt(path: &Path, attempt: &Attempt, create: bool) -> Result<()> {
    if create {
        use std::io::Write;
        let mut file = host::new_file_options().open(path)?;
        file.write_all(
            &serde_json::to_vec(attempt).map_err(|e| Failure::Protocol(e.to_string()))?,
        )?;
        file.sync_all()?;
        lifecycle::changed(path, attempt.receipt.provider, &attempt.receipt.session_id);
        Ok(())
    } else {
        atomic_json(path, attempt)?;
        lifecycle::changed(path, attempt.receipt.provider, &attempt.receipt.session_id);
        events::recorded(path, &attempt.receipt);
        Ok(())
    }
}
/// A receipt whose message may still go in, or be taken back.
fn open(receipt: &Receipt) -> bool {
    matches!(
        receipt.state,
        DeliveryState::Waiting
            | DeliveryState::Taken
            | DeliveryState::CancelRequested
            | DeliveryState::Uncertain
    )
}
fn owned_attempt(path: &Path) -> bool {
    path.is_file()
        && path.extension().is_some_and(|v| v == "json")
        && path
            .file_stem()
            .and_then(|v| v.to_str())
            .is_some_and(|v| v.len() == 64 && v.bytes().all(|b| b.is_ascii_hexdigit()))
}
