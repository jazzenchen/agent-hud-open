//! What the directory answers: every listed session, a page at a time and
//! in few words each, so a list of every age stays light; and one session
//! in full, with its children.
use super::{came_from, excerpt, opened, State};
use crate::{
    iso, metering, presentation::Presentation, session_breakdown::Family,
    sessions::search::FoldedQuery, snapshot::wall_clock_ms, AgentHudCore, LogHead, UsageProjection,
};
use agent_hud_agents::sessions::Link;
use serde_json::{json, Map, Value};
use std::{
    collections::HashMap,
    hash::{DefaultHasher, Hash, Hasher},
};

/// How many sessions one page holds at most.
const PAGE: u64 = 2_000;

/// Whether a log is an agent's at work for another session.
fn child(head: &LogHead) -> bool {
    head.live.is_subagent || head.live.parent_id.is_some()
}

fn identity(row: &Value) -> (&str, &str) {
    (
        row["source"].as_str().unwrap_or_default(),
        row["id"].as_str().unwrap_or_default(),
    )
}

/// Covers the whole list before paging. New messages and title changes
/// leave both the order and the revision alone.
fn membership_revision(rows: &[(i64, Value)]) -> String {
    let mut hash = DefaultHasher::new();
    for (_, row) in rows {
        identity(row).hash(&mut hash);
        row["folder"]
            .as_str()
            .or_else(|| row["cwd"].as_str())
            .hash(&mut hash);
    }
    format!("{:016x}", hash.finish())
}

impl AgentHudCore {
    pub(super) fn membership_ready(&self) -> bool {
        self.listed_once
            && self.indexing_run.is_none()
            && self.database.is_some()
            && self.storage_issue.is_none()
            && self.historical_reads().next().is_none()
    }

    /// Only these sessions can be listed or read as workspace evidence.
    pub(super) fn directory_root(
        &self,
        head: &LogHead,
        projection: &UsageProjection,
    ) -> Option<State> {
        if !projection.counts_as_session(head) || child(head) || self.is_claude_project_worker(head)
        {
            return None;
        }
        let state = projection.directory.state(&head.path);
        state.visible().then_some(state)
    }

    // A short managed turn can finish before the watcher reports its new
    // rollout. Hint the regular collector rather than waiting for a full walk.
    fn remind_new_codex(&mut self, id: &str) {
        if id.len() != 36 || !id.bytes().all(|b| b.is_ascii_hexdigit() || b == b'-') {
            return;
        }
        let now = chrono::Local::now();
        let today = now.date_naive();
        let previous = (now - chrono::Duration::minutes(10)).date_naive();
        let suffix = format!("-{id}.jsonl");
        for (root, source) in &self.provider_roots {
            if *source != "codex" || !root.ends_with("sessions") {
                continue;
            }
            for date in std::iter::once(today).chain((previous != today).then_some(previous)) {
                let folder = root.join(date.format("%Y/%m/%d").to_string());
                if let Ok(files) = std::fs::read_dir(folder) {
                    if let Some(file) = files.flatten().find(|f| {
                        let name = f.file_name();
                        let name = name.to_string_lossy();
                        name.starts_with("rollout-") && name.ends_with(&suffix)
                    }) {
                        self.remind_paths(vec![file.path()]);
                        return;
                    }
                }
            }
        }
    }

