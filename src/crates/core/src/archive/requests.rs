//! What the host asks of the archive, for the windows, the page and agents.
//! The host asks the agents: core keeps what they are still to do.
use super::{Came, Doing, InClient, Key, Put};
use crate::{directory::State, sessions::search::FoldedQuery, AgentHudCore, LogHead};
use chrono::Utc;
use serde_json::{json, Value};
use std::{
    collections::HashMap,
    hash::{Hash, Hasher},
};

/// What a row of the archive shows of its session.
const SHOWN: [&str; 7] = [
    "title",
    "client",
    "cwd",
    "project",
    "model",
    "lastMessageAt",
    "navigationTarget",
];
/// How many archived sessions one answer holds unless told otherwise.
const PAGE: u64 = 100;

impl AgentHudCore {
    /// The archive's requests; None for any other method.
    pub(crate) fn archive_request(
        &mut self,
        method: &str,
        params: &Value,
    ) -> Option<Result<Value, String>> {
        Some(match method {
            "archived_sessions" => Ok(self.archived_sessions(params)),
            "archive_candidates" => self.archive_candidates(params),
            "archive_untold" => Ok(self.archive_untold()),
            "archive_sessions" => self.archive_sessions(params),
            "restore_sessions" => self.restore_sessions(params),
            "archive_told" => self.archive_told(params),
            _ => return None,
        })
    }

    /// Whether the selected log is a main session's, which alone is archived.
    fn is_main(&self, head: &LogHead) -> bool {
        let projection = self.usage_projection.as_ref();
        projection.is_some_and(|kept| kept.counts_as_session(head))
            && !head.gone
            && head.live.parent_id.is_none()
            && !head.live.is_subagent
            && !self.is_claude_project_worker(head)
    }

    fn state_of(&self, head: &LogHead) -> State {
        let projection = self.usage_projection.as_ref();
        projection.map_or(State::Listed, |kept| kept.directory.state(&head.path))
    }

    /// Every archived main session.
    fn archived_heads(&self) -> impl Iterator<Item = (&LogHead, State)> {
        let selected = self.selected().into_iter();
        selected
            .map(|head| (head, self.state_of(head)))
            .filter(|(head, state)| state.archived() && self.is_main(head))
    }

    /// What the snapshot says of the archive: how many sessions it has,
    /// whether an agent is still to be asked about one, and a number that
    /// changes with it.
    pub(crate) fn archive_facts(&self) -> Value {
        let (mut total, mut revision) = (0usize, 0u64);
        for (head, state) in self.archived_heads() {
            let mut hash = std::collections::hash_map::DefaultHasher::new();
            (&head.source, &head.id).hash(&mut hash);
            let kept = self.kept_here(head, state);
            kept.map(|put| (put.client, &put.said)).hash(&mut hash);
            revision = revision.wrapping_add(hash.finish());
            total += 1;
        }
        json!({
            "total": total,
            "untold": self.archive.rows.values().any(Put::owed),
            // JavaScript counts exactly to 53 bits.
            "revision": revision >> 11,
        })
    }

    /// What Agent HUD keeps of an archived session itself; None where its
    /// own agent archived it.
    fn kept_here(&self, head: &LogHead, state: State) -> Option<&Put> {
        let put = (state == State::PutAway).then(|| self.archive.kept(head))?;
        put
    }

    /// `{limit, search, sources}`: the archived main sessions, the latest
    /// archived first, and how many there are (`total`). One whose agent
    /// does not say when it archived it stands where its last message puts
    /// it. `sources` leaves out the sessions of any other agent.
    fn archived_sessions(&mut self, params: &Value) -> Value {
        let now = Utc::now().timestamp_millis();
        self.refresh_sessions_revision(now);
        let limit = params["limit"].as_u64().unwrap_or(PAGE) as usize;
        let search = FoldedQuery::new(params["search"].as_str().unwrap_or_default());
        let sources = params["sources"].as_array();
        let mut times = HashMap::new();
        let mut rows = self
            .archived_heads()
            .filter(|(head, _)| {
                sources.is_none_or(|of| of.iter().any(|source| *source == *head.source))
                    && self.session_matches(&search, head)
            })
            .map(|(head, state)| {
                let at = self.archived_at(head, state, &mut times);
                (at, at.or(head.last_message_at()).or(head.updated_at), head)
            })
            .collect::<Vec<_>>();
        rows.sort_unstable_by(|(_, a, one), (_, b, other)| {
            let name = |head: &LogHead| (head.source.clone(), head.id.clone());
            b.cmp(a).then_with(|| name(one).cmp(&name(other)))
        });
        let total = rows.len();
        let rows = rows.into_iter().take(limit).map(|(at, _, head)| {
            let mut row = self.archive_row(head, now);
            row["archivedAt"] = at.map_or(Value::Null, crate::iso);
            row
        });
        json!({"sessions":rows.collect::<Vec<_>>(),"total":total})
    }

