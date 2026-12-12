//! Sessions an agent proposes to archive (`archive_sessions`): one card lists
//! them with the agent's reason, and nothing is archived before the person
//! confirms it. The card is a question of the calling session's, so it shows
//! wherever that session's questions do, a phone included; the HUD draws the
//! list, where the person may leave some out.
//!
//! The call answers once the person does, or after `WAIT` says they still
//! have it; the same call again then waits on the same card. What a person
//! declined is not asked of them again for `DECLINED`.
use super::Archiver;
use agent_hud_runtime::l10n::tr;
use serde_json::{json, Value};
use std::{
    collections::BTreeSet,
    sync::{Arc, Condvar, Mutex, PoisonError},
    time::{Duration, Instant},
};

/// The tool agents call.
pub(super) const TOOL: &str = "archive_sessions";
/// The most sessions one card lists.
const MOST: usize = 200;
/// How long a call waits for the person: its relay gives up at 40 seconds.
const WAIT: Duration = Duration::from_secs(25);
/// How long the same proposal is answered as it was, with no new card.
const DECLINED: Duration = Duration::from_secs(600);
/// How much of a reason a card shows.
const REASON: usize = 500;
/// How many sessions the question names, for a phone: it reads no list, and
/// its records have a size.
const NAMED: usize = 20;
/// How much of a title the question shows.
const NAME: usize = 60;
/// The card's one question, as its answers are keyed.
const QUESTION: &str = "archive";

/// The sessions of a proposal, with the one that made it.
type Asked = (String, String, BTreeSet<(String, String)>);

#[derive(Default)]
pub(super) struct Proposals {
    kept: Mutex<Vec<Proposal>>,
    changed: Condvar,
}

struct Proposal {
    asked: Asked,
    /// What the tool answers once the person has, and since when.
    answer: Option<(Value, Instant)>,
}

/// The tool, as the relay lists it with agent messages.
pub(crate) fn tool() -> Value {
    json!({"name":TOOL,"readOnly":false,
        "description":"Propose sessions to archive in Agent HUD, such as finished ones the user wants out of the way. Use it only when the user asked for it. The user sees the whole list with your reason on one card and confirms it once, and may leave some out; nothing is archived before that. An archived session leaves Agent HUD's lists on this computer, on the web page and on the phone, and can be restored there; its conversation is kept, and it comes back by itself when something new happens in it. Codex, DeepSeek Harness and Kimi Code archive it in their own lists too; the Claude app, Claude Code and the other clients do not, so there it is archived in Agent HUD only. It never stops, closes or deletes a session. Pass all of them in one call, not one by one. The answer's state is archived (sessions lists each with inClient: archived, waiting while its client has it in use or does not run, or no for Agent HUD only; leftOut lists those the user left out), declined, or waitsForUser when the user has not answered yet: calling again with the same sessions waits on the same card. After declined, do not propose the same sessions again unless the user asks.",
        "inputSchema":{"type":"object","properties":{
            "sessions":{"type":"array","items":{"type":"string"},"minItems":1,"maxItems":MOST,"description":"The ids of main sessions, from list_sessions or hud_sessions. Your own may be among them."},
            "reason":{"type":"string","description":"Why, in a few words the user reads on the card, in the user's language."}},
            "required":["sessions","reason"],"additionalProperties":false}})
}

impl Archiver {
    /// Whether a host tool's call is this one's.
    pub(crate) fn answers(params: &Value) -> bool {
        params["name"] == TOOL
    }

