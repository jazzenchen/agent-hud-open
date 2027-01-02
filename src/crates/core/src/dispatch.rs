//! The local runtime's requests: one method per thing a window, the menu bar
//! or MCP asks the core for.
use super::*;

impl AgentHudCore {
    pub fn request(&mut self, method: &str, params: Value) -> Result<Value, String> {
        self.reload_preferences()?;
        if let Some(answer) = self.archive_request(method, &params) {
            return answer;
        }
        match method {
            "snapshot" => {
                self.collect();
                self.render_if_changed(&params)
            }
            "request_snapshot" => self.render_if_changed(&params),
            "reminder_snapshot" => {
                self.read_reminded_logs();
                self.render_if_changed(&params)
            }
            "answer_request" => {
                let id = params["id"].as_str().ok_or("Request ID is required")?;
                let value = params.get("decision").ok_or("Decision is required")?;
                let decision = value
                    .as_str()
                    .map(|kind| json!({"kind":kind}))
                    .unwrap_or_else(|| value.clone());
                let now = Utc::now().timestamp_millis();
                // A Claude desktop question's answer goes into its session
                // first; a refusal leaves the card waiting with the reason.
                self.answer_desktop_ask(id, &decision, now)?;
                // Origin is notification metadata only. Never pass it to the agent.
                let by = if params["answeredBy"] == "phone" {
                    "phone"
                } else {
                    "hud"
                };
                self.requests.answer_by(id, &decision, now, by)?;
                Ok(json!({"kind":"ack"}))
            }
            "reindex" => self.reindex(),
            "refresh" => {
                self.reads.listing.note_changes(None);
                self.snapshot()
            }
            "statistics" => self.statistics(params),
            "price_list" => self.price_list(),
            "usage_buckets" => self.usage_buckets(params),
            "quota_history" => self.quota_history(params),
            "plan_value" => self.plan_value(params),
            "set_setting" => {
                let key = params["key"].as_str().ok_or("Setting key is required")?;
                let value = params.get("value").ok_or("Setting value is required")?;
                // While a save waits for the account reader, another agent's
                // page can submit a map based on the same previous snapshot.
                // Apply only its own choice. Older clients replace the map.
                if let ("quotaSource" | "quotaReading", Some(provider)) =
                    (key, params.get("provider"))
                {
                    let id = provider.as_str().ok_or("Quota provider is required")?;
                    let choice = value.get(id).ok_or("Quota choice is required")?;
                    let mut next = self.settings[key].as_object().cloned().unwrap_or_default();
                    next.insert(id.to_owned(), choice.clone());
                    self.apply_setting(key, &Value::Object(next))?;
                } else {
                    self.apply_setting(key, value)?;
                }
                if key == agent_hud_agents::account::quota_reading::SETTING {
                    use agent_hud_agents::account::{quota_reading, QuotaReading};
                    for facts in agent_hud_agents::ACCOUNTS
                        .iter()
                        .filter(|p| p.live_web_only)
                    {
                        if quota_reading::level(&self.settings[key], facts.id) == QuotaReading::Off
                        {
                            self.forget_live_web(facts.id);
                        }
                    }
                }
                self.render_snapshot()
            }
            // The picture behind the app's windows is a file beside settings;
            // only its short name goes into settings and the snapshot.
            "set_background_image" => {
                let image = params["image"].as_str().ok_or("A picture is required")?;
                self.set_background_image(image)?;
                self.render_snapshot()
            }
            "clear_background_image" => {
                self.clear_background_image()?;
                self.render_snapshot()
            }
            "background_image" => self.background_image(),
            // An API profile renamed, merged into an account or another
            // profile the person knows to be the same, or set apart again.
            "set_api_profile" => {
                let id = params["id"].as_str().ok_or("API profile is required")?;
                let key = crate::snapshot::apis::SETTING;
                let next = crate::snapshot::apis::changed(&self.settings[key], id, &params)?;
                let previous = std::mem::replace(&mut self.settings[key], next);
                if let Err(error) = self.save() {
                    self.settings[key] = previous;
                    return Err(error);
                }
                self.render_snapshot()
            }
            "set_provider" => {
                let id = params["id"].as_str().ok_or("Provider ID is required")?;
                if agent_hud_agents::split::agent_of(id).is_none() {
                    return Err("Provider ID is not in the supported client inventory".into());
                }
                let enabled = params["enabled"]
                    .as_bool()
                    .ok_or("enabled must be a boolean")?;
                if self.set_client(id, enabled) {
                    self.usage_projection = None;
                    self.meters.view = None;
                }
                self.save()?;
                if !enabled {
                    self.forget_live_web(id);
                }
                // A request never reads sources; the next collection pass
                // reads a newly enabled client's logs.
                self.render_snapshot()
            }
            "sessions" => self.sessions(params),
            "session_directory" => self.session_directory(&params),
            "session_entry" => self.session_entry(&params),
            "session_transcript" => self.session_transcript(&params),
            "session_excerpt" => self.session_excerpt(&params),
            "session_detail" => self.session_detail(params),
            _ => Err(format!("{method} is not supported by the local runtime")),
        }
    }
}
