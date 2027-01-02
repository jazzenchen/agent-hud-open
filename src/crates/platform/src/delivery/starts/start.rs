//! One start per request identity: its receipt is saved as uncertain before
//! the client is asked, so a retry returns that receipt instead of starting
//! a second session.
use super::*;
use crate::delivery::journal::digest;
use serde_json::json;

enum Launch<'a> {
    Normal,
    Managed,
    Manager(&'a Path),
    SideChat { parent: &'a str, managed: bool },
}

impl SessionStarts {
    pub fn start(&self, request: StartRequest) -> Result<StartReceipt> {
        self.start_with(request, &self.offers)
    }
    /// Starts in one of `offers` instead of the phone's.
    pub fn start_with(&self, request: StartRequest, offers: &[StartOffer]) -> Result<StartReceipt> {
        self.start_as(request, offers, By::default())
    }
    /// Starts for `by`, which is no part of the request: the same request is
    /// one start whoever asks. `start` and `start_with` say nothing of it.
    pub fn start_as(
        &self,
        request: StartRequest,
        offers: &[StartOffer],
        by: By,
    ) -> Result<StartReceipt> {
        self.start_linked(request, offers, by, None)
    }

    /// Carry an existing message id to subscribers without changing request identity.
    pub fn start_linked(
        &self,
        request: StartRequest,
        offers: &[StartOffer],
        by: By,
        message_id: Option<&str>,
    ) -> Result<StartReceipt> {
        self.start_checked(request, offers, by, message_id, Launch::Normal)
    }

    /// A side chat has a parent ID, never a caller-supplied system prompt.
    pub fn start_side_chat(
        &self,
        request: StartRequest,
        offers: &[StartOffer],
        by: By,
        parent: &str,
        managed: bool,
    ) -> Result<StartReceipt> {
        self.start_checked(
            request,
            offers,
            by,
            None,
            Launch::SideChat { parent, managed },
        )
    }

    /// Start through Agent HUD's own writer only. A normal CLI start may
    /// instead use a background job or a one-shot command.
    pub fn start_managed(
        &self,
        request: StartRequest,
        offers: &[StartOffer],
        by: By,
    ) -> Result<StartReceipt> {
        self.start_checked(request, offers, by, None, Launch::Managed)
    }

    /// A stable, host-provisioned working directory for a workspace manager.
    /// This path is never accepted as part of a remote start request.
    pub fn start_manager(
        &self,
        request: StartRequest,
        offers: &[StartOffer],
        by: By,
        folder: &Path,
    ) -> Result<StartReceipt> {
        if !request.folder.is_empty()
            || !crate::delivery::manager_folders::valid(folder, Some(&self.config.home))
        {
            return Err(Failure::Rejected(
                "Invalid manager working directory".into(),
            ));
        }
        self.start_checked(request, offers, by, None, Launch::Manager(folder))
    }

    fn start_checked(
        &self,
        request: StartRequest,
        offers: &[StartOffer],
        by: By,
        message_id: Option<&str>,
        launch: Launch<'_>,
    ) -> Result<StartReceipt> {
        let (managed, manager_folder, parent) = match launch {
            Launch::Normal => (false, None, None),
            Launch::Managed => (true, None, None),
            Launch::Manager(folder) => (true, Some(folder), None),
            Launch::SideChat { parent, managed } => (managed, None, Some(parent)),
        };
        if managed
            && (request.app != Some(StartApp::Cli)
                || request.provider.managed_cli_channel().is_none())
        {
            return Err(Failure::Unsupported(
                "This launch cannot be managed by Agent HUD".into(),
            ));
        }
        if request.provider.abilities().starts == crate::delivery::Starts::Nobody {
            return Err(Failure::Unsupported(format!(
                "Agent HUD does not start {} sessions",
                request.provider.as_str()
            )));
        }
        if !valid_uuid(&request.request_id)
            || request.text.trim().is_empty()
            || request.text.trim_start().starts_with('/')
            || request.text.len() > 1024 * 1024
        {
            return Err(Failure::InvalidInput(
                "Invalid new-session prompt or request identity".into(),
            ));
        }
        let key = receipt_path(&self.receipts, request.provider, &request.request_id);
        // A previously accepted background start must never count as a
        // managed one. Preserve the identity of all ordinary starts.
        let identity = if let Some(parent) = parent {
            serde_json::to_vec(&("side-chat", parent, managed, &request))
        } else if let Some(folder) = manager_folder {
            serde_json::to_vec(&("manager", folder, &request))
        } else if managed {
            serde_json::to_vec(&("managed", &request))
        } else {
            serde_json::to_vec(&request)
        };
        let fingerprint = digest(&identity.map_err(|e| Failure::Protocol(e.to_string()))?);
        if let Ok(bytes) = fs::read(&key) {
            let value: Value =
                serde_json::from_slice(&bytes).map_err(|e| Failure::Protocol(e.to_string()))?;
            if value["fingerprint"] != fingerprint {
                return Err(Failure::IdentityConflict);
            }
            return serde_json::from_value(value["receipt"].clone())
                .map_err(|e| Failure::Protocol(e.to_string()));
        }
        let asked = Asked { by, agent: None };
        check_open(self.access, request.provider, Use::Starts, asked)?;
        let mut request = request;
        // Where it runs, settled once: every later check reads it.
        let desktop = self.runs_in_desktop(&request)?;
        request.app = Some(if desktop {
            StartApp::Desktop
        } else {
            StartApp::Cli
        });
        let way = self
            .launch_way(request.provider, desktop, by)
            .ok_or_else(|| {
                Failure::Unsupported(format!(
                    "No enabled start route for {}",
                    request.provider.as_str()
                ))
            })?;
        let agent_host = way.means == agent_hud_agents::brand::Means::AgentHost;
        let configured = request
            .model
            .as_ref()
            .is_some_and(|model| model.parameters().is_some());
        if configured && !agent_host && request.provider != Provider::Codex {
            return Err(Failure::Unsupported(
                "This client does not take model parameters".into(),
            ));
        }
        let permissions = self.permissions_for(request.provider, way);
        let takes_model = self.model_for(request.provider, desktop, way, by);
        if request.permission.is_none() {
            request.permission = Self::default_for(request.provider, &permissions);
        }
        if let Some(level) = request.permission.as_deref() {
            if !permissions.iter().any(|offered| offered.id == level) {
                return Err(Failure::Unsupported(format!(
                    "A new {} session here cannot start at permission level {level}",
                    request.provider.as_str()
                )));
            }
        }
        if request.provider == Provider::Codex
            && (request.model.is_some() || request.reasoning_effort.is_some())
            && !takes_model
        {
            return Err(Failure::Unsupported(
                "A new Codex thread runs its first message in the model and thinking level of the Codex that takes it from the queue".into(),
            ));
        }
        if request.provider == Provider::Claude && request.model.is_some() && !takes_model {
            return Err(Failure::Unsupported(
                "The Claude desktop app runs a session it takes in in its own model".into(),
            ));
        }
        if let Some(effort) = request.reasoning_effort.as_deref() {
            if !takes_model
                || !way
                    .options
                    .contains(&agent_hud_agents::brand::OptionKind::StartEffort)
            {
                return Err(Failure::Unsupported(format!(
                    "A new {} session cannot choose an independent reasoning effort",
                    request.provider.as_str()
                )));
            }
            if effort.trim().is_empty() {
                return Err(Failure::InvalidInput(
                    "reasoningEffort must be a non-empty string".into(),
                ));
            }
        }
        // AgentHost resolves its own native parameters. For other clients,
        // validating the effort must not discard a chosen speed tier.
        if !agent_host && (configured || request.reasoning_effort.is_some()) {
            let listed = self.models_in(request.provider, request.app)?;
            let selected = listed
                .select(
                    request.model.as_deref(),
                    request.reasoning_effort.as_deref(),
                )
                .map_err(Failure::InvalidInput)?;
            if let Some(models::RequestedModel::Configured { id, parameters }) = &mut request.model
            {
                listed.check_parameters(id, parameters)?;
            } else {
                request.model = selected.model.map(Into::into);
            }
            request.reasoning_effort = selected.reasoning_effort;
        }
        let offer = offers
            .iter()
            .find(|offer| offer.provider == request.provider)
            .ok_or_else(|| match self.missing(request.provider) {
                Some(missing) => Failure::Unavailable(missing.words()),
                None => Failure::Unavailable(
                    "This client currently offers no project or independent task".into(),
                ),
            })?;
        let independent = request.folder.is_empty();
        // Managed workspace analysis and side chats also run as Remote.
        // Only an ordinary launch in a selected project registers a root.
        let register_project = by != By::Agent
            && !independent
            && !managed
            && parent.is_none()
            && way
                .options
                .contains(&agent_hud_agents::brand::OptionKind::RegisterProject);
        let folder = if independent {
            if !offer.without_folder {
                return Err(Failure::Rejected(
                    "Independent tasks are not offered".into(),
                ));
            }
            manager_folder.map(Path::to_owned).unwrap_or_else(|| {
                self.config
                    .task_root
                    .join(request.provider.as_str())
                    .join(&request.request_id)
            })
        } else {
            let known = if by == By::Remote {
                // Resolve again. A stale link must not redirect the launch.
                self.offered_folder(&request.folder)
                    .filter(|name| offer.folders.contains(name))
            } else {
                self.offered_named(&request.folder, &offer.folders)
            }
            .ok_or_else(|| {
                Failure::Rejected("Only an offered project folder may be selected".into())
            })?;
            self.offered_path(&known)
                .filter(|path| path.is_dir())
                .ok_or_else(|| Failure::Unavailable("The offered folder no longer exists".into()))?
        };
        let temporary = independent && manager_folder.is_none();
        if temporary {
            if request.provider == Provider::Claude {
                self.trust_task_folder()?;
            }
        } else if !self.accepts(request.provider, &folder) {
            return Err(Failure::Rejected(
                "The client's workspace trust no longer accepts this folder".into(),
            ));
        }
        let mut catalog_server = None;
        let codex_project = if request.provider == Provider::Codex && !register_project {
            self.codex_start_project(&folder, &request, &mut catalog_server)?
        } else {
            None
        };
        let mut receipt = StartReceipt {
            state: "uncertain".into(),
            reason: Some("Creation attempt recorded; no client identity confirmed".into()),
            ..StartReceipt::blank(request.provider, request.request_id.clone())
        };
        let trace = lifecycle::Trace::new(&request.text, message_id, millis(SystemTime::now()));
        let intent = json!({"fingerprint":fingerprint,"receipt":receipt,"trace":trace});
        {
            use std::io::Write;
            match host::new_file_options().open(&key) {
                Ok(mut file) => {
                    file.write_all(
                        &serde_json::to_vec(&intent)
                            .map_err(|e| Failure::Protocol(e.to_string()))?,
                    )?;
                    file.sync_all()?;
                }
                Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => {
                    let prior: Value = serde_json::from_slice(&fs::read(&key)?)
                        .map_err(|_| Failure::AcceptanceUncertain)?;
                    if prior["fingerprint"] != fingerprint {
                        return Err(Failure::IdentityConflict);
                    }
                    return serde_json::from_value(prior["receipt"].clone())
                        .map_err(|_| Failure::AcceptanceUncertain);
                }
                Err(error) => return Err(error.into()),
            }
        }
        let created = temporary && !folder.exists();
        if temporary {
            private_dir(&folder)?;
        }
        // One engine alone chosen for the agent, which cannot start this:
        // refused with the choice named, never started another way.
        let _starting = lifecycle::starting(&key, request.session_provider());
        let notify = events::starting(&key, &request, by, message_id);
        let result = match request.provider {
            _ if self
                .launch_way(request.provider, desktop, by)
                .is_none_or(|current| !std::ptr::eq(current, way)) =>
            {
                Err(Failure::Unsupported(
                    "The selected start route changed".into(),
                ))
            }
            _ if request.model.is_some() && !takes_model => Err(Failure::Unsupported(format!(
                "{} starts a session in the model it chooses itself",
                request.provider.as_str()
            ))),
            Provider::Claude => self.start_claude(&folder, &request, managed, parent),
            Provider::Codex => self.start_codex(
                &folder,
                &request,
                codex_project.as_ref(),
                parent,
                register_project,
                catalog_server,
            ),
            Provider::Grok if desktop => grok::build::start(&self.config, &folder, &request),
            Provider::Grok => self.start_over_acp(&folder, &request),
            Provider::Antigravity if managed && self.managed_start_available(request.provider) => {
                self.start_over_acp(&folder, &request)
            }
            _ if managed => Err(Failure::Unsupported(
                "This client cannot start a session managed by Agent HUD".into(),
            )),
            Provider::Antigravity => self.start_antigravity(&folder, &request, register_project),
            Provider::DeepSeek => self.start_deepseek(&folder, &request, register_project),
            Provider::Gemini => {
                if request.model.is_some()
                    || !request.folder.is_empty()
                    || request.permission.is_some()
                    || request.reasoning_effort.is_some()
                {
                    Err(Failure::Unsupported(
                        "Gemini Desktop supports independent text sessions only".into(),
                    ))
                } else {
                    crate::delivery::gemini::submit(None, &request.text, None).map(
                        |(session, _)| {
                            let mut result =
                                StartReceipt::blank(Provider::Gemini, request.request_id.clone());
                            result.channel = Some(agent_hud_agents::brand::Means::Accessibility);
                            result.state = "started".into();
                            result.session_id = Some(session);
                            result
                        },
                    )
                }
            }
            Provider::Pi => self.start_pi(&folder, &request, parent),
            Provider::OpenCode => self.start_opencode(&folder, &request),
            provider if self.kap_drives(provider).is_some() => {
                let kap = self.kap_drives(provider).cloned();
                let kap = kap.ok_or_else(|| Failure::Unavailable("Kimi Code".into()))?;
                self.start_over_kap(&kap, &folder, &request)
            }
            provider if provider.over_acp() => self.start_over_acp(&folder, &request),
            Provider::Cursor
            | Provider::Trae
            | Provider::WorkBuddy
            | Provider::ZCode
            | Provider::Qoder
            | Provider::Kimi => Err(Failure::Unsupported(format!(
                "Agent HUD does not start {} sessions",
                request.provider.as_str()
            ))),
        };
        match result {
            // The level it was started in, which the session's mode shows
            // until a message changes it (`LocalClients::permission_mode`).
            Ok(value) => {
                receipt = StartReceipt {
                    permission: value
                        .permission
                        .clone()
                        .or_else(|| request.permission.clone()),
                    ..value
                }
            }
            Err(error) => {
                receipt.state =
                    if matches!(error, Failure::AcceptanceUncertain | Failure::TimedOut) {
                        "uncertain"
                    } else {
                        "rejected"
                    }
                    .into();
                receipt.code = self
                    .refusal_code(request.provider, &error)
                    .map(str::to_owned);
                receipt.words = Some(super::consent::failure_words(&error));
                receipt.reason = Some(error.to_string());
                if created && receipt.state == "rejected" {
                    let _ = fs::remove_dir(&folder);
                }
            }
        }
        atomic_json(
            &key,
            &json!({"fingerprint":fingerprint,"receipt":receipt,"trace":trace}),
        )?;
        lifecycle::changed(
            &key,
            receipt.provider,
            receipt.session_id.as_deref().unwrap_or_default(),
        );
        if let Some(notify) = notify {
            notify(&receipt);
        }
        Ok(receipt)
    }
}

pub(in crate::delivery) fn receipt_path(
    receipts: &Path,
    provider: Provider,
    request_id: &str,
) -> PathBuf {
    receipts.join(format!("start-{provider:?}-{request_id}.json"))
}
/// Replaces a start's receipt and keeps the request fingerprint beside it.
pub(super) fn save_receipt(receipts: &Path, receipt: &StartReceipt) -> Result<()> {
    let key = receipt_path(receipts, receipt.provider, &receipt.request_id);
    let _guard = lifecycle::start_guard();
    let mut value = read_json(&key);
    if !value.is_object() || value["fingerprint"].as_str().is_none() {
        return Err(Failure::Protocol("Start receipt".into()));
    }
    value["receipt"] =
        serde_json::to_value(receipt).map_err(|e| Failure::Protocol(e.to_string()))?;
    atomic_json(&key, &value)?;
    lifecycle::changed(
        &key,
        receipt.provider,
        receipt.session_id.as_deref().unwrap_or_default(),
    );
    Ok(())
}