    /// When a session that stands so (`state`) was archived, where Agent HUD
    /// or its agent knows. `times` keeps what each agent's own database says
    /// (`OwnLists::archived_times`), by its folder.
    pub(crate) fn archived_at(
        &self,
        head: &LogHead,
        state: State,
        times: &mut HashMap<std::path::PathBuf, HashMap<String, i64>>,
    ) -> Option<i64> {
        match state {
            State::PutAway => self.archive.kept(head).map(|put| put.at_ms),
            State::Archived(Some(at)) => Some(at),
            State::Archived(None) => {
                let log = head.origin_path.as_ref().unwrap_or(&head.path);
                let home = self.own_lists.archive_home(&head.source, log)?;
                let known = times
                    .entry(home.to_path_buf())
                    .or_insert_with(|| self.own_lists.archived_times(&head.source, home));
                known.get(&head.id).copied()
            }
            _ => None,
        }
    }

    /// `{id, source?}` of each session to look up: its row now, whether it is
    /// archived already, and what archiving it does in its agent. A sub-agent
    /// or an id nobody knows is left out, and named in `unknown`.
    fn archive_candidates(&mut self, params: &Value) -> Result<Value, String> {
        let now = Utc::now().timestamp_millis();
        self.refresh_sessions_revision(now);
        let mut sessions = Vec::new();
        let mut unknown = Vec::new();
        for asked in wanted(params)? {
            match self.archivable(asked["source"].as_str(), asked["id"].as_str()) {
                Some(head) => {
                    let mut row = self.archive_row(head, now);
                    row["asked"] = self.asked_as(head);
                    row["takes"] = self.archive_takes(head, now);
                    sessions.push(row);
                }
                None => unknown.push(asked["id"].clone()),
            }
        }
        Ok(json!({"sessions":sessions,"unknown":unknown}))
    }

    /// The main session `id`, listed or archived. An id may leave out its
    /// client's prefix (`deepseek:`).
    fn archivable(&self, source: Option<&str>, id: Option<&str>) -> Option<&LogHead> {
        let id = id.filter(|id| !id.is_empty())?;
        let mut found = self.selected().into_iter().filter(|head| {
            source.is_none_or(|source| head.source == source)
                && (head.id == id
                    || head
                        .id
                        .strip_prefix(head.source.as_str())
                        .and_then(|rest| rest.strip_prefix(':'))
                        == Some(id))
                && self.is_main(head)
                && self.state_of(head) != State::Deleted
        });
        let head = found.next()?;
        // One id two clients use names neither.
        if found.any(|other| other.source != head.source) {
            return None;
        }
        Some(head)
    }

    fn archive_row(&self, head: &LogHead, now: i64) -> Value {
        let mut row = self.presentation(now).session(head, None);
        let titles = self.usage_projection.as_ref().map(|kept| &kept.titles);
        if let Some(title) = titles.and_then(|titles| titles.get(&head.id)) {
            row["title"] = json!(title);
        }
        let mut shown = json!({"id":head.id,"source":head.source,"state":row["state"]});
        for key in SHOWN {
            shown[key] = row[key].take();
        }
        let state = self.state_of(head);
        shown["archived"] = json!(state.archived());
        // Who archives it there, by name: one of its agent's clients alone,
        // where that is so.
        let agent = agent_hud_agents::by_id(&head.source);
        let named = agent.and_then(|agent| Some(agent.sessions?.archive.done_by(agent)));
        shown["archiver"] = json!(named.unwrap_or(head.source.as_str()));
        self.say_where(head, state, &mut shown);
        shown
    }

