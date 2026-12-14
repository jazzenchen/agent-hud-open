//! The person's own words from the HUD: what the clipboard window sends into
//! a Claude Code, Codex, Antigravity, DeepSeek Harness, Pi or OpenCode
//! session, or into a new one of any of them installed here. They go as the
//! person typed them (`PromptForm::Own`), with no label, no reply line and no
//! journal: the person reads the answer in the session itself. They do not
//! need agent messages switched on: the window offers each of these agents
//! the person has turned on in Agent HUD and, where it has one, whose own
//! "Send messages" switch is on (`user_client_off`); a Pi or OpenCode session
//! only while it is open in its client, where Agent HUD's observer hands the
//! words over. Words that go throw the paper plane from the person to the
//! session (`person_flight`).
use super::*;
use agent_hud_core::naming::surfaces::{Category, Surface, AGENT_HUD};

mod start;

/// Whether the clipboard window sends to `client`: by what its brand does.
pub fn offers(client: &str) -> bool {
    agent_hud_platform::brand::takes_the_persons_words(client).unwrap_or(false)
}

/// Where the person's words go: a session there is, or a new one of
/// `client` in `folder` (empty: a task folder of its own).
#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", tag = "kind")]
pub enum UserTarget {
    #[serde(rename_all = "camelCase")]
    Session {
        client: String,
        session_id: String,
        /// A permission mode the person changed the session to, one of the
        /// row's `permissions`; none leaves it as it is.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        permission: Option<String>,
    },
    #[serde(rename_all = "camelCase")]
    New {
        client: String,
        folder: String,
        /// The permission level the person picked, one the start offers
        /// (`starts[].permissions`); none runs in the client's own default.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        permission: Option<String>,
    },
}

impl Messaging {
    /// The sessions the person can send to, newest first, each with whether
    /// it takes words now and why not; and the folders each client starts a
    /// new session in. Only clients the window offers now are there.
    pub fn user_sessions(&mut self, host: &Host<'_>) -> Value {
        self.preferences = Preferences::read(&host.snapshot["settings"]);
        let extras = self.live_extras(host);
        self.sync_targets(host, &extras);
        let language = language(host.snapshot);
        let loaded = self.loaded();
        let offered = |client: &str, what| {
            offers(client)
                && self
                    .user_client_off(client, what, host.snapshot, language)
                    .is_none()
        };
        let mut rows = sessions(host.snapshot)
            .chain(extras.iter())
            .filter(|session| offered(session["source"].as_str().unwrap_or(""), Use::Messages))
            .filter_map(|session| {
                let id = session["id"].as_str().unwrap_or_default();
                let client = session["source"].as_str().unwrap_or_default();
                let (reachable, reason) = self.reachable(
                    (client, id),
                    By::Here,
                    &loaded,
                    (session, host.snapshot),
                    language,
                );
                // A Pi or OpenCode session no running client holds would only
                // keep the words for an hour: not offered.
                if Provider::parse(client).is_some_and(Provider::uses_observer) && reachable != true
                {
                    return None;
                }
                let folder =
                    started_in(session).or_else(|| session["cwd"].as_str().map(Into::into));
                // Its permission mode where Agent HUD set one, and the levels
                // a message from here may change it to now.
                let kind = Provider::parse(client);
                let mode = kind.and_then(|kind| self.clients.permission_mode(kind, id));
                let modes = kind
                    .filter(|kind| self.clients.message_choices(*kind, id, By::Here).permission)
                    .map(|kind| self.starts.permission_levels(kind))
                    .unwrap_or_default();
                Some(json!({
                    "id": id,
                    "client": client,
                    "title": session["title"],
                    "folder": folder.as_deref().or(session["project"].as_str()),
                    // The folder as the start offers write it, to start a
                    // new session beside this one.
                    "startFolder": folder
                        .as_deref()
                        .and_then(|folder| self.starts.offered_folder(folder)),
                    "state": state(session),
                    "reachable": reachable,
                    "reason": reason,
                    "updatedAt": session["updatedAt"],
                    "permission": mode,
                    "permissions": modes,
                }))
            })
            .collect::<Vec<_>>();
        rows.sort_by(|a, b| b["updatedAt"].as_str().cmp(&a["updatedAt"].as_str()));
        let starts = self
            .starts
            .offers_by(&all_sessions(host.snapshot), By::Here)
            .into_iter()
            .filter(|offer| offered(offer.provider.as_str(), Use::Starts))
            .map(|offer| {
                json!({
                    "client": offer.provider.as_str(),
                    "folders": offer.folders,
                    "withoutFolder": offer.without_folder,
                    // Its levels, its default marked (`StartOffer::permissions`).
                    "permissions": offer.permissions,
                })
            })
            .collect::<Vec<_>>();
        json!({"sessions": rows, "starts": starts})
    }

