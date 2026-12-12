//! Archiving sessions: what the person puts away or brings back in a window,
//! on the Web Remote page or on an agent's card (`proposals`). Core keeps
//! what is archived and takes it out of every list at once; the sessions'
//! own clients are told after that, those that take it
//! (`delivery::archiving`), with the application's lock let go: that can
//! take seconds. A client that has a session in use, or does not run now, is
//! told later by the thread here, which sleeps while nobody is to be told.
mod proposals;

pub(crate) use proposals::tool;

use crate::{backend::Backend, service::fair::Fair};
use agent_hud_runtime::{
    delivery::{Along, LocalClients, Passed, Provider},
    Requests,
};
use serde_json::{json, Value};
use std::{
    collections::BTreeMap,
    sync::{
        mpsc::{self, RecvTimeoutError},
        Arc, Mutex, PoisonError, Weak,
    },
    time::Duration,
};

/// How long after a client could not be told it is asked again. Core leaves
/// a session out until a minute has passed (`archive::AGAIN_MS`).
const AGAIN: Duration = Duration::from_secs(61);

pub(crate) struct Archiver {
    app: tauri::AppHandle,
    backend: Weak<Fair<Backend>>,
    clients: Arc<LocalClients>,
    requests: Requests,
    /// The demo archives its samples here alone: it reaches no client.
    demo: bool,
    /// Held while clients are told, so one is never told two things at once.
    telling: Mutex<()>,
    wake: mpsc::Sender<()>,
    proposals: proposals::Proposals,
}

impl Archiver {
    pub(crate) fn start(
        app: tauri::AppHandle,
        backend: Weak<Fair<Backend>>,
        clients: Arc<LocalClients>,
        requests: Requests,
        demo: bool,
    ) -> Result<Arc<Self>, String> {
        let (wake, woken) = mpsc::channel();
        let archiver = Arc::new(Self {
            app,
            backend,
            clients,
            requests,
            demo,
            telling: Mutex::new(()),
            wake,
            proposals: Default::default(),
        });
        let owner = Arc::downgrade(&archiver);
        std::thread::Builder::new()
            .name("agenthud-archive".into())
            .spawn(move || tell_when_woken(&owner, &woken))
            .map_err(|error| error.to_string())?;
        Ok(archiver)
    }

    /// A window's or a page's request: `archive` or `restore` with
    /// `sessions` (`{source, id}`), or `list`. The first two answer once the
    /// clients were told, with how each session archived stands in its own
    /// (`inClient`); the lists have changed long before. `list` also says of
    /// every client whether its sessions are archived there too (`agents`).
    pub(crate) fn request(&self, action: &str, params: &Value) -> Result<Value, String> {
        let sessions = &params["sessions"];
        match action {
            "archive" => {
                self.put_away(sessions, None)?;
                Ok(json!({"sessions":self.standing(sessions)?}))
            }
            "restore" => {
                self.core("restore_sessions", json!({"sessions":sessions}))?;
                self.tell();
                Ok(json!({"sessions":[]}))
            }
            "list" => {
                let mut kept = self.core("archived_sessions", json!({}))?;
                kept["agents"] = self.agents();
                Ok(kept)
            }
            _ => Err("Unknown archive request".into()),
        }
    }

    /// Archives `sessions` here, then in their clients. `asking`: the
    /// session whose agent asked for it, if it is among them.
    fn put_away(&self, sessions: &Value, asking: Option<(&str, &str)>) -> Result<(), String> {
        let rows = sessions.as_array().ok_or("sessions must be a list")?;
        let rows = rows
            .iter()
            .map(|row| {
                let source = row["source"].as_str().unwrap_or_default();
                json!({
                    "source": source,
                    "id": row["id"],
                    "passes": self.along(source, None).told(),
                    "asking": asking.is_some_and(|(client, id)| client == source && row["id"] == id),
                })
            })
            .collect::<Vec<_>>();
        self.core("archive_sessions", json!({"sessions":rows}))?;
        self.tell();
        Ok(())
    }

