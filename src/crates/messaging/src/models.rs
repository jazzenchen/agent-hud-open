//! `list_models`: the models each client offers a session, and which one a
//! session gets when none is named (the client's own choice). And the check
//! a model named on a send or a start goes through before anything is sent.
use super::*;
use agent_hud_platform::delivery::models;

/// The clients whose models may be listed, in the order they are listed.
const ORDER: [&str; 4] = ["claude", "codex", "antigravity", "deepseek"];
/// Those of them with no brand yet; one with a brand is listed where a way
/// of it names the model a new session starts in.
const REST: [&str; 3] = ["codex", "antigravity", "deepseek"];

fn listed(client: &str) -> bool {
    agent_hud_platform::brand::lists_models(client).unwrap_or_else(|| REST.contains(&client))
}

impl Messaging {
    pub(crate) fn models(&self, arguments: &Value, language: Language) -> Result<Value> {
        let clients = match arguments["client"].as_str() {
            None => ORDER
                .into_iter()
                .filter(|client| listed(client))
                .filter(|client| {
                    self.closed(client, Use::Models, By::Agent, language)
                        .is_none()
                })
                .collect(),
            Some(client) if listed(client) => vec![client],
            Some(_) => return Err("client is claude, codex, antigravity or deepseek".into()),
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
                    self.model_per_message(provider)
                        && self
                            .closed(client, Use::Messages, By::Agent, language)
                            .is_none()
                );
                row
            })
            .collect::<Vec<_>>();
        Ok(json!({"clients": rows}))
    }

    /// Whether a message to `provider`'s sessions can name a model here:
    /// its client takes one with each message, and the message does not go
    /// to its ACP server, which takes words alone. With both of
    /// Antigravity's routes on the list is its command line's, for new
    /// sessions, whose names its language server may not know: none then.
    fn model_per_message(&self, provider: Provider) -> bool {
        let by_command_line = provider == Provider::Antigravity && self.starts.agy_starts();
        models::per_message(provider)
            && !self.clients.to_started_alone(provider)
            && !by_command_line
    }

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
        if per_message && !self.model_per_message(provider) {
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