    /// One call of the tool: `{arguments, caller}`.
    pub(crate) fn propose(self: &Arc<Self>, params: &Value) -> Result<Value, String> {
        let arguments = &params["arguments"];
        let ids = arguments["sessions"]
            .as_array()
            .filter(|ids| (1..=MOST).contains(&ids.len()))
            .ok_or_else(|| format!("sessions must list 1 to {MOST} session ids"))?;
        let caller = &params["caller"];
        let (Some(client), Some(session)) =
            (caller["client"].as_str(), caller["sessionId"].as_str())
        else {
            return Err("Agent HUD could not tell which session is calling, so it cannot show the user who asks".into());
        };
        // The caller's own id as the lists have it, its client's prefix too.
        let own = json!({"sessions":[{"source":client,"id":session}]});
        let own = self.core("archive_candidates", own)?;
        let session = own["sessions"][0]["id"].as_str().unwrap_or(session);
        let wanted = ids.iter().map(|id| json!({"id":id})).collect::<Vec<_>>();
        let found = self.core("archive_candidates", json!({"sessions":wanted}))?;
        let rows = found["sessions"].as_array().cloned().unwrap_or_default();
        let (already, rows): (Vec<_>, Vec<_>) =
            rows.into_iter().partition(|row| row["archived"] == true);
        let asked: Asked = (client.into(), session.into(), keys(&rows));
        let with_rest = |mut answer: Value| {
            answer["unknown"] = found["unknown"].clone();
            answer["alreadyArchived"] = already.iter().map(|row| row["id"].clone()).collect();
            answer
        };
        if let Some(answer) = self.proposals.answered(&asked) {
            return Ok(with_rest(answer));
        }
        if rows.is_empty() {
            return Ok(with_rest(json!({"state":"nothingToArchive"})));
        }
        if self.proposals.add(&asked) {
            let reason = arguments["reason"].as_str().unwrap_or_default().trim();
            let reason = reason.chars().take(REASON).collect::<String>();
            if let Err(error) = self.ask(&asked, rows, &reason) {
                self.proposals.drop(&asked);
                return Err(error);
            }
        }
        let answer = self.proposals.wait(&asked, WAIT);
        Ok(with_rest(
            answer.unwrap_or_else(|| json!({"state":"waitsForUser"})),
        ))
    }

    /// Puts the card up, and archives what the person confirms on it.
    fn ask(self: &Arc<Self>, asked: &Asked, rows: Vec<Value>, reason: &str) -> Result<(), String> {
        let rows = rows
            .into_iter()
            .map(|mut row| {
                let source = row["source"].as_str().unwrap_or_default().to_owned();
                row["passes"] = json!(self.passes(&source));
                row
            })
            .collect::<Vec<_>>();
        let id = format!("archive:{}", uuid::Uuid::new_v4().simple());
        let now = chrono::Utc::now().timestamp_millis();
        let card = card((&asked.0, &asked.1), &rows, reason, now);
        let ticket = self
            .requests
            .register_native(id, card, now)
            .ok_or("The card could not be shown")?;
        let (archiver, asked) = (Arc::clone(self), asked.clone());
        std::thread::Builder::new()
            .name("agenthud-archive-card".into())
            .spawn(move || {
                let decision = ticket.response.recv().ok().flatten();
                let answer = archiver.decided(&asked, &rows, decision.as_ref());
                archiver.proposals.answer(&asked, answer);
            })
            .map(drop)
            .map_err(|error| error.to_string())
    }

    /// Does what the person decided, and says what the agent hears of it.
    fn decided(&self, asked: &Asked, rows: &[Value], decision: Option<&Value>) -> Value {
        let chosen = match chosen(rows, decision) {
            Choice::Archive(chosen) => chosen,
            Choice::Declined(said) => return json!({"state":"declined","userSaid":said}),
        };
        let left = rows
            .iter()
            .filter(|row| !chosen.contains(row))
            .map(|row| row["id"].clone())
            .collect::<Vec<_>>();
        let sessions = json!(chosen);
        let standing = self
            .put_away(&sessions, Some((&asked.0, &asked.1)))
            .and_then(|()| self.standing(&sessions));
        match standing {
            Ok(rows) => {
                let rows = rows.iter().map(
                    |row| json!({"id":row["id"],"title":row["title"],"inClient":row["inClient"]}),
                );
                json!({"state":"archived","sessions":rows.collect::<Vec<_>>(),"leftOut":left})
            }
            Err(reason) => json!({"state":"failed","reason":reason}),
        }
    }
}