    /// The sessions the directory lists, the latest first. `before`, in
    /// milliseconds, leaves out those active since, which the reader has
    /// from the lists of the last days. Those lists hold what its agent's
    /// own leaves out as well, so `unlisted` names such sessions active
    /// since `held` (`before`, unless given), as far back as the lists go.
    /// `search` finds these too, of any age. A child is no row of its own:
    /// its parent says how many it has. A `membership` request gets null
    /// until the first listing and historical reads are complete, then a
    /// stable order and a revision common to all pages.
    pub(crate) fn session_directory(&mut self, params: &Value) -> Result<Value, String> {
        let membership = params["membership"] == true;
        if membership && !self.membership_ready() {
            return Ok(Value::Null);
        }
        let now = wall_clock_ms();
        self.refresh_sessions_revision(now);
        let before = params["before"].as_i64();
        let held = params["held"].as_i64().or(before);
        let search = FoldedQuery::new(params["search"].as_str().unwrap_or(""));
        let offset = params["offset"].as_u64().unwrap_or(0) as usize;
        let limit = params["limit"].as_u64().unwrap_or(500).clamp(1, PAGE) as usize;
        let projection = self.usage_projection.as_ref().expect("just prepared");
        let presentation = self.presentation(now);
        let logs = self.selected();
        let family = membership.then(|| Family::new(&logs));
        let mut children = HashMap::<(&str, &str), usize>::new();
        for head in &logs {
            if let Some(parent) = head.live.parent_id.as_deref() {
                if projection.counts_as_session(head) && !head.gone {
                    *children.entry((&head.source, parent)).or_default() += 1;
                }
            }
        }
        let mut unlisted = Vec::new();
        let mut rows = Vec::<(i64, Value)>::new();
        for head in &logs {
            let Some(state) = self.directory_root(head, projection) else {
                continue;
            };
            let at = presentation.activity_at(head, None).unwrap_or(0);
            let later = before.is_some_and(|before| at >= before);
            // The overlap with recent records is intentional. Keep the marker
            // for readers that label sessions omitted by the client.
            if state == State::Unlisted && search.is_empty() && held.is_some_and(|held| at >= held)
            {
                unlisted.push(json!({"source":head.source,"id":head.id}));
            }
            if later || !self.session_matches(&search, head) {
                continue;
            }
            let many = children.get(&(head.source.as_str(), head.id.as_str()));
            let mut row =
                self.directory_row(head, at, state, many.copied().unwrap_or(0), &presentation);
            if let Some(family) = &family {
                row["stamp"] = json!(excerpt::stamp(&family.own(head)));
                // A later prompt can move activity days beyond the command
                // that started the session. Use the indexed timestamp only.
                if let Some(first) = head
                    .prompts
                    .first
                    .as_ref()
                    .and_then(|p| p.at)
                    .or_else(|| head.live.started_at())
                {
                    row["firstAt"] = json!(first);
                }
            }
            rows.push((at, row));
        }
        for mut extra in self.directory_extras(now) {
            let at = extra["at"].as_i64().unwrap_or(0);
            let words = ["id", "source", "title", "cwd", "client"].map(|key| extra[key].as_str());
            if before.is_none_or(|before| at < before) && search.matches_any(words) {
                if membership {
                    // A transcript arriving later always changes this stamp.
                    extra["stamp"] = json!(format!("unlogged-{at}"));
                }
                rows.push((at, extra));
            }
        }
        for (_, row) in &mut rows {
            self.agent_projects.mark(row);
        }
        if membership {
            rows.sort_by(|(_, a), (_, b)| identity(a).cmp(&identity(b)));
        } else {
            rows.sort_by(|(at, a), (other, b)| {
                // A search returns a capped result. Rank before the cutoff.
                let rank = |row: &Value| !search.is_empty() && row["agentProject"] != true;
                rank(a)
                    .cmp(&rank(b))
                    .then_with(|| other.cmp(at))
                    .then_with(|| identity(a).cmp(&identity(b)))
            });
        }
        let revision = membership.then(|| membership_revision(&rows));
        let total = rows.len();
        let sessions = rows.into_iter().map(|(_, row)| row);
        let sessions = sessions.skip(offset).take(limit).collect::<Vec<_>>();
        let next = offset + sessions.len();
        let mut page = json!({
            "kind": "sessionDirectory",
            "sessions": sessions,
            "total": total,
            "nextOffset": (next < total).then_some(next),
            "unlisted": unlisted,
        });
        if let Some(revision) = revision {
            page["offset"] = json!(offset);
            page["revision"] = json!(revision);
        }
        Ok(page)
    }

    /// One session in few words: what is absent is not so.
    fn directory_row(
        &self,
        head: &LogHead,
        at: i64,
        state: State,
        children: usize,
        presentation: &Presentation<'_>,
    ) -> Value {
        let projection = self.usage_projection.as_ref();
        let title = projection.and_then(|kept| kept.titles.get(&head.id));
        let title = title.unwrap_or(&head.title);
        let mut row = Map::new();
        let mut put = |key: &str, value: Value| {
            row.insert(key.to_owned(), value);
        };
        put("source", json!(head.source));
        put("id", json!(head.id));
        put("title", json!(title));
        put("at", json!(at));
        if let Some(cwd) = &head.cwd {
            put("cwd", json!(cwd));
        }
        if let Some(folder) = head.listed_folder() {
            put("folder", json!(folder));
        }
        let client = head.client.as_deref();
        if let Some(name) = crate::naming::clients::client_name(&head.source, client) {
            put("client", json!(name));
        }
        put("surface", json!(presentation.kept_by(head).tag()));
        if let Some(above) = came_from(&self.own_lists, &head.source, &head.id) {
            match above.link {
                Link::SideChat => put("sideChatOf", json!(above.id)),
                _ => put("startedBy", json!(above.id)),
            }
            if above.source != head.source {
                put("startedBySource", json!(above.source));
            }
        }
        if children > 0 {
            put("children", json!(children));
        }
        if state != State::Listed {
            put("state", json!(state.name()));
        }
        if head.gone {
            put("text", json!("gone"));
        }
        Value::Object(row)
    }

