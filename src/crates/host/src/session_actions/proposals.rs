//! Sessions an agent proposes to archive (`archive_sessions`): one card lists
//! them with the agent's reason, and nothing is archived before the person
//! confirms it. The card is a question of the calling session's, so it shows
//! wherever that session's questions do, a phone included; the HUD draws the
//! list, where the person may leave some out. Where a client would archive
//! its sessions too, the person chooses once for the whole card whether it
//! does.
//!
//! Once confirmed the card stays while the agents answer, with a line
//! through each session that is archived (`progress`), and then goes.
//!
//! The call answers once the person does, or after `WAIT` says they still
//! have it; the same call again then waits on the same card. What a person
//! declined or left out is not asked of them again for `DECLINED`.
//!
//! Card and answers say of each session whether its own client archives it
//! too (`SessionActions::foretold`), and the card what that client does
//! besides (`takes`).
use super::{agent_name, SessionActions};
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
/// How long what the person declined is answered as it was, with no new card.
const DECLINED: Duration = Duration::from_secs(600);
/// How long the card stands once its last session is struck through: the
/// line takes a moment to draw (the windows' `lib/leaving`).
const SEEN: Duration = Duration::from_millis(700);
/// How much of a reason a card shows.
const REASON: usize = 500;
/// How many sessions of each kind the question names, for a phone: it reads
/// no list, and its records have a size.
const NAMED: usize = 12;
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
    /// The sessions the person did not want archived.
    declined: BTreeSet<(String, String)>,
}

/// The tool, as the relay lists it with agent messages.
pub(crate) fn tool() -> Value {
    json!({"name":TOOL,"readOnly":false,
        "description":"Propose sessions to archive in Agent HUD, such as finished ones the user wants out of the way. Use it only when the user asked for it. The user sees the whole list with your reason on one card, split into the sessions whose own client archives them too and those archived in Agent HUD only, confirms it once, may leave some out, and may choose Agent HUD only for all of them; nothing is archived before that. An archived session leaves Agent HUD's lists on this computer, on the web page and on the phone, and can be restored there; its conversation is kept, and it comes back by itself when something new happens in it. It never stops a session at work, nor deletes one. A client that archives a session too may do more with it, such as deleting its own worktree when nothing in it is uncommitted, or archiving its finished side sessions; the card tells the user before. Pass all of them in one call, not one by one. Only some clients archive a session in their own list too, and the answer says it for each one: tell the user which did and which did not, and never say a client archived a session unless its inClient is archived. The answer's state is waitsForUser when the user has not answered yet (calling again with the same sessions waits on the same card), declined, or archived. While it waits, sessions lists each with its agent and along, what will happen in its own client: yes, whenRunning (once that client runs, or has another session open), whenFree (once that client lets go of the session), needsPlugin (Agent HUD only, as that client lacks Agent HUD's plugin) or no (Agent HUD only). Once archived, sessions lists each with inClient, what did happen: archived, inUse, notRunning or waiting (that client is still to do it; Agent HUD asks it again by itself), refused (that client would not; Agent HUD only) or no (Agent HUD only), with that client's reason where it gave one. leftOut lists those the user left out. After declined, do not propose the same sessions again unless the user asks.",
        "inputSchema":{"type":"object","properties":{
            "sessions":{"type":"array","items":{"type":"string"},"minItems":1,"maxItems":MOST,"description":"The ids of main sessions, from list_sessions or hud_sessions. Your own may be among them."},
            "reason":{"type":"string","description":"Why, in a few words the user reads on the card, in the user's language."}},
            "required":["sessions","reason"],"additionalProperties":false}})
}