    /// Adds to `row` where an archived session is archived (`inClient`): by
    /// its own agent, or why here, with what that agent said (`said`), and
    /// whether it can be restored from here.
    pub(crate) fn say_where(&self, head: &LogHead, state: State, row: &mut Value) {
        if !state.archived() {
            return;
        }
        row["inClient"] = match self.kept_here(head, state) {
            Some(put) => {
                if let Some(said) = &put.said {
                    row["said"] = json!(said);
                }
                json!(put.client)
            }
            None => json!("archived"),
        };
        row["restores"] = json!(self.may(head, state)["restore"]);
    }

    /// `sessions`: `{id, source, asking}`, with whether it is the one that
    /// asked. They leave the lists at once, and their agents are still to
    /// archive them, unless the person chose Agent HUD alone (`hereOnly`).
    fn archive_sessions(&mut self, params: &Value) -> Result<Value, String> {
        let now = Utc::now().timestamp_millis();
        self.refresh_sessions_revision(now);
        let client = match params["hereOnly"] == true {
            true => InClient::No,
            false => InClient::Waiting,
        };
        let mut known = false;
        let mut puts = Vec::new();
        for asked in wanted(params)? {
            let head = self.archivable(asked["source"].as_str(), asked["id"].as_str());
            known |= head.is_some();
            let Some(head) = head.filter(|head| !self.state_of(head).archived()) else {
                continue;
            };
            let state = self.presentation(now).session_state(head, None);
            let in_turn = head.live.turns.back().is_some_and(|turn| turn.running)
                && matches!(state, "running" | "waiting");
            puts.push(Put {
                source: head.source.clone(),
                id: head.id.clone(),
                at_ms: now,
                doing: match in_turn {
                    _ if asked["asking"] == true => Doing::Asking,
                    true => Doing::Working,
                    false => Doing::Idle,
                },
                client,
                said: None,
                tried_ms: 0,
                tries: 0,
            });
        }
        if !known {
            return Err(crate::l10n::tr("This session can't be archived"));
        }
        for (source, id) in self.archive.put(puts)? {
            self.island_events.archived(&source, &id);
        }
        self.lists_changed()
    }

    /// Lists sessions again that Agent HUD alone has archived. One its own
    /// agent archived is that agent's to restore.
    fn restore_sessions(&mut self, params: &Value) -> Result<Value, String> {
        let keys = wanted(params)?.iter().filter_map(key).collect::<Vec<Key>>();
        self.archive.forget(&keys)?;
        self.lists_changed()
    }

    /// `sessions`: `{source, id, archived, came, …}`, what came of asking
    /// each one's agent to archive it, or to restore it.
    fn archive_told(&mut self, params: &Value) -> Result<Value, String> {
        let answers = wanted(params)?
            .iter()
            .filter_map(|answer| {
                let came = serde_json::from_value::<Came>(answer.clone()).ok()?;
                Some((key(answer)?, answer["archived"].as_bool()?, came))
            })
            .collect::<Vec<_>>();
        self.archive.told(answers, Utc::now().timestamp_millis())?;
        self.lists_changed()
    }

    fn lists_changed(&mut self) -> Result<Value, String> {
        self.usage_projection = None;
        self.render_snapshot()
    }

    /// The sessions whose agents are to archive them now, as those are asked
    /// about them (`asked_as`). `later`: in how many milliseconds the next
    /// one is due.
    fn archive_untold(&mut self) -> Value {
        let now = Utc::now().timestamp_millis();
        self.refresh_sessions_revision(now);
        let owed = self.archive.rows.values().filter(|put| put.owed());
        let (due, later): (Vec<_>, Vec<_>) = owed.partition(|put| put.due() <= now);
        let due = due.iter().map(
            |put| match self.archivable(Some(&put.source), Some(&put.id)) {
                Some(head) => self.asked_as(head),
                None => json!({"source":put.source,"id":put.id}),
            },
        );
        let later = later.iter().map(|put| put.due() - now).min();
        json!({"sessions":due.collect::<Vec<_>>(),"later":later})
    }
}

fn wanted(params: &Value) -> Result<&Vec<Value>, String> {
    let sessions = params["sessions"].as_array();
    sessions.ok_or_else(|| "sessions must be a list".to_owned())
}

fn key(session: &Value) -> Option<Key> {
    Some((
        session["source"].as_str()?.to_owned(),
        session["id"].as_str()?.to_owned(),
    ))
}
