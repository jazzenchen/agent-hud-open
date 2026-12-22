//! What is done with a session beyond sending it words: archive it, restore
//! it, take it over, let it go. This is the one entry (`SessionActions::act`)
//! for every window, the Web Remote page, the phones, an agent's card
//! (`proposals`) and a message into an archived session (`ready`); none of
//! them decides for itself what may be done.
//!
//! A session is looked up by its id, whatever any list shows (core's
//! `directory`), and its own agent is asked through that agent's driver
//! (`delivery::SessionDrivers`), with the application's lock let go: that can
//! take seconds. Archiving takes a session out of every list at once; what
//! its agent archived is that agent's from then on, so restoring it asks that
//! agent, and core keeps the rest. An agent that has a session in use, or
//! does not run now, is asked again by the thread here, which sleeps while
//! there is nothing to ask.
//!
//! Only a person archives: by their click, or by confirming an agent's card.
//! Asking again repeats what they asked for.
mod asked;
mod card;
mod progress;
mod proposals;
mod ways;

pub(crate) use proposals::tool;

use crate::{backend::Backend, service::fair::Fair};
use agent_hud_runtime::{
    delivery::{
        Along, By, Came, Cannot, Holder, LocalClients, Provider, SessionDrivers, SessionRef,
    },
    Requests,
};
use asked::{came_to, session_ref};
use serde_json::{json, Value};
use std::{
    collections::BTreeMap,
    sync::{
        mpsc::{self, RecvTimeoutError},
        Arc, Mutex, PoisonError, Weak,
    },
    time::Duration,
};

/// The least time before an agent that could not do it is asked again: core
/// says when (`archive::AGAIN_MS`).
const AGAIN: Duration = Duration::from_secs(1);

pub(crate) struct SessionActions {
    app: tauri::AppHandle,
    backend: Weak<Fair<Backend>>,
    clients: Arc<LocalClients>,
    drivers: Arc<SessionDrivers>,
    requests: Requests,
    /// The demo archives its samples here alone: it reaches no client.
    demo: bool,
    /// Held while agents are asked, so one is never asked two things at once.
    asking: Mutex<()>,
    wake: mpsc::Sender<()>,
    proposals: proposals::Proposals,
}

impl SessionActions {
    pub(crate) fn start(
        app: tauri::AppHandle,
        backend: Weak<Fair<Backend>>,
        (clients, drivers): (Arc<LocalClients>, Arc<SessionDrivers>),
        requests: Requests,
        demo: bool,
    ) -> Result<Arc<Self>, String> {
        let (wake, woken) = mpsc::channel();
        let actions = Arc::new(Self {
            app,
            backend,
            clients,
            drivers,
            requests,
            demo,
            asking: Mutex::new(()),
            wake,
            proposals: Default::default(),
        });
        let owner = Arc::downgrade(&actions);
        std::thread::Builder::new()
            .name("agenthud-sessions".into())
            .spawn(move || ask_when_woken(&owner, &woken))
            .map_err(|error| error.to_string())?;
        Ok(actions)
    }

    /// One action of a person's on `sessions` (`{source, id}`): `archive`
    /// (in Agent HUD alone with `hereOnly`, as they chose), `restore`, `take` or `release`, or `look`, which does nothing. Each is
    /// answered alike: what came of it (`came`: `done`, `later` with `why`,
    /// `refused` or `unsupported`, with the agent's reason as `said`) and
    /// how the session stands now (`standing`). `ready` comes before a
    /// person's message (`SessionActions::ready`). `list` answers what is
    /// archived instead, with `limit`, `search` and `sources`, and which
    /// clients archive their sessions too (`agents`).
    pub(crate) fn act(&self, action: &str, params: &Value) -> Result<Value, String> {
        if action == "list" {
            let mut archived = self.core("archived_sessions", params.clone())?;
            archived["agents"] = self.agents();
            return Ok(archived);
        }
        let sessions = params["sessions"]
            .as_array()
            .ok_or("sessions must be a list")?;
        match action {
            "archive" => {
                let here_only = params["hereOnly"] == true;
                self.put_away(sessions, None, here_only, &|_| {})?;
                self.standing(sessions, None)
            }
            "restore" => {
                let came = self.bring_back(sessions)?;
                self.standing(sessions, Some(came))
            }
            "take" | "release" => {
                let came = sessions
                    .iter()
                    .map(|session| self.hold(session, action == "take"))
                    .collect::<Result<_, String>>()?;
                self.standing(sessions, Some(came))
            }
            "look" => self.standing(sessions, None),
            "ready" => {
                for session in sessions {
                    let text = |key: &str| session[key].as_str().unwrap_or_default();
                    self.ready(text("source"), text("id"), By::Here)?;
                }
                self.standing(sessions, None)
            }
            _ => Err("Unknown session action".into()),
        }
        .map(|sessions| json!({"sessions":sessions}))
    }

