//! Messages that wait for a turn of Agent HUD's own to end. A client's ACP
//! server is sent one prompt at a time for a session; one that comes while
//! a turn Agent HUD sent still runs there is kept here, in this run of the
//! app alone, and goes in when the helper says that turn is over. What
//! became of it is then written on its own record.
use super::{defined, AcpDriver};
use crate::delivery::journal::{read_attempt, write_attempt};
use crate::delivery::{millis, DeliveryState, Provider};
use std::{
    collections::{HashMap, HashSet, VecDeque},
    path::PathBuf,
    sync::{Arc, Mutex, PoisonError},
    time::SystemTime,
};

/// How long a message's sender has to write on its record that it waits.
const WRITTEN: std::time::Duration = std::time::Duration::from_secs(2);

/// A message that waits.
pub(super) struct Kept {
    /// The session as the HUD names it.
    session: String,
    request: String,
    text: String,
    /// Its record (`LocalClients::attempt_path`).
    record: PathBuf,
}

#[derive(Default)]
pub(super) struct Lines {
    /// By client and the server's session, the oldest first.
    waiting: HashMap<(Provider, String), VecDeque<Kept>>,
    /// Those on their way in, whose records are not written yet.
    sending: HashSet<String>,
}

pub(super) type Waiting = Arc<Mutex<Lines>>;

impl AcpDriver {
    /// Sends what waits whenever a turn of Agent HUD's ends. The listener
    /// keeps no hold on the helper's client, which keeps the listener.
    pub(super) fn send_when_idle(&self) {
        let acp = Arc::downgrade(&self.acp);
        let (config, executable) = (self.config.clone(), self.executable.clone());
        let (kept, waiting) = (self.kept.clone(), self.waiting.clone());
        let (old, live) = (self.old.clone(), self.live.clone());
        self.acp.on_idle(Arc::new(move |client, session| {
            let (Some(acp), Some(provider)) = (acp.upgrade(), Provider::parse(client)) else {
                return;
            };
            let driver = AcpDriver {
                acp,
                config: config.clone(),
                executable: executable.clone(),
                kept: kept.clone(),
                waiting: waiting.clone(),
                old: old.clone(),
                live: live.clone(),
            };
            driver.turn_over(provider, session);
            driver.send_next(provider, session);
        }));
    }

    fn lines(&self) -> std::sync::MutexGuard<'_, Lines> {
        self.waiting.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn line(provider: Provider, session: &str) -> (Provider, String) {
        let server = defined(provider.as_str()).map(|(_, acp)| (acp.server_session)(session));
        (provider, server.unwrap_or(session).to_owned())
    }

    /// Keeps `text` for the HUD's session `session` until the turn that runs
    /// there ends; `record` is the message's own. False where no turn of
    /// Agent HUD's runs there after all: it is then not kept, and goes now.
    pub(crate) fn wait_for_idle(
        &self,
        provider: Provider,
        (session, request): (&str, &str),
        text: &str,
        record: PathBuf,
    ) -> bool {
        let line = Self::line(provider, session);
        let kept = Kept {
            session: session.to_owned(),
            request: request.to_owned(),
            text: text.to_owned(),
            record,
        };
        self.lines()
            .waiting
            .entry(line.clone())
            .or_default()
            .push_back(kept);
        // The turn may have ended just before this was kept, and nobody
        // would then come for it.
        if self.running(provider, session) {
            return true;
        }
        let mut lines = self.lines();
        let waiting = lines.waiting.entry(line).or_default();
        let ours = waiting.iter().position(|kept| kept.request == request);
        ours.and_then(|ours| waiting.remove(ours)).is_none()
    }

    /// Drops what waits for the HUD's session `session`: their records then
    /// say that they never went (`LocalClients::refresh_receipt`).
    pub(super) fn forget_waiting(&self, provider: Provider, session: &str) {
        self.lines().waiting.remove(&Self::line(provider, session));
    }

    /// Whether the message `request` still waits, or is on its way in.
    pub(crate) fn waits(&self, provider: Provider, session: &str, request: &str) -> bool {
        let lines = self.lines();
        let waiting = lines.waiting.get(&Self::line(provider, session));
        lines.sending.contains(request)
            || waiting.is_some_and(|waiting| waiting.iter().any(|kept| kept.request == request))
    }

    /// Sends the oldest message that waits for the server's session
    /// `session`, and writes on its record what became of it: started, from
    /// now, or failed with the reason. The next one goes when this one's
    /// turn ends.
    fn send_next(&self, provider: Provider, session: &str) {
        let next = {
            let mut lines = self.lines();
            let waiting = lines.waiting.get_mut(&(provider, session.to_owned()));
            let next = waiting.and_then(VecDeque::pop_front);
            lines
                .sending
                .extend(next.as_ref().map(|next| next.request.clone()));
            next
        };
        let Some(next) = next else {
            return;
        };
        // Its sender writes on the record that it waits only after it was
        // kept here: not before that is written.
        let waits = || {
            let read = read_attempt(&next.record).ok().flatten();
            read.is_some_and(|attempt| attempt.receipt.state == DeliveryState::Queued)
        };
        let began = std::time::Instant::now();
        while !waits() && began.elapsed() < WRITTEN {
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        let sent = self.send_to_own(provider, &next.session, &next.text, Some(&next.record));
        if let Ok(Some(mut attempt)) = read_attempt(&next.record) {
            if attempt.receipt.state == DeliveryState::Queued {
                attempt.receipt.at_ms = millis(SystemTime::now());
                (attempt.receipt.state, attempt.receipt.reason) = match sent {
                    Ok(()) => (DeliveryState::Started, None),
                    Err(error) => (DeliveryState::Failed, Some(super::words(error))),
                };
                let _ = write_attempt(&next.record, &attempt, false);
            }
        }
        self.lines().sending.remove(&next.request);
    }
}
