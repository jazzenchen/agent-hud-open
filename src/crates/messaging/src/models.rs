//! `list_models`: the models each client offers a session, and which one a
//! session gets when none is named (the client's own choice). And the check
//! a model named on a send or a start goes through before anything is sent.
use super::*;
use agent_hud_platform::delivery::models;

/// The clients whose models may be listed, in the order they are listed.
pub(super) fn clients() -> impl Iterator<Item = &'static str> {
    Provider::ALL
        .into_iter()
        .map(Provider::as_str)
        .filter(|client| listed(client))
}
/// Whether `client`'s models are listed: where a way of its brand names
/// the model a new session starts in.
fn listed(client: &str) -> bool {
    agent_hud_platform::brand::lists_models(client).unwrap_or(false)
}

impl Discovery {
    pub(crate) fn models(&self, arguments: &Value, language: Language) -> Result<Value> {
        let clients = match arguments["client"].as_str() {
            None => clients()
                .filter(|client| {
                    self.closed(client, Use::Models, By::Agent, language)
                        .is_none()
                })
                .collect(),
            Some(client) if listed(client) => vec![client],
            Some(_) => {
                return Err(format!(
                    "Choose a client from {}",
                    clients().collect::<Vec<_>>().join(", ")
                ))
            }
        };
        let rows = clients
            .into_iter()
            .map(|client| {
                if let Some(reason) = self.closed(client, Use::Models, By::Agent, language) {
                    return json!({"client":client,"reason":reason,"atStart":false,"reasoningEffortAtStart":false,"perMessage":false});
                }
                let provider = provider(client);
                let mut row = match self.starts.models(provider) {
                    Ok(listed) => {
                        let mut row = json!({
                            "default": listed.default,
                            "models": listed.models,
                            "aliases": listed.aliases,
                        });
                        if let Some(effort) = listed.default_reasoning_effort {
                            row["defaultReasoningEffort"] = json!(effort);
                        }
                        row
                    }
                    Err(error) => json!({"reason": plain(&error.to_string())}),
                };
                row["client"] = json!(client);
                row["atStart"] = json!(self.starts.model_at_start(provider));
                row["reasoningEffortAtStart"] = json!(self.starts.effort_at_start(provider));
                row["perMessage"] = json!(
                    model_per_message(&self.starts, &self.clients, provider)
                        && self
                            .closed(client, Use::Messages, By::Agent, language)
                            .is_none()
                );
                row
            })
            .collect::<Vec<_>>();
        Ok(json!({"clients": rows}))
    }
}

/// Whether a message to `provider`'s sessions can name a model here:
/// the selected route must also accept a model. When Antigravity defaults to the CLI, its
/// model ids cannot be sent to a desktop conversation.
fn model_per_message(starts: &SessionStarts, clients: &LocalClients, provider: Provider) -> bool {
    let agy_cli = provider == Provider::Antigravity
        && (starts.agy_starts() || clients.to_started_alone(provider));
    models::per_message(provider) && !agy_cli
}

impl Messaging {
    /// The model `arguments` names for `client`, as the client names it:
    /// None when none is named; a refusal when the client cannot take one
    /// here (`per_message` for a send) or offers none by that name.
    pub(crate) fn named_model(
        &self,
        client: &str,
        arguments: &Value,
        per_message: bool,
        language: Language,
    ) -> std::result::Result<Option<String>, String> {
        let Some(value) = arguments.get("model") else {
            return Ok(None);
        };
        let provider = provider(client);
        let Some(asked) = value
            .as_str()
            .map(str::trim)
            .filter(|model| !model.is_empty())
        else {
            return if per_message {
                Ok(None)
            } else {
                Err("model must be a non-empty string when it is given".into())
            };
        };
        // Before its models are asked for: for Antigravity that starts `agy`.
        if per_message {
            if let Some(reason) = self.closed(client, Use::Messages, By::Agent, language) {
                return Err(reason);
            }
        }
        if per_message && !model_per_message(&self.starts, &self.clients, provider) {
            return Err(words::model_per_message(language, client));
        }
        if !per_message && !self.starts.model_at_start(provider) {
            return Err(words::model_at_start(language, client));
        }
        let listed = self
            .starts
            .models(provider)
            .map_err(|error| words::models_unread(language, client, &plain(&error.to_string())))?;
        listed
            .resolve(asked)
            .map(Some)
            .ok_or_else(|| words::unknown_model(language, client, asked))
    }
}