    /// Makes `session` ready for a message `by` someone: one that is archived
    /// is restored first, as no agent does that for a message, and some drop
    /// it. Nothing is done where the message could not go in all the same.
    /// Err where it stays archived.
    pub(crate) fn ready(&self, source: &str, id: &str, by: By) -> Result<(), String> {
        let session = [json!({"source":source,"id":id})];
        let archived = |rows: &[Value]| rows.iter().any(|row| row["archived"] == true);
        let rows = self.rows(&session)?;
        let Some(provider) = Provider::parse(source).filter(|_| archived(&rows)) else {
            return Ok(());
        };
        if !self.clients.takes_words(provider, id) {
            return Ok(());
        }
        let there = rows.iter().any(|row| row["inClient"] == "archived");
        // An agent's message is no person's word to their own app.
        if there && by == By::Agent && self.drivers.asks_for_a_person(source) {
            return Err(STILL_ARCHIVED.into());
        }
        self.bring_back(&session)?;
        match archived(&self.rows(&session)?) {
            true => Err(STILL_ARCHIVED.into()),
            false => Ok(()),
        }
    }

    /// Archives `sessions` here, then in their agents unless `here_only`.
    /// `asking`: the session whose agent asked for it, if it is among them.
    /// `came` hears of them as each one's agent has answered.
    fn put_away(
        &self,
        sessions: &[Value],
        asking: Option<(&str, &str)>,
        here_only: bool,
        came: &dyn Fn(&[Value]),
    ) -> Result<(), String> {
        let rows = sessions
            .iter()
            .map(|row| {
                let asked =
                    asking.is_some_and(|(client, id)| row["source"] == client && row["id"] == id);
                json!({"source":row["source"],"id":row["id"],"asking":asked})
            })
            .collect::<Vec<_>>();
        let asked = json!({"sessions":rows,"hereOnly":here_only});
        self.core("archive_sessions", asked)?;
        if !here_only {
            self.ask_owed(came);
            return Ok(());
        }
        came(sessions);
        // Their agents are not asked, but what Agent HUD runs of them ends.
        // One in the middle of a turn is listed again once that ends.
        let _one = self.asking.lock().unwrap_or_else(PoisonError::into_inner);
        for row in self.rows(sessions)? {
            let source = row["source"].as_str().unwrap_or_default();
            if let (false, Some(id)) = (self.demo, row["id"].as_str()) {
                self.drivers.put_down(source, id);
            }
        }
        Ok(())
    }

    /// Restores `sessions`, each where it is archived: in its own agent, or
    /// here. What came of each, in their order.
    fn bring_back(&self, sessions: &[Value]) -> Result<Vec<Value>, String> {
        let _one = self.asking.lock().unwrap_or_else(PoisonError::into_inner);
        let rows = self.rows(sessions)?;
        let there = |row: &&Value| row["inClient"] == "archived";
        let here = rows
            .iter()
            .filter(|row| row["archived"] == true && !there(row))
            .collect::<Vec<_>>();
        if !here.is_empty() {
            self.core("restore_sessions", json!({"sessions":here}))?;
        }
        let asked = rows.iter().filter(there).map(|row| row["asked"].clone());
        let answers = self.ask_agents(&asked.collect::<Vec<_>>(), false, &|_| {});
        if !answers.is_empty() {
            self.core("archive_told", json!({"sessions":answers}))?;
        }
        Ok(sessions
            .iter()
            .map(|session| {
                let same = |answer: &&Value| same_session(answer, session);
                let answer = answers.iter().find(same).cloned();
                answer.unwrap_or_else(|| json!(Came::Done))
            })
            .collect())
    }