impl SessionActions {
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
            // Those of an earlier card the person has confirmed since, say.
            let standing = told(&self.standing(&already, None)?);
            return Ok(with_rest(match standing.is_empty() {
                true => json!({"state":"nothingToArchive"}),
                false => json!({"state":"archived","sessions":standing,"leftOut":[]}),
            }));
        }
        let mut rows = self.foretold(rows);
        for row in &mut rows {
            if let Some(row) = row.as_object_mut() {
                row.remove("asked");
            }
        }
        let planned = rows.iter().map(|row| {
            json!({"id":row["id"],"title":row["title"],"agent":row["agent"],"along":row["along"]})
        });
        let planned = planned.collect::<Vec<_>>();
        if self.proposals.add(&asked) {
            let reason = arguments["reason"].as_str().unwrap_or_default().trim();
            let reason = reason.chars().take(REASON).collect::<String>();
            if let Err(error) = self.ask(&asked, rows, &reason) {
                self.proposals.drop(&asked);
                return Err(error);
            }
        }
        let answer = self.proposals.wait(&asked, WAIT);
        Ok(with_rest(answer.unwrap_or_else(
            || json!({"state":"waitsForUser","sessions":planned}),
        )))
    }

    /// Puts the card up, and archives what the person confirms on it.
    fn ask(self: &Arc<Self>, asked: &Asked, rows: Vec<Value>, reason: &str) -> Result<(), String> {
        let id = format!("archive:{}", uuid::Uuid::new_v4().simple());
        let now = chrono::Utc::now().timestamp_millis();
        let card = card((&asked.0, &asked.1), &rows, reason, now);
        let ticket = self
            .requests
            .register_native(id.clone(), card.clone(), now)
            .ok_or("The card could not be shown")?;
        let (actions, asked) = (Arc::clone(self), asked.clone());
        std::thread::Builder::new()
            .name("agenthud-archive-card".into())
            .spawn(move || {
                let decision = ticket.response.recv().ok().flatten();
                let show = |progress: Value| {
                    let mut card = card.clone();
                    card["answered"] = json!(true);
                    card["archive"]["progress"] = progress;
                    actions.requests.refresh_native(&id, card);
                };
                let (answer, declined) = actions.decided(&asked, &rows, decision.as_ref(), &show);
                let archived = answer["state"] == "archived";
                actions.proposals.answer(&asked, answer, declined);
                if archived {
                    std::thread::sleep(SEEN);
                }
                actions.requests.settle_native(&id);
            })
            .map(drop)
            .map_err(|error| error.to_string())
    }

    /// Does what the person decided: what the agent hears of it, and the
    /// sessions they did not want archived. `show` hears how far it is.
    fn decided(
        &self,
        asked: &Asked,
        rows: &[Value],
        decision: Option<&Value>,
        show: &dyn Fn(Value),
    ) -> (Value, BTreeSet<(String, String)>) {
        let (chosen, here_only) = match chosen(rows, decision) {
            Choice::Archive(chosen, here_only) => (chosen, here_only),
            Choice::Declined(said) => {
                return (json!({"state":"declined","userSaid":said}), keys(rows))
            }
        };
        let left = rows.iter().filter(|row| !chosen.contains(row));
        let left = left.cloned().collect::<Vec<_>>();
        let progress = Progress::new(&chosen, here_only);
        show(progress.shown());
        let came = |answers: &[Value]| {
            if progress.came(answers) {
                show(progress.shown());
            }
        };
        let standing = self
            .put_away(&chosen, Some((&asked.0, &asked.1)), here_only, &came)
            .and_then(|()| self.standing(&chosen, None));
        let answer = match standing {
            Ok(rows) => {
                let left = left.iter().map(|row| row["id"].clone());
                json!({"state":"archived","sessions":told(&rows),"leftOut":left.collect::<Vec<_>>()})
            }
            Err(reason) => json!({"state":"failed","reason":reason}),
        };
        (answer, keys(&left))
    }
}

/// How far the sessions the person confirmed are, for the card: which those
/// are (`chosen`), whether in Agent HUD alone (`hereOnly`), and which are done
/// with (`archived`). One whose agent has no way in is so at once.
struct Progress {
    chosen: Vec<Value>,
    here_only: bool,
    archived: Mutex<BTreeSet<(String, String)>>,
}

