//! What each client takes from Agent HUD on this computer, and which of the
//! host's known sessions can take a message.
use super::*;
use std::{borrow::Cow, sync::PoisonError};

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Capability {
    pub provider: Provider,
    pub supported: bool,
    pub operations: Vec<Operation>,
    pub plugin_preparation: bool,
    pub automatic_installation: bool,
    pub notice: String,
}
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReachableTarget {
    pub target: SessionTarget,
    /// None means the native owner/TUI has not been checked. Knowing a thread
    /// identity alone is not evidence that a running client accepts input.
    pub reachable: Option<bool>,
    pub notice: String,
}

impl LocalClients {
    /// Replace the host's existing projection; no disk scan or ingestion is triggered.
    pub fn update_targets(&self, targets: Vec<SessionTarget>) {
        *self.targets.lock().unwrap_or_else(PoisonError::into_inner) = targets;
    }
    /// Adds the sessions not known yet. Unlike `update_targets` it takes none
    /// away, which a send handed over meanwhile may still need.
    pub fn add_targets(&self, targets: Vec<SessionTarget>) {
        let mut known = self.targets.lock().unwrap_or_else(PoisonError::into_inner);
        for target in targets {
            let same = |other: &SessionTarget| {
                other.provider == target.provider && other.session_id == target.session_id
            };
            if !known.iter().any(same) {
                known.push(target);
            }
        }
    }
    pub fn capabilities(&self) -> Vec<Capability> {
        let mut capabilities = self.implemented();
        for capability in &mut capabilities {
            if let Some(rule) = closed_entirely(self.access, capability.provider, Use::Messages) {
                capability.supported = false;
                capability.notice = closed_notice(self.access, rule);
            } else if self.to_started_alone(capability.provider) {
                // Its ACP server takes words alone, into what it started.
                capability.supported = self.sends_to_started(capability.provider);
                if capability.provider != Provider::Grok {
                    capability.notice = "ACP serves sessions started here. Your message can also resume a closed terminal session.".into();
                }
            }
            if capability.supported {
                capability.operations = super::way::operations(self, capability.provider);
                capability.supported = !capability.operations.is_empty();
            }
        }
        capabilities
    }
    /// The routes there is code for, closed or not.
    fn implemented(&self) -> Vec<Capability> {
        vec![
            Capability {
                provider: Provider::Claude,
                supported: true,
                operations: Vec::new(),
                plugin_preparation: true,
                automatic_installation: false,
                notice: "Requires this plugin loaded in the existing session. Input waits for idle, or as a steer goes into the turn in progress after the tool calls under way; slash commands are refused. Cancellation requires a plugin acknowledgement.".into(),
            },
            Capability {
                provider: Provider::Codex,
                supported: codex::SUPPORTED,
                operations: Vec::new(),
                plugin_preparation: false,
                automatic_installation: false,
                notice: "The Codex instance holding the thread runs queued messages after the current turn. Without the desktop app, an idle thread with no owner runs in codex exec. The queue cannot steer or stop a turn. Uncertain submissions are never resent.".into(),
            },
            Capability {
                provider: Provider::Gemini,
                supported: gemini::available(None),
                operations: Vec::new(),
                plugin_preparation: false,
                automatic_installation: false,
                notice: "Gemini Desktop Chat and Task via macOS Accessibility. Keep the window open.".into(),
            },
            Capability {
                provider: Provider::Antigravity,
                supported: true,
                operations: Vec::new(),
                plugin_preparation: false,
                automatic_installation: false,
                notice: antigravity::NOTICE.into(),
            },
            Capability {
                provider: Provider::DeepSeek,
                supported: self.deepseek.is_some(),
                operations: Vec::new(),
                plugin_preparation: true,
                automatic_installation: false,
                notice: "Requires Agent HUD's plugin loaded in the DeepSeek Harness host. Input joins the session's own queue; slash commands are refused. Cancellation requires a plugin acknowledgement.".into(),
            },
            Capability {
                provider: Provider::Grok,
                supported: self.server_ready(Provider::Grok),
                operations: Vec::new(),
                plugin_preparation: false,
                automatic_installation: false,
                notice: "Grok CLI uses its ACP server.".into(),
            },
            hook_capability(Provider::Cursor),
            hook_capability(Provider::Trae),
            hook_capability(Provider::WorkBuddy),
            hook_capability(Provider::ZCode),
            hook_capability(Provider::Qoder),
            hook_capability(Provider::Kimi),
            hook_capability(Provider::Pi),
            hook_capability(Provider::OpenCode),
        ]
    }
    /// Whether DeepSeek Harness session `session_id` has no Agent HUD tools,
    /// as its plugin says: Harness turned them off or could not load them,
    /// so it takes messages but cannot reply.
    pub fn deepseek_without_tools(&self, session_id: &str) -> bool {
        self.deepseek
            .as_ref()
            .is_some_and(|channel| channel.without_tools(session_id, SystemTime::now()))
    }
    /// Whether a message can go into session `session` as it is now: a client
    /// whose plugin takes it has to have the session open.
    pub fn takes_words(&self, provider: Provider, session: &str) -> bool {
        let now = SystemTime::now();
        match provider {
            Provider::Grok => {
                self.refused_by_choice(provider, session, None).is_none()
                    && self.grok_route(session).is_some()
            }
            Provider::Gemini => gemini::available(Some(session)),
            Provider::Claude => {
                self.claude_sessions.owns(session)
                    || ClaudeChannel::new(self.paths.claude_channel.clone())
                        .loaded(now)
                        .contains(session)
                    || self.would_take_over(provider, session)
            }
            Provider::DeepSeek => self
                .deepseek
                .as_ref()
                .is_some_and(|channel| channel.runs(deepseek::bare(session), now)),
            _ => true,
        }
    }
    /// Whether the Claude app only holds this session ready: it takes words
    /// once the person has written in it there.
    pub fn asleep(&self, provider: Provider, session: &str) -> bool {
        provider == Provider::Claude
            && !self.claude_sessions.owns(session)
            && ClaudeChannel::new(self.paths.claude_channel.clone())
                .asleep(session, SystemTime::now())
    }
    pub fn targets(&self, now: SystemTime) -> Vec<ReachableTarget> {
        self.targets_for(now, |_| true)
    }
    /// Check just the requested clients. Reading plugin check-ins must
    /// not also inspect every terminal session on the machine.
    pub fn targets_for(
        &self,
        now: SystemTime,
        include: impl Fn(Provider) -> bool,
    ) -> Vec<ReachableTarget> {
        let selected: Vec<_> = self
            .targets
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .iter()
            .filter(|target| target.parent_id.is_none() && include(target.provider))
            .cloned()
            .collect();
        self.check_targets(now, selected)
    }