    /// Takes a session over, or lets it go.
    fn hold(&self, session: &Value, take: bool) -> Result<Value, String> {
        let rows = self.rows(std::slice::from_ref(session))?;
        let source = session["source"].as_str().unwrap_or_default();
        let provider = Provider::parse(source).filter(|_| !self.demo);
        let (Some(row), Some(provider)) = (rows.first(), provider) else {
            return Ok(json!(Came::Unsupported));
        };
        let asked = session_ref(&row["asked"]);
        Ok(json!(match take {
            // An archived one is restored first.
            true if row["archived"] == true => Came::Unsupported,
            true => self.drivers.take(provider, &asked).0,
            false => self.drivers.hand_back(provider, &asked).0,
        }))
    }

    /// `sessions` as the directory has them now, each with how its agent is
    /// asked about it (`asked`) and what archiving it does there besides
    /// (`takes`). One nobody knows is left out.
    fn rows(&self, sessions: &[Value]) -> Result<Vec<Value>, String> {
        let mut found = self.core("archive_candidates", json!({"sessions":sessions}))?;
        Ok(match found["sessions"].take() {
            Value::Array(rows) => rows,
            _ => Vec::new(),
        })
    }

    /// How `sessions` stand now, in their order, each with what `came` of the
    /// action on it: of archiving one, where it is archived says that. One
    /// nobody knows says only that.
    fn standing(&self, sessions: &[Value], came: Option<Vec<Value>>) -> Result<Vec<Value>, String> {
        let rows = self.foretold(self.rows(sessions)?);
        let came = |at: usize, row: &Value| match &came {
            Some(came) => came[at].clone(),
            None => came_to(row),
        };
        Ok(sessions
            .iter()
            .enumerate()
            .map(|(at, session)| {
                let same = |row: &&Value| same_session(row, session);
                let Some(row) = rows.iter().find(same) else {
                    let mut unknown = json!(Came::Unsupported);
                    unknown["source"] = session["source"].clone();
                    unknown["id"] = session["id"].clone();
                    return unknown;
                };
                let mut answer = came(at, row);
                for (key, value) in row.as_object().into_iter().flatten() {
                    // Its agent's reason stands over the row's older one.
                    if key != "asked" && answer.get(key).is_none() {
                        answer[key] = value.clone();
                    }
                }
                answer
            })
            .collect())
    }

    /// `rows` with each one's agent by name, whether that client archives it
    /// too (`along`), which way it is asked (`wayIn`) or why it is not
    /// (`cannot`), and what it waits for, where known (`waitsFor`); its
    /// client's own name (`clientName`), and the command that opens it again
    /// there, if one does (`reopens`). The windows word all of it, `ways` for
    /// a phone.
    fn foretold(&self, mut rows: Vec<Value>) -> Vec<Value> {
        for row in &mut rows {
            let source = row["source"].as_str().unwrap_or_default().to_owned();
            let asked = session_ref(&row["asked"]);
            let along = self.along(|drivers| drivers.along_session(&source, &asked));
            let held = || self.drivers.held_by(&source, &asked.id);
            row["waitsFor"] = waits_for(along, held);
            row["along"] = json!(along);
            row["wayIn"] = json!(self.drivers.way_in(&source, along));
            row["cannot"] = json!(along.cannot());
            row["agent"] = json!(agent_name(&source));
            let client = asked.client.as_deref().unwrap_or(&source);
            let name = agent_hud_runtime::client_name(client);
            row["clientName"] = json!(name.unwrap_or_else(|| agent_name(&source)));
            row["reopens"] = json!(agent_hud_runtime::reopened_by(client));
        }
        rows
    }

    /// What the drivers say of archiving; the demo reaches no client.
    fn along(&self, ask: impl FnOnce(&SessionDrivers) -> Along) -> Along {
        match self.demo {
            true => Along::No(Cannot::NotYet),
            false => ask(&self.drivers),
        }
    }