impl Progress {
    fn new(chosen: &[Value], here_only: bool) -> Self {
        let here = chosen.iter().filter(|row| here_only || !goes_along(row));
        let here = here.cloned().collect::<Vec<_>>();
        Self {
            chosen: chosen.iter().map(named).collect(),
            here_only,
            archived: Mutex::new(keys(&here)),
        }
    }
    /// Whether `answers` say something new of them: others may be asked
    /// about at the same time.
    fn came(&self, answers: &[Value]) -> bool {
        let mut archived = self.archived.lock().unwrap_or_else(PoisonError::into_inner);
        let before = archived.len();
        archived.extend(keys(answers).intersection(&keys(&self.chosen)).cloned());
        archived.len() != before
    }
    fn shown(&self) -> Value {
        let archived = self.archived.lock().unwrap_or_else(PoisonError::into_inner);
        let archived = archived
            .iter()
            .map(|(source, id)| json!({"source":source,"id":id}));
        json!({"chosen":self.chosen,"hereOnly":self.here_only,"archived":archived.collect::<Vec<_>>()})
    }
}

fn named(row: &Value) -> Value {
    json!({"source":row["source"],"id":row["id"]})
}

/// Archived sessions as the agent hears of them: what each one's own client
/// did.
fn told(rows: &[Value]) -> Vec<Value> {
    rows.iter()
        .map(|row| {
            let agent = agent_name(row["source"].as_str().unwrap_or_default());
            let mut heard =
                json!({"id":row["id"],"title":row["title"],"agent":agent,"inClient":row["inClient"]});
            if row["said"].is_string() {
                heard["reason"] = row["said"].clone();
            }
            heard
        })
        .collect()
}

