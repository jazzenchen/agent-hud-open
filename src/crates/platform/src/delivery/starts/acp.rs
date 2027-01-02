//! A client driven through its ACP server (`delivery::acp`) starts a session
//! through it: the receipt carries the new session's id once the client took
//! its first prompt, and that turn runs on in the server.
use super::*;
use crate::acp::AcpError;
use crate::delivery::acp::{name, AcpDriver};
use crate::delivery::models;
use agent_hud_agents::acp::Asked;
use agent_hud_core::l10n::tr;

impl SessionStarts {
    /// The clients driven through their ACP servers, by the driver sends use
    /// (`LocalClients::acp`).
    pub fn with_acp(mut self, acp: Option<AcpDriver>) -> Self {
        self.acp = acp;
        self
    }
    /// Whether a session of `provider` can start over ACP now: its command
    /// line and Agent HUD's ACP helper are there.
    /// The receipt of a session started another way than through
    /// `provider`'s ACP server, which says so, and always why: the session
    /// it starts can do less, and nobody chose that.
    pub(super) fn without_acp(
        &self,
        provider: Provider,
        receipt: Result<StartReceipt>,
    ) -> Result<StartReceipt> {
        let mut receipt = receipt?;
        if receipt.state == "started" && receipt.reason.is_none() {
            let why = match &self.acp {
                // Whoever put this app together gave its starts no driver.
                None => tr!("This app was not set up to drive ACP servers."),
                Some(acp) => acp.why_not(provider).unwrap_or_else(|| {
                    tr!("Agent HUD does not drive Antigravity's ACP server on this system.")
                }),
            };
            receipt.reason = Some(tr!(
                "Started without Antigravity's ACP server, so this session can't ask you to approve anything and takes no later messages. {{why}}",
                why = why
            ));
        }
        Ok(receipt)
    }
    /// Whether `provider`'s server was refused as older than is driven, so
    /// that nothing went to it and another way may start the session.
    pub(super) fn acp_server_is_old(&self, provider: Provider) -> bool {
        self.acp.as_ref().is_some_and(|acp| acp.is_old(provider))
    }
    pub(super) fn starts_over_acp(&self, provider: Provider) -> bool {
        self.acp.as_ref().is_some_and(|acp| acp.ready(provider))
    }
    pub(super) fn start_over_acp(
        &self,
        folder: &Path,
        request: &StartRequest,
    ) -> Result<StartReceipt> {
        let provider = request.provider;
        let acp = self.acp.as_ref().ok_or_else(|| {
            Failure::Unavailable(format!("Agent HUD does not drive {} here", name(provider)))
        })?;
        let asked = Asked {
            model: request.model.as_deref(),
            effort: request.reasoning_effort.as_deref(),
            permission: request.permission.as_deref(),
        };
        let (session, unnoted) =
            crate::delivery::acp::prompt(provider, &request.text, &request.images)
                .and_then(|prompt| acp.start(provider, folder, prompt, &asked))
                .map_err(|error| match error {
                    AcpError::Unsupported(reason) | AcpError::Old(reason) => {
                        Failure::Unsupported(reason)
                    }
                    AcpError::InUse(reason)
                    | AcpError::Failed(reason)
                    | AcpError::SignedOut(reason) => Failure::Unavailable(reason),
                    // A session may have started with the words.
                    AcpError::Uncertain(_) => Failure::AcceptanceUncertain,
                })?;
        Ok(StartReceipt {
            channel: Some(agent_hud_agents::brand::Means::Acp),
            code: None,
            words: None,
            provider,
            request_id: request.request_id.clone(),
            session_id: Some(session),
            thread_id: None,
            turn_id: None,
            state: "started".into(),
            reason: unnoted,
            job_id: None,
            handoff_pending: false,
            permission: None,
        })
    }
}

/// Kimi Code's models, as its settings list them (`~/.kimi-code/config.toml`):
/// each `[models."<id>"]` with its `display_name` and the thinking levels it
/// supports (`support_efforts`, `default_effort`); `default_model` is its own
/// choice. The ids are what its ACP server's `model` option takes.
pub(crate) fn kimi_models(home: &Path) -> Result<models::Models> {
    let file = home.join(".kimi-code/config.toml");
    let text = std::fs::read_to_string(&file)
        .map_err(|_| Failure::Unavailable("Kimi Code's settings were not found".into()))?;
    let settings: toml_edit::DocumentMut = text
        .parse()
        .map_err(|_| Failure::Protocol("Kimi Code's settings could not be read".into()))?;
    let text_of =
        |item: Option<&toml_edit::Item>| item.and_then(|item| item.as_str()).map(str::to_owned);
    let mut list = Vec::new();
    if let Some(table) = settings.get("models").and_then(|item| item.as_table_like()) {
        for (id, row) in table.iter() {
            let Some(row) = row.as_table_like() else {
                continue;
            };
            let efforts = row
                .get("support_efforts")
                .and_then(|item| item.as_array())
                .map(|efforts| {
                    efforts
                        .iter()
                        .filter_map(|effort| effort.as_str())
                        .map(|effort| models::ReasoningEffort {
                            id: effort.into(),
                            name: effort.into(),
                            description: None,
                        })
                        .collect::<Vec<_>>()
                });
            list.push(models::Model {
                id: id.to_owned(),
                name: text_of(row.get("display_name")).unwrap_or_else(|| id.to_owned()),
                quota: None,
                supported_reasoning_efforts: efforts.filter(|efforts| !efforts.is_empty()),
                parameters: None,
                default_reasoning_effort: text_of(row.get("default_effort")),
            });
        }
    }
    Ok(models::Models {
        provider: Provider::Kimi,
        default: text_of(settings.get("default_model")),
        default_reasoning_effort: None,
        models: list,
        aliases: false,
    })
}
