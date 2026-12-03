//! A client driven through its ACP server (`delivery::acp`) starts a session
//! through it: the receipt carries the new session's id once the client took
//! its first prompt, and that turn runs on in the server.
use super::*;
use crate::acp::{AcpError, SessionOption};
use crate::delivery::acp::{name, AcpDriver};
use crate::delivery::models;

impl SessionStarts {
    /// The clients driven through their ACP servers, by the driver sends use
    /// (`LocalClients::acp`).
    pub fn with_acp(mut self, acp: Option<AcpDriver>) -> Self {
        self.acp = acp;
        self
    }
    /// Whether a session of `provider` can start over ACP now: its command
    /// line and Agent HUD's ACP helper are there.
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
        let session = acp
            .start(provider, folder, &request.text, &options(request))
            .map_err(|error| match error {
                AcpError::Unsupported(reason) => Failure::Unsupported(reason),
                AcpError::InUse(reason) | AcpError::Failed(reason) => Failure::Unavailable(reason),
                // A session may have started with the words.
                AcpError::Uncertain(_) => Failure::AcceptanceUncertain,
            })?;
        Ok(StartReceipt {
            provider,
            request_id: request.request_id.clone(),
            session_id: Some(session),
            thread_id: None,
            state: "started".into(),
            reason: None,
            job_id: None,
            handoff_pending: false,
        })
    }
}

/// What a start names, as Kimi Code's ACP server names its session options
/// (`configOptions` of `session/new`): `model`, then `thinking`, whose values
/// depend on the model, then `mode`. Each is one the start checked against
/// what Kimi offers (`kimi_models`, `SessionStarts::permission_levels`).
fn options(request: &StartRequest) -> Vec<SessionOption> {
    let option = |id: &str, value: &Option<String>| {
        value.as_ref().map(|value| SessionOption {
            id: id.into(),
            value: value.clone(),
        })
    };
    [
        option("model", &request.model),
        option("thinking", &request.reasoning_effort),
        option("mode", &request.permission),
    ]
    .into_iter()
    .flatten()
    .collect()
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