    /// Every client whose sessions Agent HUD reads, and whether it archives
    /// them too, with `wayIn` and `cannot` as in `foretold`.
    fn agents(&self) -> Value {
        let clients = agent_hud_runtime::session_clients().into_iter();
        clients
            .map(|(agent, client, name)| {
                let along = self.along(|drivers| drivers.along(agent, client));
                json!({"agent":agent,"name":name,"along":along,
                    "wayIn":self.drivers.way_in(agent, along),"cannot":along.cannot(),
                    "waitsFor":waits_for(along, || None)})
            })
            .collect()
    }

    /// Has the thread ask the agents that are still to archive a session.
    pub(crate) fn wake(&self) {
        let _ = self.wake.send(());
    }

    /// Asks the agents to archive what they are still to, and keeps what came
    /// of it. When the next one is to be asked again, if any.
    fn ask_owed(&self, came: &dyn Fn(&[Value])) -> Option<Duration> {
        let _one = self.asking.lock().unwrap_or_else(PoisonError::into_inner);
        let owed = || self.core("archive_untold", json!({})).ok();
        let due = owed()?;
        let sessions = due["sessions"].as_array().map_or(&[][..], Vec::as_slice);
        let answers = self.ask_agents(sessions, true, came);
        let later = match answers.is_empty() {
            true => due,
            false => {
                let _ = self.core("archive_told", json!({"sessions":answers}));
                owed()?
            }
        };
        let later = later["later"].as_u64().map(Duration::from_millis)?;
        Some(later.max(AGAIN))
    }

    /// Asks the agents of `sessions` to archive them, or to restore them:
    /// what came of each, with the session. Those of one agent go together:
    /// Codex is started once for all. `came` hears each agent's answers as
    /// they are there.
    fn ask_agents(
        &self,
        sessions: &[Value],
        archived: bool,
        came: &dyn Fn(&[Value]),
    ) -> Vec<Value> {
        let mut groups = BTreeMap::<&str, Vec<SessionRef>>::new();
        for session in sessions {
            let source = session["source"].as_str().unwrap_or_default();
            groups.entry(source).or_default().push(session_ref(session));
        }
        let mut answers = Vec::new();
        for (source, sessions) in groups {
            let first = answers.len();
            let said = match self.demo {
                true => vec![Came::Unsupported; sessions.len()],
                false if archived => self.drivers.archive(source, &sessions),
                false => self.drivers.restore(source, &sessions),
            };
            for (session, said) in sessions.iter().zip(said) {
                let mut answer = json!(said);
                answer["source"] = json!(source);
                answer["id"] = json!(session.id);
                answer["archived"] = json!(archived);
                answers.push(answer);
            }
            came(&answers[first..]);
        }
        answers
    }

    fn core(&self, method: &str, params: Value) -> Result<Value, String> {
        let backend = self
            .backend
            .upgrade()
            .ok_or("The application is stopping")?;
        let mut backend = backend.lock().unwrap_or_else(PoisonError::into_inner);
        backend.request(&self.app, method, params)
    }
}

const STILL_ARCHIVED: &str = "The session stays archived";

/// What a client that answered `along` waits for: another `session` in it, or
/// the program that `held` says has the session open (`codexApp`,
/// `codexCli`).
fn waits_for(along: Along, held: impl FnOnce() -> Option<Holder>) -> Value {
    match along {
        Along::WhenSession => json!("session"),
        Along::WhenFree => json!(held()),
        _ => Value::Null,
    }
}

fn same_session(a: &Value, b: &Value) -> bool {
    a["source"] == b["source"] && a["id"] == b["id"]
}

fn agent_name(source: &str) -> &str {
    agent_hud_runtime::agent_name(source).unwrap_or(source)
}

/// Asks the agents each time it is woken, and again later while one of them
/// could not do it. Ends with its owner.
fn ask_when_woken(owner: &Weak<SessionActions>, woken: &mpsc::Receiver<()>) {
    let mut later = None;
    loop {
        let wait = match later {
            Some(later) => woken.recv_timeout(later),
            None => woken.recv().map_err(|_| RecvTimeoutError::Disconnected),
        };
        if wait == Err(RecvTimeoutError::Disconnected) {
            return;
        }
        while woken.try_recv().is_ok() {}
        let Some(actions) = owner.upgrade() else {
            return;
        };
        later = actions.ask_owed(&|_| {});
    }
}
