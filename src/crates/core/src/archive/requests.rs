//! What the windows, the host and agents ask of the archive. The host tells
//! the clients: core only keeps what they are still to be told.
use super::{Doing, InClient, Key, Put, Told, AGAIN_MS};
use crate::{AgentHudCore, LogHead};
use chrono::Utc;
use serde_json::{json, Value};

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

impl AgentHudCore {
    /// The archive's requests; None for any other method.
    pub(crate) fn archive_request(
        &mut self,
        method: &str,
        params: &Value,
    ) -> Option<Result<Value, String>> {
        Some(match method {
            "archived_sessions" => Ok(self.archived_sessions()),
            "archive_candidates" => self.archive_candidates(params),
            "archive_untold" => Ok(self.archive_untold()),
            "archive_sessions" => self.archive_sessions(params),
            "restore_sessions" => self.restore_sessions(params),
            "archive_told" => self.archive_told(params),
            _ => return None,
        })
    }

    /// `{id, source?}` of each session to look up: its row now, and whether
    /// it is put away already. A sub-agent or an id nobody knows is left
    /// out, and named in `unknown`.
    fn archive_candidates(&mut self, params: &Value) -> Result<Value, String> {
        let now = Utc::now().timestamp_millis();
        self.refresh_sessions_revision(now);
        let mut sessions = Vec::new();
        let mut unknown = Vec::new();
        for asked in wanted(params)? {
            let found = self.archivable(asked["source"].as_str(), asked["id"].as_str());
            match found {
                Some((head, away)) => {
                    let mut row = self.archive_row(head, now);
                    row["archived"] = json!(away);
                    sessions.push(row);
                }
                None => unknown.push(asked["id"].clone()),
            }
        }
        Ok(json!({"sessions":sessions,"unknown":unknown}))
    }

    /// The main session `id`, listed or put away here, and whether it is
    /// put away. An id may leave out its client's prefix (`deepseek:`).
    fn archivable(&self, source: Option<&str>, id: Option<&str>) -> Option<(&LogHead, bool)> {
        let id = id.filter(|id| !id.is_empty())?;
        let projection = self.usage_projection.as_ref()?;
        let mut found = self.selected().into_iter().filter(|head| {
            source.is_none_or(|source| head.source == source)
                && (head.id == id
                    || head
                        .id
                        .strip_prefix(head.source.as_str())
                        .and_then(|rest| rest.strip_prefix(':'))
                        == Some(id))
                && head.live.parent_id.is_none()
                && !head.live.is_subagent
                && (projection.lists(head) || projection.put_away(head))
        });
        let head = found.next()?;
        // One id two clients use names neither.
        if found.any(|other| other.source != head.source) {
            return None;
        }
        Some((head, projection.put_away(head)))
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
        shown
    }

    /// `sessions`: `{id, source, passes, asking}`, with whether its client
    /// can be told (`passes`) and whether it is the one that asked.
    fn archive_sessions(&mut self, params: &Value) -> Result<Value, String> {
        let now = Utc::now().timestamp_millis();
        self.refresh_sessions_revision(now);
        let mut puts = Vec::new();
        for asked in wanted(params)? {
            let Some((head, _)) = self.archivable(asked["source"].as_str(), asked["id"].as_str())
            else {
                continue;
            };
            let shown = self.archive_row(head, now);
            let in_turn = head.live.turns.back().is_some_and(|turn| turn.running)
                && matches!(shown["state"].as_str(), Some("running" | "waiting"));
            puts.push(Put {
                source: head.source.clone(),
                id: head.id.clone(),
                at_ms: now,
                doing: match in_turn {
                    _ if asked["asking"] == true => Doing::Asking,
                    true => Doing::Working,
                    false => Doing::Idle,
                },
                back: false,
                client: match asked["passes"] == true {
                    true => InClient::Waiting,
                    false => InClient::No,
                },
                tried_ms: 0,
                seen: false,
                shown,
            });
        }
        if puts.is_empty() {
            return Err(crate::l10n::tr("This session can't be archived"));
        }
        self.archive.put(puts)?;
        self.lists_changed()
    }

    fn restore_sessions(&mut self, params: &Value) -> Result<Value, String> {
        let keys = wanted(params)?.iter().filter_map(key).collect::<Vec<Key>>();
        self.archive.bring_back(&keys)?;
        self.lists_changed()
    }

    /// `sessions`: `{source, id, archived, told}`, what came of telling each
    /// one's client.
    fn archive_told(&mut self, params: &Value) -> Result<Value, String> {
        let answers = wanted(params)?
            .iter()
            .filter_map(|answer| {
                let told = serde_json::from_value::<Told>(answer["told"].clone()).ok()?;
                Some((key(answer)?, answer["archived"].as_bool()?, told))
            })
            .collect::<Vec<_>>();
        self.archive.told(&answers, Utc::now().timestamp_millis())?;
        self.lists_changed()
    }

    fn lists_changed(&mut self) -> Result<Value, String> {
        self.usage_projection = None;
        self.render_snapshot()
    }

    /// The sessions whose clients are to be told now: `archived` true to
    /// archive, false to restore. `later`: others are told once they are due.
    fn archive_untold(&self) -> Value {
        let now = Utc::now().timestamp_millis();
        let owed = self.archive.rows.values().filter(|put| put.owed());
        let (due, later): (Vec<_>, Vec<_>) = owed.partition(|put| now - put.tried_ms >= AGAIN_MS);
        let due = due
            .iter()
            .map(|put| json!({"source":put.source,"id":put.id,"archived":!put.back}));
        json!({"sessions":due.collect::<Vec<_>>(),"later":!later.is_empty()})
    }

    /// What is put away, the latest first.
    fn archived_sessions(&self) -> Value {
        let mut puts = self.archive.away().collect::<Vec<_>>();
        puts.sort_by(|a, b| b.at_ms.cmp(&a.at_ms).then_with(|| a.key().cmp(&b.key())));
        let rows = puts
            .iter()
            .map(|put| {
                let mut row = put.shown.clone();
                row["source"] = json!(put.source);
                row["id"] = json!(put.id);
                row["archivedAt"] = crate::iso(put.at_ms);
                row["inClient"] = json!(put.client);
                row
            })
            .collect::<Vec<_>>();
        json!({"sessions":rows})
    }

    /// What the snapshot says of the archive: how many are put away, whether
    /// a client is still to be told of one, and a number that changes with it.
    pub(crate) fn archive_facts(&self) -> Value {
        json!({
            "total": self.archive.away().count(),
            "untold": self.archive.rows.values().any(Put::owed),
            "revision": self.archive.revision(),
        })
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