    /// Whether the client of `source`'s sessions archives them too, or of
    /// `session` alone: what is shown beforehand and what is done are one.
    fn along(&self, source: &str, session: Option<&str>) -> Along {
        match Provider::parse(source).filter(|_| !self.demo) {
            Some(provider) => match session {
                Some(session) => self.clients.along_session(provider, session),
                None => self.clients.along(provider),
            },
            None => Along::No,
        }
    }

    /// Every client whose sessions Agent HUD reads, and whether it archives
    /// them too.
    fn agents(&self) -> Value {
        let mut known = BTreeMap::new();
        let clients = agent_hud_runtime::session_clients().into_iter();
        clients
            .map(|(agent, name)| {
                let along = *known
                    .entry(agent)
                    .or_insert_with(|| self.along(agent, None));
                json!({"agent":agent,"name":name,"along":along})
            })
            .collect()
    }

    /// `sessions` as the archive has them now.
    fn standing(&self, sessions: &Value) -> Result<Vec<Value>, String> {
        let mut kept = self.core("archived_sessions", json!({}))?;
        let asked = sessions.as_array().map_or(&[][..], Vec::as_slice);
        let mut rows = match kept["sessions"].take() {
            Value::Array(rows) => rows,
            _ => Vec::new(),
        };
        rows.retain(|row| {
            let same = |asked: &Value| asked["source"] == row["source"] && asked["id"] == row["id"];
            asked.iter().any(same)
        });
        Ok(rows)
    }

    /// Has the thread tell the clients that are still to be told.
    pub(crate) fn wake(&self) {
        let _ = self.wake.send(());
    }

    /// Tells the clients what they are still to be told, and keeps what came
    /// of it. True when someone is to be asked again.
    fn tell(&self) -> bool {
        if self.demo {
            return false;
        }
        let _one = self.telling.lock().unwrap_or_else(PoisonError::into_inner);
        let Ok(untold) = self.core("archive_untold", json!({})) else {
            return false;
        };
        // Those of one client go together: Codex is started once for all.
        let mut groups = BTreeMap::<(String, bool), Vec<String>>::new();
        for row in untold["sessions"].as_array().into_iter().flatten() {
            if let (Some(source), Some(id)) = (row["source"].as_str(), row["id"].as_str()) {
                let group = (source.to_owned(), row["archived"] == true);
                groups.entry(group).or_default().push(id.to_owned());
            }
        }
        let mut answers = Vec::new();
        for ((source, archived), ids) in groups {
            let passed = match Provider::parse(&source) {
                Some(provider) => self.clients.pass_archived(provider, &ids, archived),
                None => vec![Passed::Refused; ids.len()],
            };
            for (id, told) in ids.iter().zip(passed) {
                answers.push(json!({"source":source,"id":id,"archived":archived,"told":told}));
            }
        }
        let settled = |answer: &Value| matches!(answer["told"].as_str(), Some("done" | "refused"));
        let later = untold["later"] == true || !answers.iter().all(settled);
        if !answers.is_empty() {
            let _ = self.core("archive_told", json!({"sessions":answers}));
        }
        later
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

/// Tells the clients each time it is woken, and again later while one of
/// them could not be told. Ends with its archiver.
fn tell_when_woken(owner: &Weak<Archiver>, woken: &mpsc::Receiver<()>) {
    let mut later = false;
    loop {
        let wait = match later {
            true => woken.recv_timeout(AGAIN),
            false => woken.recv().map_err(|_| RecvTimeoutError::Disconnected),
        };
        if wait == Err(RecvTimeoutError::Disconnected) {
            return;
        }
        while woken.try_recv().is_ok() {}
        let Some(archiver) = owner.upgrade() else {
            return;
        };
        later = archiver.tell();
    }
}