    /// Evaluate one caller's snapshot without replacing the targets used by deliveries.
    pub fn check_targets(
        &self,
        now: SystemTime,
        selected: Vec<SessionTarget>,
    ) -> Vec<ReachableTarget> {
        let loaded = ClaudeChannel::new(self.paths.claude_channel.clone()).loaded(now);
        let harness = self
            .deepseek
            .as_ref()
            .map(|channel| channel.loaded(now))
            .unwrap_or_default();
        selected.into_iter()
            .map(|target| {
                let closed = closed_for_all(
                    self.access,
                    target.provider,
                    &target.session_id,
                    Use::Messages,
                );
                let grok = (target.provider == Provider::Grok && closed.is_none())
                    .then(|| self.grok_route(&target.session_id)).flatten();
                let reachable = match target.provider {
                    _ if closed.is_some() => Some(false),
                    Provider::Claude => Some(self.claude_sessions.owns(&target.session_id) || loaded.contains(&target.session_id)),
                    Provider::DeepSeek => {
                        Some(harness.contains(deepseek::bare(&target.session_id)))
                    }
                    Provider::Codex
                        if codex::SUPPORTED
                            && target.thread_id.as_deref().is_some_and(valid_uuid) =>
                    {
                        None
                    }
                    Provider::Codex => Some(false),
                    Provider::Grok => Some(grok.is_some()),
                    Provider::Gemini => Some(gemini::available(Some(&target.session_id))),
                    Provider::Antigravity if self.gemini_antigravity(&target.session_id) => Some(true),
                    Provider::Antigravity
                        if valid_session_id(Provider::Antigravity, &target.session_id) =>
                    {
                        None
                    }
                    Provider::Antigravity => Some(false),
                    provider if provider.uses_hook_channel() => Some(
                        hook_supported_on(provider, crate::os::OS)
                            && valid_session_id(provider, &target.session_id),
                    ),
                    _ => Some(false),
                };
                let notice: Cow<'static, str> = match target.provider {
                    _ if closed.is_some() => Cow::Owned(
                        closed
                            .map(|rule| closed_notice(self.access, rule))
                            .unwrap_or_default(),
                    ),
                    Provider::Claude if self.claude_sessions.owns(&target.session_id) => Cow::Borrowed("Agent HUD manages this Claude Code session"),
                    Provider::Claude if reachable == Some(true) => {
                        Cow::Borrowed("Plugin checked in; submission will wait for idle")
                    }
                    Provider::Claude => {
                        Cow::Borrowed("Plugin is not loaded or its check-in expired")
                    }
                    Provider::DeepSeek if reachable == Some(true) => Cow::Borrowed(
                        "Plugin checked in; the message joins the session's queue",
                    ),
                    Provider::DeepSeek => Cow::Borrowed(
                        "DeepSeek Harness plugin is not loaded or its check-in expired",
                    ),
                    Provider::Gemini => Cow::Borrowed("Gemini Desktop requires window access"),
                    Provider::Codex => Cow::Borrowed(
                        "Known thread; the message goes into Codex's queue",
                    ),
                    Provider::Antigravity if self.gemini_antigravity(&target.session_id) => {
                        Cow::Borrowed("Gemini Desktop · Antigravity · macOS Accessibility")
                    }
                    Provider::Grok => Cow::Borrowed(match grok {
                        Some(agent_hud_agents::brand::Means::Acp) => "Grok CLI accepts messages over ACP",
                        Some(agent_hud_agents::brand::Means::Hooks) => "Grok CLI accepts the next message at the end of this turn",
                        _ => "No Grok CLI session available for delivery",
                    }),
                    Provider::Antigravity if self.to_server(target.provider, &target.session_id) =>
                    {
                        Cow::Borrowed(
                            "The ACP server checks session ownership at submission",
                        )
                    }
                    Provider::Cursor if self.grok_build_session(&target.session_id) => Cow::Borrowed("Grok Build accepts messages through its local agent host"),
                    Provider::Antigravity => Cow::Borrowed(
                        "Known cascade; local language server availability is verified at submission",
                    ),
                    provider
                        if provider.uses_observer()
                            && self.hook_waiting(provider, &target.session_id) =>
                    {
                        Cow::Borrowed("Agent HUD's observer in the session hands it over at once, even while the session is idle")
                    }
                    provider if provider.uses_observer() => Cow::Borrowed(
                        "Waits until the session is open in its client again, whose Agent HUD observer then hands it over",
                    ),
                    provider
                        if provider.uses_hook_channel()
                            && !hook_supported_on(provider, crate::os::OS) =>
                    {
                        Cow::Owned(crate::hooks::unsupported_notice_on(
                            provider.as_str(),
                            crate::os::OS,
                        ))
                    }
                    provider
                        if provider.uses_hook_channel()
                            && self.hook_waiting(provider, &target.session_id) =>
                    {
                        Cow::Borrowed("A rewake hook waits in the session and hands it over at once, even while the session is idle")
                    }
                    provider if provider.has_stop_hook() => Cow::Borrowed(
                        "Waits for the session's own stop hook, which hands it over when one of its turns ends",
                    ),
                    _ => Cow::Borrowed("Unsupported provider"),
                };
                ReachableTarget {
                    target,
                    reachable,
                    notice: notice.into_owned(),
                }
            })
            .collect()
    }

    /// Whether a rewake hook waits in the session now (`hooks::rewake`): its
    /// client then takes a message at once, even while the session is idle.
    pub fn hook_waiting(&self, provider: Provider, session_id: &str) -> bool {
        let data = self.deliveries.as_deref().unwrap_or(&self.paths.receipts);
        if provider.uses_observer() {
            return crate::hooks::mailbox::standing(
                data,
                provider.as_str(),
                session_id,
                SystemTime::now(),
            );
        }
        provider.uses_hook_channel()
            && hook_session_key(provider, session_id)
                .is_some_and(|key| crate::hooks::rewake::standing(data, &key))
    }
}