impl Proposals {
    /// The answer the person gave to the same proposal, while it stands.
    fn answered(&self, asked: &Asked) -> Option<Value> {
        let mut kept = self.lock();
        kept.retain(|proposal| {
            let answered = proposal.answer.as_ref();
            answered.is_none_or(|(_, at)| at.elapsed() < DECLINED)
        });
        let same = kept.iter().find(|proposal| &proposal.asked == asked)?;
        same.answer.as_ref().map(|(answer, _)| answer.clone())
    }
    /// True where no card asks the same already.
    fn add(&self, asked: &Asked) -> bool {
        let mut kept = self.lock();
        if kept.iter().any(|proposal| &proposal.asked == asked) {
            return false;
        }
        kept.push(Proposal {
            asked: asked.clone(),
            answer: None,
        });
        true
    }
    fn drop(&self, asked: &Asked) {
        self.lock().retain(|proposal| &proposal.asked != asked);
    }
    fn answer(&self, asked: &Asked, answer: Value) {
        for proposal in self.lock().iter_mut() {
            if &proposal.asked == asked {
                proposal.answer = Some((answer.clone(), Instant::now()));
            }
        }
        self.changed.notify_all();
    }
    fn wait(&self, asked: &Asked, wait: Duration) -> Option<Value> {
        let until = Instant::now() + wait;
        let mut kept = self.lock();
        loop {
            let same = kept.iter().find(|proposal| &proposal.asked == asked)?;
            if let Some((answer, _)) = &same.answer {
                return Some(answer.clone());
            }
            let left = until.saturating_duration_since(Instant::now());
            if left.is_zero() {
                return None;
            }
            kept = self
                .changed
                .wait_timeout(kept, left)
                .unwrap_or_else(PoisonError::into_inner)
                .0;
        }
    }
    fn lock(&self) -> std::sync::MutexGuard<'_, Vec<Proposal>> {
        self.kept.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

fn keys(rows: &[Value]) -> BTreeSet<(String, String)> {
    let text = |value: &Value| value.as_str().unwrap_or_default().to_owned();
    rows.iter()
        .map(|row| (text(&row["source"]), text(&row["id"])))
        .collect()
}

enum Choice {
    Archive(Vec<Value>),
    /// With what the person wrote instead, if anything.
    Declined(Option<String>),
}

/// What the person chose: the HUD's card names the sessions, any other
/// answers the question.
fn chosen(rows: &[Value], decision: Option<&Value>) -> Choice {
    let Some(decision) = decision else {
        return Choice::Declined(None);
    };
    if decision["kind"] == "archive" {
        let named = keys(decision["sessions"].as_array().map_or(&[], Vec::as_slice));
        let rows = rows.iter().filter(|row| {
            let own = keys(std::slice::from_ref(row));
            own.is_subset(&named)
        });
        return Choice::Archive(rows.cloned().collect());
    }
    let answer = &decision["answers"][QUESTION];
    let said = answer["custom"].as_str().map(str::trim);
    let said = said.filter(|said| !said.is_empty()).map(str::to_owned);
    match answer["selected"][0] == archive_label() && said.is_none() {
        true => Choice::Archive(rows.to_vec()),
        false => Choice::Declined(said),
    }
}

fn archive_label() -> String {
    tr("Archive")
}

/// The card: the list for the HUD to draw (`archive`), and the same as a
/// question with two answers for a phone or a page that draws no list.
fn card((client, session): (&str, &str), rows: &[Value], reason: &str, now: i64) -> Value {
    let agent = agent_hud_runtime::agent_name(client).unwrap_or(client);
    let title = agent_hud_runtime::l10n::tr!(count = rows.len(), "Archive {{count}} sessions");
    let list = rows.iter().take(NAMED).map(|row| {
        let name = row["title"].as_str().filter(|title| !title.is_empty());
        let name = name.map_or_else(|| tr("Untitled session"), str::to_owned);
        format!("• {}", name.chars().take(NAME).collect::<String>())
    });
    let more = rows.len().saturating_sub(NAMED);
    let more = (more > 0).then(|| agent_hud_runtime::l10n::tr!("+{{number}} more", number = more));
    let question = std::iter::once(reason.to_owned())
        .filter(|reason| !reason.is_empty())
        .chain(list)
        .chain(more)
        .collect::<Vec<_>>()
        .join("\n");
    json!({
        "source": client,
        "client": client,
        "vendor": agent,
        "sessionId": session,
        "title": title,
        "summary": title,
        "toolName": TOOL,
        "kind": "question",
        "hudOnly": true,
        "input": "",
        "detail": null,
        "cwd": null,
        "createdAt": chrono::DateTime::from_timestamp_millis(now).map(|at| at.to_rfc3339()),
        "allowsAlways": false,
        "archive": {"reason":reason,"sessions":rows},
        "questions": [{
            "id": null,
            "answerKey": QUESTION,
            "header": null,
            "question": question,
            "options": [
                {"label":archive_label(),"description":null},
                {"label":tr("Don't archive"),"description":null},
            ],
            "multiSelect": false,
        }],
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rows() -> Vec<Value> {
        ["a", "b"]
            .map(|id| json!({"source":"claude","id":id,"title":id}))
            .to_vec()
    }

    #[test]
    fn nothing_is_archived_without_a_clear_yes() {
        let rows = rows();
        let declined = |decision: Option<Value>| match chosen(&rows, decision.as_ref()) {
            Choice::Declined(said) => said,
            Choice::Archive(_) => panic!("archived"),
        };
        assert_eq!(declined(None), None, "the card was left");
        let no = json!({"kind":"answer","answers":{"archive":{"selected":[tr("Don't archive")]}}});
        assert_eq!(declined(Some(no)), None);
        let wrote = json!({"kind":"answer","answers":{"archive":{"selected":[archive_label()],"custom":"Only the old ones"}}});
        assert_eq!(declined(Some(wrote)).as_deref(), Some("Only the old ones"));
    }

    #[test]
    fn the_whole_list_or_what_the_person_kept_of_it_is_archived() {
        let rows = rows();
        let ids = |decision: Value| match chosen(&rows, Some(&decision)) {
            Choice::Archive(rows) => rows.iter().map(|row| row["id"].clone()).collect(),
            Choice::Declined(_) => vec![],
        };
        let yes = json!({"kind":"answer","answers":{"archive":{"selected":[archive_label()]}}});
        assert_eq!(ids(yes), ["a", "b"]);
        let some = json!({"kind":"archive","sessions":[{"source":"claude","id":"b"},{"source":"codex","id":"a"}]});
        assert_eq!(ids(some), ["b"], "only a session the card lists");
    }

    #[test]
    fn the_same_proposal_waits_on_one_card_and_keeps_its_answer() {
        let proposals = Proposals::default();
        let asked: Asked = ("claude".into(), "s".into(), keys(&rows()));
        assert!(proposals.add(&asked));
        assert!(!proposals.add(&asked), "no second card");
        assert_eq!(proposals.answered(&asked), None);
        assert_eq!(proposals.wait(&asked, Duration::ZERO), None);
        proposals.answer(&asked, json!({"state":"declined"}));
        assert_eq!(
            proposals.wait(&asked, Duration::ZERO),
            Some(json!({"state":"declined"}))
        );
        assert_eq!(
            proposals.answered(&asked),
            Some(json!({"state":"declined"}))
        );
    }

    #[test]
    fn a_card_lists_the_sessions_for_a_phone_that_draws_only_questions() {
        let card = card(("claude", "s"), &rows(), "Finished", 0);
        assert_eq!(card["questions"][0]["question"], "Finished\n• a\n• b");
        assert_eq!(card["archive"]["sessions"].as_array().unwrap().len(), 2);
        assert_eq!(card["hudOnly"], true, "shown while answers here are off");
        let many = vec![json!({"source":"claude","id":"a","title":"x".repeat(500)}); 200];
        let card = super::card(("claude", "s"), &many, "", 0);
        let question = card["questions"][0]["question"].as_str().unwrap();
        assert_eq!(question.lines().count(), NAMED + 1);
        assert!(question.len() < 2_000, "it fits a phone's record");
    }
}