    /// Why the window does not offer `client` now for `what` (messages into
    /// its sessions or starts of new ones), if it does not: the person
    /// turned the agent off in Agent HUD, or its own "Send messages" switch
    /// (Claude Code's and DeepSeek Harness's), or Agent HUD closed it.
    fn user_client_off(
        &self,
        client: &str,
        what: Use,
        snapshot: &Value,
        language: Language,
    ) -> Option<String> {
        if !agent_on(snapshot, client) {
            return Some(words::client_off(language, client));
        }
        if let Some(reason) = self.closed(client, what, By::Here, language) {
            return Some(reason);
        }
        match client {
            "claude" if !self.preferences.claude => Some(CLAUDE_MESSAGES_OFF.into()),
            "deepseek" if !self.preferences.deepseek => Some(DEEPSEEK_MESSAGES_OFF.into()),
            _ => None,
        }
    }

    /// Sends `text` to `target` as the person. Answers `{state, reason,
    /// sessionId}`, `state` being queued, taken, started, uncertain or
    /// refused.
    pub fn user_send(
        &mut self,
        target: &UserTarget,
        text: &str,
        host: &Host<'_>,
        now: i64,
    ) -> Result<Value> {
        self.preferences = Preferences::read(&host.snapshot["settings"]);
        let language = language(host.snapshot);
        if let Some(reason) = check_text(text, language) {
            return Ok(refused(&reason));
        }
        let surface = Surface::new(Category::Desktop, AGENT_HUD);
        match target {
            UserTarget::Session {
                client,
                session_id,
                permission,
            } => self.user_into(
                client,
                session_id,
                permission.as_deref(),
                text,
                &surface,
                host,
                now,
            ),
            UserTarget::New {
                client,
                folder,
                permission,
            } => self.user_start(
                client,
                folder,
                permission.as_deref(),
                text,
                &surface,
                host,
                now,
            ),
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn user_into(
        &mut self,
        client: &str,
        session_id: &str,
        permission: Option<&str>,
        text: &str,
        surface: &Surface,
        host: &Host<'_>,
        now: i64,
    ) -> Result<Value> {
        let language = language(host.snapshot);
        if !offers(client) {
            return Ok(refused(&words::other_client(language)));
        }
        if let Some(reason) = self.user_client_off(client, Use::Messages, host.snapshot, language) {
            return Ok(refused(&reason));
        }
        let mut extras = self.live_extras(host);
        // One the recent list leaves out that the app's index knows (Open #232).
        if find_in_any(host.snapshot, &extras, client, session_id).is_none() {
            let indexed = self.indexed_session(host, Some(client), session_id);
            // An archived one is none the HUD offers.
            extras.extend(indexed.filter(|session| session["archived"] != true));
        }
        self.sync_targets(host, &extras);
        let Some(session) = find_in_any(host.snapshot, &extras, client, session_id) else {
            return Ok(refused(&words::unknown(language)));
        };
        let id = session["id"].as_str().unwrap_or(session_id).to_owned();
        if let (Value::Bool(false), reason) = self.reachable(
            (client, &id),
            By::Here,
            &self.loaded(),
            (session, host.snapshot),
            language,
        ) {
            return Ok(refused(&reason));
        }
        let request = SendRequest {
            provider: provider(client),
            session_id: id.clone(),
            request_id: message_id(),
            text: text.to_owned(),
            form: PromptForm::Own,
            // Into the session's own queue: never into a turn in progress.
            operation: Operation::Enqueue,
            expected_turn_id: None,
            model: None,
            images: Vec::new(),
            permission: permission.map(str::to_owned),
            reasoning_effort: None,
        };
        let asked = Asked {
            by: By::Here,
            agent: Some(client),
        };
        let receipt = self
            .clients
            .send_as(request, asked, std::time::SystemTime::now());
        Ok(match receipt {
            Ok(receipt) => {
                self.clients.delivered(&receipt, surface, now);
                let state = delivered(receipt.state);
                // It waits for a turn's end, as any queued one: no news.
                let reason = receipt.reason.as_deref();
                let reason = reason.filter(|why| *why != delivery::TAKES_OVER_AFTER_TURN);
                if !matches!(state, "refused" | "expired") {
                    (self.fly)(person_flight(
                        &party_any(host.snapshot, &extras, client, &id),
                        false,
                    ));
                }
                json!({
                    "state": state,
                    "reason": reason.map(plain),
                    "sessionId": id,
                })
            }
            Err(error) => refused(&plain(&error.to_string())),
        })
    }
}

/// The folder a Claude Code session was started in, which the window files
/// it under: a `cd` inside the session moves its cwd, but not its log, which
/// Claude keeps in a folder named after the start (every mark but letters
/// and digits as `-`). The cwd or the folder above it that has that name.
fn started_in(session: &Value) -> Option<String> {
    if session["source"] != "claude" {
        return None;
    }
    let cwd = session["cwd"].as_str()?;
    let named = std::path::Path::new(session["logPath"].as_str()?)
        .parent()?
        .file_name()?
        .to_str()?;
    let mark = |path: &str| -> String {
        path.chars()
            .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
            .collect()
    };
    std::path::Path::new(cwd)
        .ancestors()
        .filter_map(|path| path.to_str())
        .find(|path| mark(path) == named)
        .map(Into::into)
}

#[cfg(test)]
mod user_tests {
    use super::*;

    #[test]
    fn a_target_reads_as_the_window_writes_it() {
        let session: UserTarget = serde_json::from_value(json!({
            "kind": "session", "client": "codex", "sessionId": "abc"
        }))
        .unwrap();
        assert_eq!(
            session,
            UserTarget::Session {
                client: "codex".into(),
                session_id: "abc".into(),
                permission: None,
            }
        );
        let new: UserTarget =
            serde_json::from_value(json!({"kind": "new", "client": "claude", "folder": ""}))
                .unwrap();
        assert_eq!(
            new,
            UserTarget::New {
                client: "claude".into(),
                folder: String::new(),
                permission: None,
            }
        );
        // A level the person picked rides along; an older window names none.
        let picked: UserTarget = serde_json::from_value(
            json!({"kind": "new", "client": "claude", "folder": "", "permission": "plan"}),
        )
        .unwrap();
        assert!(
            matches!(picked, UserTarget::New { permission: Some(ref level), .. } if level == "plan")
        );
    }

    #[test]
    fn a_claude_session_is_filed_where_it_started_not_where_it_went() {
        let session = |cwd: &str| {
            json!({
                "source": "claude",
                "cwd": cwd,
                "logPath": "/home/u/.claude/projects/-work-agent-hud-all/f95d.jsonl",
            })
        };
        assert_eq!(
            started_in(&session("/work/agent-hud-all/agent-hud-open/src")).as_deref(),
            Some("/work/agent-hud-all")
        );
        assert_eq!(
            started_in(&session("/work/agent-hud-all")).as_deref(),
            Some("/work/agent-hud-all")
        );
        assert_eq!(started_in(&session("/elsewhere")), None);
        let mut codex = session("/work/agent-hud-all/x");
        codex["source"] = json!("codex");
        assert_eq!(started_in(&codex), None);
    }
}
