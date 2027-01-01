//! Messages that wait for a turn of Agent HUD's own to end. A client's ACP
//! server is sent one prompt at a time for a session; one that comes while
//! a turn Agent HUD sent still runs there is kept here, in this run of the
//! app alone, and goes in when the helper says that turn is over. What
//! became of it is then written on its own record.
use super::{defined, AcpDriver};
use crate::delivery::journal::{read_attempt, write_attempt};
use crate::delivery::{millis, DeliveryState, Provider, SendRequest};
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
    // Keep the prompt and its options together until this exact turn starts.
    request: SendRequest,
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

impl Lines {
    fn queued(&self, line: &(Provider, String), request: &str) -> bool {
        self.waiting.get(line).is_some_and(|waiting| {
            waiting
                .iter()
                .any(|kept| kept.request.request_id == request)
        })
    }
}

pub(super) type Waiting = Arc<Mutex<Lines>>;

impl AcpDriver {
    /// Sends what waits whenever a turn of Agent HUD's ends. The listener
    /// keeps no hold on the helper's client, which keeps the listener.
    pub(super) fn send_when_idle(&self) {
        let acp = Arc::downgrade(&self.acp);
        let (config, executable) = (self.config.clone(), self.executable.clone());
        let (kept, waiting) = (self.kept.clone(), self.waiting.clone());
        let manager_folders = self.manager_folders.clone();
        let (old, live) = (self.old.clone(), self.live.clone());
        let modes = self.modes.clone();
        let found = self.found.clone();
        self.acp.on_idle(Arc::new(move |client, session| {
            let (Some(acp), Some(provider)) = (acp.upgrade(), Provider::parse(client)) else {
                return;
            };
            let driver = AcpDriver {
                acp,
                config: config.clone(),
                executable: executable.clone(),
                kept: kept.clone(),
                manager_folders: manager_folders.clone(),
                waiting: waiting.clone(),
                old: old.clone(),
                live: live.clone(),
                modes: modes.clone(),
                found: found.clone(),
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
    pub(crate) fn wait_for_idle(&self, message: &SendRequest, record: PathBuf) -> bool {
        let (provider, session, request) = (
            message.provider,
            message.session_id.as_str(),
            message.request_id.as_str(),
        );
        let kept = Kept {
            request: message.clone(),
            record,
        };
        self.lines()
            .waiting
            .entry(Self::line(provider, session))
            .or_default()
            .push_back(kept);
        // The turn may have ended just before this was kept, and nobody
        // would then come for it.
        if self.running(provider, session) {
            return true;
        }
        !self.withdraw(provider, session, request)
    }

    /// Only a prompt still in the deque can be withdrawn. `send_next` takes
    /// it out under the same lock before it starts talking to the helper.
    pub(crate) fn withdraw(&self, provider: Provider, session: &str, request: &str) -> bool {
        let mut lines = self.lines();
        let Some(waiting) = lines.waiting.get_mut(&Self::line(provider, session)) else {
            return false;
        };
        let index = waiting
            .iter()
            .position(|kept| kept.request.request_id == request);
        index.and_then(|i| waiting.remove(i)).is_some()
    }

    pub(crate) fn queued(&self, provider: Provider, session: &str, request: &str) -> bool {
        self.lines().queued(&Self::line(provider, session), request)
    }

    /// Whether the message `request` still waits, or is on its way in.
    pub(crate) fn waits(&self, provider: Provider, session: &str, request: &str) -> bool {
        let lines = self.lines();
        lines.sending.contains(request) || lines.queued(&Self::line(provider, session), request)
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
                .extend(next.as_ref().map(|next| next.request.request_id.clone()));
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
        let sent = self.send_to_own(&next.request, Some(&next.record));
        if let Ok(Some(mut attempt)) = read_attempt(&next.record) {
            if attempt.receipt.state == DeliveryState::Queued {
                attempt.receipt.at_ms = millis(SystemTime::now());
                (attempt.receipt.state, attempt.receipt.reason) = match sent {
                    Ok(()) => (DeliveryState::Started, None),
                    Err(crate::acp::AcpError::Uncertain(why)) => {
                        (DeliveryState::Uncertain, Some(why))
                    }
                    Err(error) => (DeliveryState::Failed, Some(super::words(error))),
                };
                let _ = write_attempt(&next.record, &attempt, false);
            }
        }
        self.lines().sending.remove(&next.request.request_id);
    }
}
