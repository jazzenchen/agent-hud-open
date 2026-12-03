//! What `LocalClients` asks of the KAP driver. The wake itself is the one
//! `LocalClients::wake` makes for every server (`acp::wake`): the message is
//! claimed in the hook channel first, so the session's stop hook can never
//! hand it over a second time, then sent; one Kimi turned down goes back.
use super::{KapDriver, KapOff};
use crate::acp::AcpError;
use crate::delivery::{LocalClients, Provider};
use crate::kap::KapError;

impl LocalClients {
    /// Kimi Code's KAP server, for wakes here and for starts
    /// (`SessionStarts::with_kap`). Where it is set, Kimi is never woken or
    /// started over ACP.
    pub fn with_kap(mut self, kap: Option<KapDriver>) -> Self {
        self.kap = kap;
        self
    }

    pub fn kap(&self) -> Option<KapDriver> {
        self.kap.clone()
    }

    /// The driver, for a client Agent HUD reaches over KAP.
    pub(in crate::delivery) fn kap_drives(&self, provider: Provider) -> Option<&KapDriver> {
        self.kap.as_ref().filter(|_| provider.over_kap())
    }

    /// Whether `provider` is reached over KAP, rather than over ACP.
    pub fn over_kap(&self, provider: Provider) -> bool {
        self.kap_drives(provider).is_some()
    }

    /// Why `provider`'s idle sessions cannot be reached over KAP now, where
    /// that is its way in: its route is off, or no Kimi Code runs.
    pub fn kap_off(&self, provider: Provider) -> Option<KapOff> {
        self.kap_drives(provider).and_then(KapDriver::off)
    }

    /// Whether Agent HUD can open `provider`'s idle sessions now, over its
    /// KAP server where it has one, else over its ACP server.
    pub fn wakes_idle_now(&self, provider: Provider) -> bool {
        match self.kap_drives(provider) {
            Some(kap) => kap.ready(),
            None => self.wakes_over_acp(provider),
        }
    }
}

/// What a KAP refusal means to the wake, which speaks of every server alike.
pub(in crate::delivery) fn as_acp(error: KapError) -> AcpError {
    match error {
        KapError::InUse(words) => AcpError::InUse(words),
        KapError::Uncertain(words) => AcpError::Uncertain(words),
        KapError::NotRunning => AcpError::Failed(crate::kap::NOT_RUNNING.into()),
        KapError::Failed(words) => AcpError::Failed(words),
    }
}

/// The words for why it cannot be reached, as `list_sessions` and refused
/// starts give them to an agent.
impl KapOff {
    pub fn english(self) -> &'static str {
        match self {
            Self::Route => {
                "The person has turned off Kimi Code's KAP route in Agent HUD's Settings."
            }
            Self::NotRunning => crate::kap::NOT_RUNNING,
        }
    }
}