impl Proposals {
    /// The answer the person gave when they declined the very sessions asked
    /// about now, or left them out, while it stands.
    fn answered(&self, asked: &Asked) -> Option<Value> {
        let mut kept = self.lock();
        kept.retain(|proposal| {
            let answered = proposal.answer.as_ref();
            answered.is_none_or(|(_, at)| at.elapsed() < DECLINED)
        });
        let (client, session, wanted) = asked;
        let same = kept.iter().find(|proposal| {
            (&proposal.asked.0, &proposal.asked.1) == (client, session)
                && !wanted.is_empty()
                && &proposal.declined == wanted
        })?;
        same.answer.as_ref().map(|(answer, _)| answer.clone())
    }
    /// True where no card asks the same already.
    fn add(&self, asked: &Asked) -> bool {
        let mut kept = self.lock();
        let waits = |proposal: &Proposal| proposal.answer.is_none();
        if kept.iter().any(|one| &one.asked == asked && waits(one)) {
            return false;
        }
        // One confirmed before, of sessions that were restored since.
        kept.retain(|proposal| &proposal.asked != asked);
        kept.push(Proposal {
            asked: asked.clone(),
            answer: None,
            declined: BTreeSet::new(),
        });
        true
    }
    fn drop(&self, asked: &Asked) {
        self.lock().retain(|proposal| &proposal.asked != asked);
    }
    fn answer(&self, asked: &Asked, answer: Value, declined: BTreeSet<(String, String)>) {
        for proposal in self.lock().iter_mut() {
            if &proposal.asked == asked {
                proposal.answer = Some((answer.clone(), Instant::now()));
                proposal.declined = declined.clone();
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
    /// These, and whether in Agent HUD alone.
    Archive(Vec<Value>, bool),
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
        return Choice::Archive(rows.cloned().collect(), decision["hereOnly"] == true);
    }
    let answer = &decision["answers"][QUESTION];
    let said = answer["custom"].as_str().map(str::trim);
    let said = said.filter(|said| !said.is_empty()).map(str::to_owned);
    let yes = archive_labels(rows);
    let picked = yes.iter().position(|label| answer["selected"][0] == *label);
    match picked.filter(|_| said.is_none()) {
        Some(at) => Choice::Archive(rows.to_vec(), at == 1),
        None => Choice::Declined(said),
    }
}

/// The answers that archive `rows`: in the clients that archive theirs too,
/// by name, then in Agent HUD alone; one answer where no client does.
fn archive_labels(rows: &[Value]) -> Vec<String> {
    use agent_hud_runtime::l10n::{list_separator, tr};
    let mut clients = Vec::new();
    for row in rows.iter().filter(|row| goes_along(row)) {
        let client = row["archiver"].as_str().unwrap_or_default();
        if !clients.contains(&client) {
            clients.push(client);
        }
    }
    if clients.is_empty() {
        return vec![tr("Archive")];
    }
    let client = clients.join(list_separator());
    vec![
        tr!("Archive in {{client}} too", client = client),
        tr("Agent HUD only"),
    ]
}

/// What the clients do besides archiving `rows`, for the card to say before
/// anything is archived: worktrees they delete, and side sessions of those
/// listed that they archive along (`takes`), by name, but for one the
/// `card` lists itself.
fn besides(rows: &[&Value], card: &[Value]) -> Vec<String> {
    let takes = |row: &&&Value| row["takes"].is_object();
    let rows = rows.iter().filter(takes).collect::<Vec<_>>();
    let worktrees = rows.iter().filter(|row| row["takes"]["worktree"] == true);
    let worktrees = worktrees.count();
    let mut along = Vec::new();
    for session in rows
        .iter()
        .flat_map(|row| row["takes"]["sessions"].as_array())
        .flatten()
    {
        let name = session["title"].as_str().map(str::to_owned);
        let name = name.unwrap_or_else(|| tr("Untitled session"));
        if card.iter().all(|row| row["id"] != session["id"]) && !along.contains(&name) {
            along.push(name);
        }
    }
    let mut said = Vec::new();
    if worktrees > 0 {
        said.push(tr!(
            count = worktrees,
            "{{count}} worktrees without uncommitted changes are deleted"
        ));
    }
    if !along.is_empty() {
        let names = along.join(agent_hud_runtime::l10n::list_separator());
        said.push(tr!(
            "Finished side sessions are archived too: {{names}}",
            names = names
        ));
    }
    said
}

/// Whether a row's client archives it too, now or later.
fn goes_along(row: &Value) -> bool {
    !matches!(row["along"].as_str(), Some("no" | "needsPlugin") | None)
}

/// One kind of the proposed sessions in words: its agents, then the sessions.
fn group(rows: &[&Value], heading: impl Fn(&str) -> String) -> String {
    if rows.is_empty() {
        return String::new();
    }
    let mut agents = Vec::new();
    for row in rows {
        let agent = row["agent"].as_str().unwrap_or_default();
        if !agents.contains(&agent) {
            agents.push(agent);
        }
    }
    let named = rows.iter().take(NAMED).map(|row| {
        let name = row["title"].as_str().filter(|title| !title.is_empty());
        let name = name.map_or_else(|| tr("Untitled session"), str::to_owned);
        format!("• {}", name.chars().take(NAME).collect::<String>())
    });
    let more = rows.len().saturating_sub(NAMED);
    let more = (more > 0).then(|| agent_hud_runtime::l10n::tr!("+{{number}} more", number = more));
    let heading = heading(&agents.join(agent_hud_runtime::l10n::list_separator()));
    std::iter::once(heading)
        .chain(named)
        .chain(more)
        .collect::<Vec<_>>()
        .join("\n")
}

/// The card: the list for the HUD to draw (`archive`), and the same as a
/// question with its answers for a phone or a page that draws no list. Both
/// keep the sessions whose client archives them too apart from the others.
fn card((client, session): (&str, &str), rows: &[Value], reason: &str, now: i64) -> Value {
    use agent_hud_runtime::l10n::tr;
    let title = tr!(count = rows.len(), "Archive {{count}} sessions");
    let (along, here): (Vec<_>, Vec<_>) = rows.iter().partition(|row| goes_along(row));
    let question = [
        reason.to_owned(),
        group(&along, |agents| {
            tr!("Archived there too: {{clients}}", clients = agents)
        }),
        besides(&along, rows).join("\n"),
        group(&here, |agents| {
            tr!("In Agent HUD only: {{clients}}", clients = agents)
        }),
    ]
    .into_iter()
    .filter(|part| !part.is_empty())
    .collect::<Vec<_>>()
    .join("\n\n");
    json!({
        "source": client,
        "client": client,
        "vendor": agent_name(client),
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
        "stays": true,
        "archive": {"reason":reason,"sessions":rows},
        "questions": [{
            "id": null,
            "answerKey": QUESTION,
            "header": null,
            "question": question,
            "options": archive_labels(rows)
                .into_iter()
                .chain([tr("Don't archive")])
                .map(|label| json!({"label":label,"description":null}))
                .collect::<Vec<_>>(),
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
            Choice::Archive(..) => panic!("archived"),
        };
        assert_eq!(declined(None), None, "the card was left");
        let no = json!({"kind":"answer","answers":{"archive":{"selected":[tr("Don't archive")]}}});
        assert_eq!(declined(Some(no)), None);
        let wrote = json!({"kind":"answer","answers":{"archive":{"selected":[tr("Archive")],"custom":"Only the old ones"}}});
        assert_eq!(declined(Some(wrote)).as_deref(), Some("Only the old ones"));
    }

    #[test]
    fn the_whole_list_or_what_the_person_kept_of_it_is_archived() {
        let rows = rows();
        let ids = |decision: Value| match chosen(&rows, Some(&decision)) {
            Choice::Archive(rows, here_only) => {
                assert!(!here_only);
                rows.iter().map(|row| row["id"].clone()).collect()
            }
            Choice::Declined(_) => vec![],
        };
        let yes = json!({"kind":"answer","answers":{"archive":{"selected":[tr("Archive")]}}});
        assert_eq!(ids(yes), ["a", "b"]);
        let some = json!({"kind":"archive","sessions":[{"source":"claude","id":"b"},{"source":"codex","id":"a"}]});
        assert_eq!(ids(some), ["b"], "only a session the card lists");
    }

    /// Where a client would archive its sessions too, the person says once
    /// for all of them whether it does, on the card and in a phone's answer.
    #[test]
    fn the_person_chooses_once_whether_the_clients_archive_too() {
        let mut rows = rows();
        assert_eq!(archive_labels(&rows), ["Archive"], "nothing to choose");
        rows[0]["along"] = json!("whenRunning");
        rows[0]["archiver"] = json!("Claude Desktop");
        rows.push(json!({"source":"codex","id":"c","along":"yes","archiver":"Codex"}));
        let card = card(("claude", "s"), &rows, "", 0);
        let options = card["questions"][0]["options"].as_array().unwrap();
        let labels = options.iter().map(|one| one["label"].clone());
        assert_eq!(
            labels.collect::<Vec<_>>(),
            [
                "Archive in Claude Desktop, Codex too",
                "Agent HUD only",
                "Don't archive"
            ]
        );
        let answer =
            |label: &str| json!({"kind":"answer","answers":{"archive":{"selected":[label]}}});
        let alone = |decision: Value| match chosen(&rows, Some(&decision)) {
            Choice::Archive(rows, here_only) => Some((rows.len(), here_only)),
            Choice::Declined(_) => None,
        };
        assert_eq!(
            alone(answer("Archive in Claude Desktop, Codex too")),
            Some((3, false))
        );
        assert_eq!(alone(answer("Agent HUD only")), Some((3, true)));
        assert_eq!(alone(answer("Don't archive")), None);
        assert_eq!(alone(answer("Archive")), None, "no such answer here");
        let picked =
            json!({"kind":"archive","sessions":[{"source":"codex","id":"c"}],"hereOnly":true});
        assert_eq!(alone(picked), Some((1, true)));
    }

    /// The card strikes each session through as its own agent has answered;
    /// what else is asked about at the same time is none of its business.
    #[test]
    fn the_card_shows_each_session_as_its_agent_answers() {
        let row = |source: &str, id: &str, along: &str| json!({"source":source,"id":id,"title":id,"along":along});
        let chosen = [
            row("codex", "a", "yes"),
            row("claude", "b", "whenRunning"),
            row("cursor", "c", "no"),
        ];
        let progress = Progress::new(&chosen, false);
        let archived = || {
            let shown = progress.shown();
            let rows = shown["archived"].as_array().unwrap().iter();
            rows.map(|one| one["id"].as_str().unwrap().to_owned())
                .collect::<Vec<_>>()
        };
        assert_eq!(progress.shown()["chosen"].as_array().unwrap().len(), 3);
        assert_eq!(archived(), ["c"], "its agent is not asked");
        assert!(!progress.came(&[row("codex", "another", "yes")]));
        assert!(progress.came(&[row("codex", "a", "yes")]));
        assert_eq!(archived(), ["a", "c"]);
        assert!(progress.came(&[row("claude", "b", "yes")]));
        assert!(!progress.came(&[row("claude", "b", "yes")]), "once");
        assert_eq!(archived(), ["b", "a", "c"]);
        let alone = Progress::new(&chosen, true).shown();
        assert_eq!(alone["archived"].as_array().unwrap().len(), 3);
        assert_eq!(alone["hereOnly"], true);
    }

    #[test]
    fn the_same_proposal_waits_on_one_card_and_a_no_is_not_asked_again() {
        let proposals = Proposals::default();
        let asked: Asked = ("claude".into(), "s".into(), keys(&rows()));
        assert!(proposals.add(&asked));
        assert!(!proposals.add(&asked), "no second card");
        assert_eq!(proposals.answered(&asked), None);
        assert_eq!(proposals.wait(&asked, Duration::ZERO), None);
        let declined = json!({"state":"declined"});
        proposals.answer(&asked, declined.clone(), asked.2.clone());
        assert_eq!(
            proposals.wait(&asked, Duration::ZERO),
            Some(declined.clone())
        );
        assert_eq!(proposals.answered(&asked), Some(declined));
    }

    #[test]
    fn what_was_left_out_is_not_asked_again_and_what_was_confirmed_may_be() {
        let proposals = Proposals::default();
        let asked: Asked = ("claude".into(), "s".into(), keys(&rows()));
        let left: Asked = ("claude".into(), "s".into(), keys(&rows()[1..]));
        assert!(proposals.add(&asked));
        let archived = json!({"state":"archived","leftOut":["b"]});
        proposals.answer(&asked, archived.clone(), left.2.clone());
        assert_eq!(proposals.answered(&left), Some(archived));
        assert_eq!(proposals.answered(&asked), None, "restored since");
        assert!(proposals.add(&asked));
    }

    #[test]
    fn a_card_keeps_the_sessions_archived_there_too_apart_from_the_others() {
        let mut rows = rows();
        for row in &mut rows {
            row["agent"] = json!("Claude Code");
            row["along"] = json!("no");
        }
        rows.push(
            json!({"source":"codex","id":"c","title":"c","agent":"Codex","archiver":"Codex","along":"whenFree"}),
        );
        let card = card(("claude", "s"), &rows, "Finished", 0);
        assert_eq!(
            card["questions"][0]["question"],
            "Finished\n\nArchived there too: Codex\n• c\n\nIn Agent HUD only: Claude Code\n• a\n• b"
        );
        assert_eq!(card["archive"]["sessions"].as_array().unwrap().len(), 3);
        // What its client does besides is said before anything is archived:
        // a worktree it deletes, and a side session the card does not list.
        rows[2]["takes"] =
            json!({"worktree":true,"sessions":[{"id":"a","title":"a"},{"id":"d","title":"Side"}]});
        let card = super::card(("claude", "s"), &rows, "", 0);
        let question = card["questions"][0]["question"].as_str().unwrap();
        let first = question.split("\n\nIn Agent HUD only").next().unwrap();
        assert_eq!(
            first,
            "Archived there too: Codex\n• c\n\n1 worktree without uncommitted changes is deleted\nFinished side sessions are archived too: Side"
        );
        assert_eq!(card["hudOnly"], true, "shown while answers here are off");
        let many = vec![json!({"source":"claude","id":"a","title":"x".repeat(500)}); 200];
        let card = super::card(("claude", "s"), &many, "", 0);
        let question = card["questions"][0]["question"].as_str().unwrap();
        assert_eq!(question.lines().count(), NAMED + 2);
        assert!(question.len() < 2_000, "it fits a phone's record");
    }
}