fn client_hook_supported_on(client: &str, provider: Provider, os: agent_hud_agents::Os) -> bool {
    provider.uses_observer() || crate::hooks::launches_on(client, os)
}

/// Whether `provider`'s hook-channel delivery runs on `os`: observer-backed
/// clients (Pi, OpenCode) run everywhere; hook-backed clients run only where
/// Agent HUD installs their hooks (`hooks::launches_on`).
pub(crate) fn hook_supported_on(provider: Provider, os: agent_hud_agents::Os) -> bool {
    client_hook_supported_on(provider.as_str(), provider, os)
}

/// Whether `client` (an agent id from `agent_hud_agents::ALL`) can receive
/// agent messages on `os`. Shared by `client_features`, delivery capabilities
/// and `list_sessions` reachability so every OS gives one consistent answer.
pub fn takes_messages_on(client: &str, os: agent_hud_agents::Os) -> bool {
    Provider::parse(client).is_some()
        && agent_hud_agents::brand::by_id(client)
            .is_some_and(|b| b.can_on(agent_hud_agents::brand::Can::TurnEnd, os))
}

fn hook_capability(provider: Provider) -> Capability {
    hook_capability_on(provider, crate::os::OS)
}

fn hook_capability_on(provider: Provider, os: agent_hud_agents::Os) -> Capability {
    if !hook_supported_on(provider, os) {
        return Capability {
            provider,
            supported: false,
            operations: Vec::new(),
            plugin_preparation: false,
            automatic_installation: false,
            notice: crate::hooks::unsupported_notice_on(provider.as_str(), os),
        };
    }
    let wakes = wakes_idle(provider.as_str());
    Capability {
        provider,
        supported: true,
        operations: Vec::new(),
        plugin_preparation: false,
        automatic_installation: true,
        notice: if provider.uses_observer() {
            "Queues input for Agent HUD's observer in the client, which hands it to the session as its next prompt at once while the session is open, even when it is idle; a session that is not open takes it once it is opened again."
        } else if wakes {
            "Queues input for the session's own hooks: a rewake hook waiting in the session hands it over at once, even while it is idle; otherwise its stop hook hands it over when one of its turns ends."
        } else {
            "Queues input for the session's own stop hook, which hands it over as the next input when one of its turns ends; an idle session takes it only after its next turn."
        }
        .into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use agent_hud_agents::Os;

    const POSIX_HOOK_PROVIDERS: [Provider; 1] = [Provider::Kimi];

    #[test]
    fn hook_capabilities_match_hook_launch_support_on_every_os() {
        for os in [Os::MacOs, Os::Linux, Os::Windows] {
            let expected = os != Os::Windows;
            for provider in POSIX_HOOK_PROVIDERS {
                let cap = hook_capability_on(provider, os);
                assert_eq!(cap.supported, expected, "{provider:?} on {os:?}");
                assert_eq!(
                    cap.automatic_installation, expected,
                    "{provider:?} on {os:?}"
                );
                assert_eq!(takes_messages_on(provider.as_str(), os), expected);
                if !expected {
                    assert!(cap.notice.contains("Windows"), "{}", cap.notice);
                }
            }
            for provider in [
                Provider::Cursor,
                Provider::Trae,
                Provider::Pi,
                Provider::OpenCode,
                Provider::WorkBuddy,
                Provider::ZCode,
                Provider::Qoder,
            ] {
                let cap = hook_capability_on(provider, os);
                assert!(cap.supported, "{provider:?} on {os:?}");
                assert!(cap.automatic_installation, "{provider:?} on {os:?}");
                assert!(takes_messages_on(provider.as_str(), os));
            }
        }
    }

    #[test]
    fn targets_and_capabilities_agree_on_hook_support_for_current_os() {
        let temp = tempfile::tempdir().unwrap();
        let paths = LocalClientPaths {
            claude_channel: temp.path().join("claude"),
            codex_data: temp.path().join("codex"),
            receipts: temp.path().join("receipts"),
        };
        let targets = POSIX_HOOK_PROVIDERS
            .into_iter()
            .chain([
                Provider::Cursor,
                Provider::Trae,
                Provider::Pi,
                Provider::OpenCode,
                Provider::WorkBuddy,
                Provider::ZCode,
                Provider::Qoder,
            ])
            .map(|provider| SessionTarget {
                provider,
                session_id: format!("{}:s1", provider.as_str()),
                thread_id: None,
                parent_id: None,
            })
            .collect();
        let service = LocalClients::new(paths, targets).unwrap();
        let caps = service.capabilities();
        for row in service.targets(SystemTime::now()) {
            let expected = hook_supported_on(row.target.provider, crate::os::OS);
            let cap = caps
                .iter()
                .find(|cap| cap.provider == row.target.provider)
                .unwrap();
            assert_eq!(cap.supported, expected, "{:?}", row.target.provider);
            assert_eq!(row.reachable, Some(expected), "{:?}", row.target.provider);
            if expected {
                assert_eq!(cap.operations, [Operation::Automatic, Operation::Enqueue]);
            } else {
                assert!(cap.operations.is_empty());
            }
            if !expected {
                assert!(
                    row.notice.contains(crate::hooks::system_name()),
                    "{}",
                    row.notice
                );
            }
        }
    }
}