    /// The sessions no log holds: those only hooks tell of, and the Claude
    /// app's Project conversations, as the lists show them.
    fn directory_extras(&self, now: i64) -> Vec<Value> {
        let mut rows = Vec::new();
        if self.hook_events.revision() != 0 {
            let known = self.known_sessions();
            rows.extend(
                self.hook_events
                    .extra_sessions(now, 30, &known)
                    .into_iter()
                    .map(|row| self.protect_claude_project_extra(row))
                    .filter(|row| self.agent_on(row["source"].as_str().unwrap_or(""))),
            );
        }
        if self.client_on(agent_hud_agents::split::CLAUDE_DESKTOP) {
            rows.extend(self.claude_project_rows(now));
        }
        rows.into_iter()
            .map(|row| {
                let at = ["lastMessageAt", "updatedAt"]
                    .iter()
                    .find_map(|key| row[*key].as_str().and_then(metering::date_ms));
                json!({
                    "source": row["source"], "id": row["id"], "title": row["title"],
                    "at": at.unwrap_or(0), "cwd": row["cwd"], "client": row["client"],
                    "surface": row["surface"],
                })
            })
            .collect()
    }

    /// One session, whatever its age and wherever it stands: its row as the
    /// lists give it, its state, who has it open, what may be done with it
    /// (`can`), what archiving it does in its agent besides (`takes`), how
    /// that agent is asked about it (`asked`), and its children. None of one
    /// nobody knows.
    pub(crate) fn session_entry(&mut self, params: &Value) -> Result<Value, String> {
        let id = params["id"].as_str().ok_or("Session ID is required")?;
        let source = params["source"].as_str();
        let now = wall_clock_ms();
        self.refresh_sessions_revision(now);
        let projection = self.usage_projection.as_ref().expect("just prepared");
        let logs = self.selected();
        let own = |head: &&&LogHead| {
            head.id == id
                && source.is_none_or(|source| head.source == source)
                && projection.counts_as_session(head)
        };
        let Some(head) = logs.iter().find(own).copied() else {
            if source == Some("codex") && !self.logs.values().any(|head| head.id == id) {
                self.remind_new_codex(id);
            }
            return Ok(Value::Null);
        };
        let state = projection.directory.state(&head.path);
        let active = Self::active_subagents(&logs, now);
        let family = crate::session_breakdown::Family::new(&logs);
        let currency = self.deepseek_account_currency();
        let working = active.get(&(head.source.as_str(), id)).copied();
        let row = self.titled_session(head, now, working, &family, currency.as_deref());
        let presentation = self.presentation(now);
        let mut children = logs
            .iter()
            .copied()
            .filter(|log| {
                log.source == head.source
                    && log.live.parent_id.as_deref() == Some(id)
                    && projection.counts_as_session(log)
                    && !log.gone
            })
            .map(|log| {
                let at = presentation.activity_at(log, None).unwrap_or(0);
                let mut row = self.directory_row(log, at, State::Listed, 0, &presentation);
                row["state"] = json!(presentation.session_state(log, None));
                row["parentId"] = json!(id);
                if log.live.list_under_parent && projection.directory.lists(log) {
                    row["listUnderParent"] = json!(true);
                }
                (at, row)
            })
            .collect::<Vec<_>>();
        children.sort_by_key(|(at, _)| std::cmp::Reverse(*at));
        let archived_at = self.archived_at(head, state, &mut HashMap::new());
        let mut entry = json!({
            "session": row,
            "state": state.name(),
            "archivedAt": archived_at.map(iso),
            "text": if head.gone { "gone" } else { "here" },
            "holder": opened(&head.source, id, &self.claude_desktop.processes).json(),
            "can": if child(head) { Value::Null } else { self.may(head, state) },
            "children": children.into_iter().map(|(_, row)| row).collect::<Vec<_>>(),
        });
        if !child(head) {
            entry["asked"] = self.asked_as(head);
            entry["takes"] = self.archive_takes(head, now);
            self.say_where(head, state, &mut entry);
        }
        Ok(entry)
    }
}
