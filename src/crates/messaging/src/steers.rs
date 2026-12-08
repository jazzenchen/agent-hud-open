//! `read_message`: the turn in progress a steer waits for reads it. The
//! client's hook only says that one waits (`agent_hud_platform::steers`). Also
//! how a send went, steers among them.
use super::*;

impl Messaging {
    pub(crate) fn read_steers(
        &mut self,
        caller: Option<&Caller>,
        host: &Host<'_>,
        call: Option<&str>,
    ) -> Result<Value> {
        let language = language(host.snapshot);
        let Some(caller) = caller else {
            return Ok(refused(&words::no_caller(language)));
        };
        // A sub-agent's thread is its own: nothing is left for it, and what
        // was sent to the session is the session's to read.
        if caller.client != "codex" || is_sub_agent(host.snapshot, caller) {
            return Ok(json!({"messages":[],"note":words::nothing_to_read(language)}));
        }
        let read = self
            .clients
            .read_steers(&caller.session_id, caller.turn_id.as_deref(), call);
        if read.is_empty() {
            return Ok(json!({"messages":[],"note":words::nothing_to_read(language)}));
        }
        // The receipts say they were read now: the journal takes it from
        // them, as it does each refresh.
        let clients = self.clients.clone();
        if self.capture(&clients) {
            self.journal.save();
        }
        Ok(read_answer(read, language))
    }

    /// What a `read_message` named `call` read, when the relay asks again
    /// because its answer was lost; None when it read nothing by that name.
    pub(crate) fn read_again(&self, call: &str, language: Language) -> Option<Value> {
        let read = self.clients.steers_read_by(call);
        (!read.is_empty()).then(|| read_answer(read, language))
    }

    /// Why a steer to `client`'s session `target` is refused before anything
    /// is sent, if it is. Only a client that takes a message into a turn in
    /// progress gets a steer (Open #68); a reply takes none (Agent HUD steers
    /// it when its sender's turn waits for it); a session waiting on an
    /// approval or a question would not read one until it is answered; and
    /// a Codex turn that is over runs no hook to read it with.
    pub(crate) fn steer_refused(
        &self,
        client: &str,
        reply: bool,
        target: &Value,
        language: Language,
    ) -> Option<String> {
        if !self.takes_steer(client, target["id"].as_str().unwrap_or_default()) {
            Some(words::steer_unsupported(language, client))
        } else if reply {
            Some(words::steer_reply(language))
        } else if state(target) == "waitingForApproval" {
            Some(words::steer_waiting(language))
        } else if self.no_codex_turn(target) {
            Some(words::no_turn_to_steer(language))
        } else {
            None
        }
    }

    /// Whether a steer would be left for the hooks of a Codex turn that is
    /// over: one that failed ran no hook at its end.
    pub(crate) fn no_codex_turn(&self, target: &Value) -> bool {
        target["source"] == "codex" && state(target) == "idle" && !self.clients.codex_takes_steer()
    }

    /// What `message` became once its receipt came: the turn a steer went
    /// into, or that it waits for that turn's hooks, and its state and reason.
    pub(crate) fn took(
        &self,
        message: &mut Message,
        receipt: &std::result::Result<delivery::Receipt, String>,
        steer: bool,
        language: Language,
    ) -> (&'static str, Option<String>) {
        let ok = receipt.as_ref().ok();
        message.steered_into = ok
            .filter(|r| r.state == DeliveryState::Steered)
            .and_then(|r| r.turn_id.clone());
        // Left for the turn's own hooks, which read it in that turn.
        message.steer_waits = ok.is_some_and(|r| steer && r.state == DeliveryState::Waiting);
        let to = (message.to.client.as_str(), message.to.session_id.as_str());
        self.outcome(receipt, steer, to, language)
    }

    /// How a send went, as the journal keeps it, and what the sender reads.
    pub(crate) fn outcome(
        &self,
        receipt: &std::result::Result<delivery::Receipt, String>,
        steer: bool,
        (client, to): (&str, &str),
        language: Language,
    ) -> (&'static str, Option<String>) {
        match receipt {
            Ok(receipt) if receipt.state == DeliveryState::Steered => ("steered", None),
            // Left for the turn's own hooks: it reads the words itself.
            Ok(receipt) if steer && receipt.state == DeliveryState::Waiting => {
                ("queued", Some(words::steer_waits(language)))
            }
            Ok(receipt)
                if receipt
                    .reason
                    .as_deref()
                    .is_some_and(|reason| reason.contains(delivery::NO_TURN_TO_STEER)) =>
            {
                ("refused", Some(words::no_turn_to_steer(language)))
            }
            // Nothing that takes a steer answers for this Codex thread: say
            // what the sender can do instead of naming a socket (#178).
            Ok(receipt)
                if steer
                    && client == "codex"
                    && receipt.state == DeliveryState::Failed
                    && receipt
                        .reason
                        .as_deref()
                        .is_some_and(|reason| reason.starts_with("Unavailable(")) =>
            {
                ("refused", Some(self.codex_unanswered(to, language)))
            }
            Ok(receipt) => (
                delivered_or_refused(receipt.state),
                receipt.reason.as_deref().map(plain),
            ),
            Err(error) => ("refused", Some(plain(error))),
        }
    }

    /// Why nothing takes a steer into a Codex turn in progress.
    pub(crate) fn codex_unanswered(&self, id: &str, language: Language) -> String {
        if !self.preferences.codex_hook_steer {
            words::steer_codex_unanswered(language)
        } else if !self.clients.codex_lists_read() {
            words::steer_codex_no_tool(language)
        } else if self.clients.codex_reads_steers(id) {
            words::steer_codex_hooks_silent(language)
        } else {
            words::steer_codex_reopen(language)
        }
    }

    /// Whether a steer may be left for a Codex turn's hooks now.
    pub(crate) fn sync_hook_steer(&self, host: &Host<'_>) {
        Self::hook_steer_as(&self.clients, &host.snapshot["settings"]);
    }

    /// Steering through Codex's hooks as `settings` say: with "Steer Codex
    /// through its hooks" on and client hooks on, since a hook that still
    /// waits beside a turn would tell it of one after they came out, and
    /// while other agents may message Codex's sessions. The host's look sets
    /// it too, so it follows the settings while no call comes.
    pub fn hook_steer_as(clients: &LocalClients, settings: &Value) {
        let preferences = Preferences::read(settings);
        let setting = preferences.codex_hook_steer && settings["clientHooks"] == true;
        let codex = agent_hud_platform::brand::agent_of("codex");
        let messages = preferences.enabled && preferences.takes_agents(codex);
        clients.set_hook_steer(setting, messages);
    }
}

/// `read_message`'s answer: the messages read, oldest first, and how to take them.
fn read_answer(read: Vec<agent_hud_platform::steers::Reading>, language: Language) -> Value {
    let messages = read
        .into_iter()
        .map(|reading| json!({"id":reading.id,"text":reading.text}))
        .collect::<Vec<_>>();
    json!({"messages":messages,"note":words::read_note(language)})
}
