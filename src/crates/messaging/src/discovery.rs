//! A single discovery surface for the live targets and the indexed session list.
use super::*;
use agent_hud_platform::brand::model;

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase", deny_unknown_fields)]
struct Filters {
    client: Option<String>,
    scope: Option<String>,
    search: Option<String>,
    project: Option<String>,
    parent_id: Option<String>,
    agent_prioritized: Option<bool>,
    roots_only: Option<bool>,
    deliverable: Option<bool>,
    limit: Option<usize>,
    offset: usize,
}

impl Messaging {
    pub(super) fn list(
        &self,
        caller: Option<&Caller>,
        args: &Value,
        host: &Host<'_>,
        extras: &[Value],
    ) -> Result<Value> {
        let filters: Filters = serde_json::from_value(args.clone()).map_err(|e| e.to_string())?;
        let limit = filters.limit.unwrap_or(100);
        if !(1..=200).contains(&limit) {
            return Err("limit must be between 1 and 200".into());
        }
        let prioritize = filters.agent_prioritized.unwrap_or(true);
        let language = language(host.snapshot);
        let loaded = self.loaded();
        let row = |session: &Value| {
            let id = session["id"].as_str()?;
            let client = session["source"].as_str()?;
            let own = caller.is_some_and(|caller| {
                same_identity((&caller.client, &caller.session_id), (client, id))
            });
            let (available, code, message) = if own {
                (json!(false), "self", words::to_self(language))
            } else if !self.preferences.enabled || !agent_on(host.snapshot, client) {
                (
                    json!(false),
                    delivery::undelivered::MESSAGES_OFF,
                    words::agents_off(language, client),
                )
            } else if !session["parentId"].is_null() {
                (json!(false), reason::SUB_AGENT, words::child(language))
            } else if session["archived"] == true && session["restores"] != true {
                (json!(false), "archived", words::still_archived(language))
            } else if let Some(why) = self.never_reached(client, id, language) {
                (json!(false), reason::UNSUPPORTED, why)
            } else {
                self.route(
                    (client, id),
                    By::Agent,
                    &loaded,
                    (session, host.snapshot),
                    language,
                )
            };
            if filters
                .deliverable
                .is_some_and(|filter| available != filter)
            {
                return None;
            }
            let status = match available.as_bool() {
                Some(true) => "available",
                Some(false) => "unavailable",
                None => "unknown",
            };
            let engine = session["clientId"].as_str().unwrap_or(client);
            let app = model::of_engine(engine)
                .and_then(|b| b.engine(engine))
                .map(|e| e.kind);
            let (steerable, steer_reason) = if available == false {
                (false, message.clone())
            } else {
                self.steerable(client, id, session, &loaded, language)
            };
            Some(json!({
                "id":id,"client":client,"app":app,"title":session["title"],
                "project":session["cwd"].as_str().or(session["project"].as_str()),
                "state":state(session),"model":session["model"].as_str().filter(|model| !model.is_empty()),
                "delivery":{"status":status,"reason":(available != true).then_some(code),"message":message},
                "steerable":steerable,"steerReason":steer_reason,
                "self":own,"updatedAt":session["updatedAt"],
            }))
        };
        let indexed = !self.preferences.enabled
            || filters.scope.as_deref().unwrap_or("recent") != "recent"
            || filters.parent_id.is_some()
            || filters.roots_only == Some(false);
        let (rows, next) = if indexed {
            if host.snapshot["settings"]["hudTools"] != true {
                return Err(
                    "Indexed sessions require HUD tools. Enable them in Agent HUD settings.".into(),
                );
            }
            let mut query = args.clone();
            let fields = query.as_object_mut().unwrap();
            fields.remove("deliverable");
            fields.insert("agentPrioritized".into(), json!(prioritize));
            if let Some(client) = fields.remove("client") {
                fields.insert("source".into(), client);
            }
            let page = (host.query)("sessions", query)?;
            let items = page["items"].as_array().ok_or("Missing indexed sessions")?;
            // This is the index's offset, even when no session on this page takes a message.
            (
                items.iter().filter_map(row).collect::<Vec<_>>(),
                page["nextOffset"].clone(),
            )
        } else {
            let search = filters
                .search
                .as_deref()
                .unwrap_or("")
                .trim()
                .to_lowercase();
            let project = filters
                .project
                .as_deref()
                .map(agent_hud_core::projects::normalize);
            let mut recent = sessions(host.snapshot)
                .chain(extras)
                .filter(|s| {
                    filters.client.as_ref().is_none_or(|c| s["source"] == *c)
                        && (args.get("project").is_none()
                            || agent_hud_core::projects::project_id(
                                s["cwd"].as_str().or(s["project"].as_str()),
                            ) == project)
                        && (search.is_empty()
                            || ["id", "source", "title", "model", "cwd", "project"]
                                .iter()
                                .filter_map(|key| s[key].as_str())
                                .any(|value| value.to_lowercase().contains(&search)))
                })
                .collect::<Vec<_>>();
            recent.sort_by_key(|s| {
                (
                    prioritize && s["agentProject"] != true,
                    std::cmp::Reverse(s["updatedAt"].as_str()),
                )
            });
            let mut rows = recent
                .into_iter()
                .filter_map(row)
                .skip(filters.offset)
                .take(limit + 1)
                .collect::<Vec<_>>();
            let next = (rows.len() > limit).then(|| filters.offset + limit);
            rows.truncate(limit);
            (rows, json!(next))
        };
        let mut result = json!({"sessions":rows,"nextOffset":next});
        if self.preferences.enabled {
            result["startFolders"] = Value::Object(self.start_folders(host));
            result["passLimit"] = json!(self.preferences.limit);
            result["sendsAs"] = json!(if self.preferences.as_user {
                "user"
            } else {
                "labelled"
            });
        }
        Ok(result)
    }
}
