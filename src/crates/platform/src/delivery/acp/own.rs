//! What Agent HUD keeps of the sessions it started with a client's ACP
//! server, and what it makes of how their turns went: where each was
//! started, so that a later message opens it there without asking the
//! server; why a turn failed; and how the person signs a server in.
use super::{defined, name, AcpDriver};
use crate::acp::AcpError;
use crate::delivery::Provider;
use agent_hud_core::l10n::tr;
use std::path::{Path, PathBuf};
use std::sync::PoisonError;

/// How long the note of a session is kept after the last thing that went
/// to it.
const KEPT: std::time::Duration = std::time::Duration::from_secs(90 * 24 * 3_600);

/// What Agent HUD noted of where a session was started.
enum Noted {
    In(PathBuf),
    /// Nothing: it did not start the session, or forgot it since.
    Nowhere,
    /// A note it cannot read.
    Unreadable,
}

impl AcpDriver {
    /// Keeps the folder of each session started from now on in `folder`,
    /// which lasts beyond this run of the app.
    pub(crate) fn keeping(self, folder: PathBuf) -> Self {
        *self.kept.lock().unwrap_or_else(PoisonError::into_inner) = Some(folder);
        self
    }

    /// The file that says where `provider`'s server session `session` was
    /// started; none for an id that is no file name.
    fn kept_at(&self, provider: Provider, session: &str) -> Option<PathBuf> {
        let plain = |c: char| c.is_ascii_alphanumeric() || c == '-' || c == '_';
        let named = !session.is_empty() && session.len() <= 128 && session.chars().all(plain);
        let name = format!("{}-{session}.json", provider.as_str());
        let kept = self.kept.lock().unwrap_or_else(PoisonError::into_inner);
        kept.as_ref().filter(|_| named).map(|kept| kept.join(name))
    }

    /// Notes that Agent HUD started the server session `session` in
    /// `folder`, and forgets the notes of sessions nothing went to for
    /// `KEPT`. Fails where it cannot be written: no later message then goes
    /// to the session.
    pub(crate) fn started(
        &self,
        provider: Provider,
        session: &str,
        folder: &Path,
    ) -> Result<(), String> {
        let Some(file) = self.kept_at(provider, session) else {
            return Ok(());
        };
        let folder = serde_json::json!({ "folder": folder });
        let written = crate::delivery::atomic_json(&file, &folder);
        self.forget_old();
        written.map_err(|error| error.to_string())
    }

    /// Removes the notes last written longer ago than `KEPT`.
    fn forget_old(&self) {
        let kept = self.kept.lock().unwrap_or_else(PoisonError::into_inner);
        let notes = kept.as_ref().and_then(|kept| std::fs::read_dir(kept).ok());
        for note in notes.into_iter().flatten().flatten() {
            let written = note.metadata().and_then(|note| note.modified()).ok();
            let age = written.and_then(|written| written.elapsed().ok());
            if age.is_some_and(|age| age > KEPT) {
                let _ = std::fs::remove_file(note.path());
            }
        }
    }

    /// The command line the person named for `provider` themself. It is
    /// run as it is: nothing is looked for, and it is not asked whether it
    /// is the client's own (`agents::acp::Acp::command_line`), which is for
    /// what Agent HUD finds by name. Whoever takes the path tells the
    /// person what it looks like. Today only Antigravity's can be named: in
    /// the start configuration, and by the path the person set for it in
    /// Settings, which the install record gives as its one copy
    /// (`installs::Source::Manual`).
    pub(super) fn named(&self, provider: Provider) -> Option<PathBuf> {
        if provider != Provider::Antigravity {
            return None;
        }
        let set = || {
            use crate::installs::{programs, Source};
            let env = std::env::vars().collect();
            let program = agent_hud_agents::antigravity::process::PROGRAM;
            let found = programs(&self.config.home, &env, program).found;
            let first = found.into_iter().next();
            first
                .filter(|one| one.source == Source::Manual)
                .map(|one| one.path)
        };
        self.config.antigravity_executable.clone().or_else(set)
    }

    /// Whether Agent HUD started `session`, as the HUD names it, through
    /// `provider`'s server.
    pub(crate) fn is_own(&self, provider: Provider, session: &str) -> bool {
        let server =
            super::defined(provider.as_str()).map(|(_, acp)| (acp.server_session)(session));
        server.is_some_and(|server| matches!(self.started_in(provider, server), Noted::In(_)))
    }

    /// The folder note is a cache. Only an exact, root conversation in
    /// our isolated store can supply a missing note. Never probe another
    /// client's store or ask a running ACP server to enumerate sessions.
    fn managed_folder(&self, provider: Provider, session: &str) -> Option<PathBuf> {
        use agent_hud_agents::antigravity::acp::OWN_FOLDER;
        if provider != Provider::Antigravity || !crate::delivery::valid_uuid(session) {
            return None;
        }
        self.root_folder(OWN_FOLDER, session)
    }

    pub(super) fn gemini_home(&self) -> PathBuf {
        self.config
            .environment
            .get("GEMINI_CLI_HOME")
            .filter(|s| !s.is_empty())
            .map(PathBuf::from)
            .unwrap_or_else(|| self.config.home.join(".gemini"))
    }

    pub(super) fn root_folder(&self, store: &str, session: &str) -> Option<PathBuf> {
        use agent_hud_agents::antigravity::{acp::CLI_FOLDER, proto};
        use rusqlite::{Connection, OpenFlags};
        let path = self
            .gemini_home()
            .join(store)
            .join("conversations")
            .join(format!("{session}.db"));
        if !path.is_file() || path.is_symlink() {
            return None;
        }
        let db = Connection::open_with_flags(&path, OpenFlags::SQLITE_OPEN_READ_ONLY).ok()?;
        db.busy_timeout(std::time::Duration::ZERO).ok()?;
        if store == CLI_FOLDER && !super::terminal::finished(&db, &path, session) {
            return None;
        }
        let meta = proto::trajectory_metadata(&db);
        if meta.parent_id.is_some() || meta.root_id.as_deref().is_some_and(|root| root != session) {
            return None;
        }
        let cwd = PathBuf::from(meta.cwd?);
        (cwd.is_absolute() && cwd.is_dir()).then_some(cwd)
    }

    /// The folder Agent HUD started the server session `session` in.
    fn started_in(&self, provider: Provider, session: &str) -> Noted {
        let Some(file) = self.kept_at(provider, session) else {
            return Noted::Nowhere;
        };
        let stored = self.folder_note(file);
        if matches!(stored, Noted::In(_)) {
            return stored;
        }
        self.managed_folder(provider, session)
            .map_or(stored, Noted::In)
    }

    fn folder_note(&self, file: PathBuf) -> Noted {
        let bytes = match std::fs::read(file) {
            Ok(bytes) => bytes,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Noted::Nowhere,
            Err(_) => return Noted::Unreadable,
        };
        let note = serde_json::from_slice::<serde_json::Value>(&bytes).ok();
        let folder = note.as_ref().and_then(|note| note["folder"].as_str());
        folder.map_or(Noted::Unreadable, |folder| Noted::In(folder.into()))
    }

    /// Why the first turn Agent HUD sent into the HUD's session `session`
    /// that ended at `since` (milliseconds) or later failed, in the
    /// client's words; none while it runs, went well, or was not this run
    /// of the app's. A turn failed when it ended with an error after its
    /// prompt was taken, when the model refused, or when its last words are
    /// those its client's definition tells a failed turn by
    /// (`agents::acp::Acp::failure`).
    pub(crate) fn failed_since(
        &self,
        provider: Provider,
        session: &str,
        since: u64,
    ) -> Option<String> {
        self.ended_since(provider, session, since)?.2
    }

    pub(crate) fn ended_since(
        &self,
        provider: Provider,
        session: &str,
        since: u64,
    ) -> Option<(u64, &'static str, Option<String>)> {
        let (agent, acp) = self.driven(provider)?;
        let ends = self.acp.ends(agent.id, (acp.server_session)(session));
        let (at, end) = ends.into_iter().find(|(at, _)| *at >= since)?;
        let said = end.words.as_deref().and_then(acp.failure);
        let refused = (end.stop.as_deref() == Some("refusal")).then_some("the model refused");
        let why = end.error.as_deref().or(said).or(refused);
        let outcome = if why.is_some() {
            "failed"
        } else {
            match end.stop.as_deref() {
                Some("cancelled") => "interrupted",
                Some("end_turn") => "completed",
                _ => "ended",
            }
        };
        Some((at, outcome, why.map(|why| format!("{}: {why}", acp.name))))
    }

    /// Asks the client to stop the turn Agent HUD sent that runs in the
    /// HUD's session `session` (`session/cancel`). What waits for that
    /// turn's end goes in once it has ended, as after a turn that finished
    /// (owner, 2026-12-06). False where no such turn runs.
    pub(crate) fn cancel(&self, provider: Provider, session: &str, expected: Option<&str>) -> bool {
        let Some((agent, acp)) = self.driven(provider) else {
            return false;
        };
        let server = (acp.server_session)(session);
        if let Some(turn) = expected.filter(|_| provider == Provider::Grok) {
            return self.acp.cancel_turn(agent.id, server, turn);
        }
        self.acp.cancel(agent.id, server)
    }

    /// `text` into the HUD's session `session`, where Agent HUD started it
    /// with this server (`started`), in the manager's current folder or
    /// the original one. Nothing goes to a session it did not start. The server
    /// is not asked for its list of sessions, which has Antigravity's open
    /// every conversation its other programs keep in the same Gemini
    /// folder (`acp-beside-desktop`).
    pub(crate) fn send_to_own(
        &self,
        request: &crate::delivery::SendRequest,
        record: Option<&Path>,
    ) -> Result<(), AcpError> {
        let (provider, session) = (request.provider, request.session_id.as_str());
        self.halt_left(provider)?;
        let server = defined(provider.as_str()).map(|(_, acp)| (acp.server_session)(session));
        let noted = server.map_or(Noted::Nowhere, |server| self.started_in(provider, server));
        let managed = matches!(noted, Noted::In(_));
        let folder = match noted {
            Noted::In(folder) => folder,
            Noted::Nowhere if provider == Provider::Grok => {
                crate::delivery::grok::history(&self.config, server.unwrap_or_default())
                    .ok_or_else(|| {
                        AcpError::Failed(
                            "Grok CLI has no matching local session in this folder".into(),
                        )
                    })?
            }
            Noted::Nowhere => {
                // The code leads, so the receipt says why in a code a page
                // words (`undelivered::NOT_STARTED_HERE`).
                let words = format!(
                    "{}: Agent HUD did not start this session through {}",
                    crate::delivery::undelivered::NOT_STARTED_HERE,
                    name(provider)
                );
                return Err(AcpError::Failed(words));
            }
            Noted::Unreadable => {
                let words = "Agent HUD's note of where it started this session cannot be read, so no message goes to it";
                return Err(AcpError::Failed(words.into()));
            }
        };
        let manager = self
            .manager_folders
            .get()
            .map(|folders| folders.get(provider, session))
            .transpose()
            .map_err(|e| AcpError::Failed(e.to_string()))?
            .flatten();
        let cwd = manager.as_deref().unwrap_or(&folder);
        let (acp, command) = self.installed(provider)?;
        let asked = agent_hud_agents::acp::Asked {
            model: request.model.as_deref(),
            effort: request.reasoning_effort.as_deref(),
            permission: request.permission.as_deref(),
        };
        self.send_with(
            provider,
            (acp.server_session)(session),
            cwd,
            super::prompt(provider, &request.text, &request.images)?,
            &command,
            &asked,
        )
        .map_err(|error| self.told(provider, error))?;
        // Written again, so that a session in use is not forgotten.
        if let Some(server) = server {
            self.turn_began(provider, server, cwd, record);
            // Keep the original start note as proof of ownership.
            if managed {
                let _ = self.started(provider, server, &folder);
            }
        }
        Ok(())
    }
}

/// A command line's file and when it was last changed, by which one that
/// was refused is told from the one an update put in its place.
pub(super) type Stamp = (PathBuf, Option<std::time::SystemTime>);

fn stamp(executable: &Path) -> Stamp {
    let changed = std::fs::metadata(executable).and_then(|file| file.modified());
    (executable.to_owned(), changed.ok())
}

impl AcpDriver {
    /// `error` as the person is told it. A server that asks for a sign-in
    /// it keeps apart from its command line's (`agents::acp::Acp::sign_in`)
    /// is how the person gives it one; one older than is driven
    /// (`Acp::oldest`) is that, and is remembered, so that it is not
    /// started again until its file changes. Nothing was taken either way.
    pub(super) fn told(&self, provider: Provider, error: AcpError) -> AcpError {
        let Some((agent, acp)) = defined(provider.as_str()) else {
            return error;
        };
        match error {
            AcpError::SignedOut(words) => {
                let run = agent.program.zip(acp.sign_in).map(|(program, arguments)| {
                    format!(
                        "{} is not signed in for the sessions Agent HUD starts. Run `{program} {}` in a terminal, sign in, then try again.",
                        acp.name,
                        arguments.join(" ")
                    )
                });
                AcpError::Failed(run.unwrap_or(words))
            }
            AcpError::Old(version) => {
                if let Some(command) = self.command(provider) {
                    let refused = stamp(&command.executable);
                    self.old().insert(provider, (refused, version.clone()));
                }
                AcpError::Unsupported(old(acp, &version))
            }
            error => error,
        }
    }

    fn old(&self) -> std::sync::MutexGuard<'_, super::Old> {
        self.old.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The version `provider`'s server named when it was refused as older
    /// than is driven, while its command line is still that file.
    pub(super) fn refused_as_old(&self, provider: Provider) -> Option<String> {
        let command = self.command(provider)?;
        let old = self.old();
        let (refused, version) = old.get(&provider)?;
        (*refused == stamp(&command.executable)).then(|| version.clone())
    }

    pub(crate) fn is_old(&self, provider: Provider) -> bool {
        self.refused_as_old(provider).is_some()
    }

    /// Why `provider` cannot be driven now, for the person: its server is
    /// older than is driven, its command line is not there, or Agent HUD's
    /// helper is not. None while it can.
    pub(crate) fn why_not(&self, provider: Provider) -> Option<String> {
        let status = self.status(provider)?;
        status.server.or(status.helper)
    }
}

/// That a server which named itself `version`, or not at all, is older
/// than Agent HUD drives.
fn old(acp: &agent_hud_agents::acp::Acp, version: &str) -> String {
    let (name, oldest) = (acp.name, acp.oldest.unwrap_or_default());
    match version.is_empty() {
        true => tr!(
            "{{name}} did not say which version it is. Agent HUD drives {{oldest}} and later: update it, then try again.",
            name = name,
            oldest = oldest
        ),
        false => tr!(
            "{{name}} {{version}} is older than {{oldest}}, the oldest Agent HUD drives: update it, then try again.",
            name = name,
            version = version,
            oldest = oldest
        ),
    }
}

/// Whether a client's ACP server can be driven now, and what it said of
/// itself: for Settings, and for whoever must say why another way was
/// taken.
#[derive(Clone, Debug, PartialEq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AcpStatus {
    /// Nothing stands in the way.
    pub ready: bool,
    /// Why Agent HUD's ACP helper cannot be used, where that is the
    /// reason: this copy has none, has another version's, or it stopped.
    pub helper: Option<String>,
    /// Why the client's own server cannot be driven, where that is: its
    /// command line was not found, or is older than is driven.
    pub server: Option<String>,
    /// What the server said of itself when it last started in this run.
    pub about: Option<crate::acp::AgentAbout>,
}

impl AcpDriver {
    /// How things stand with `provider`'s ACP server; none for a client
    /// with no such server here.
    pub fn status(&self, provider: Provider) -> Option<AcpStatus> {
        let (agent, acp) = self.driven(provider)?;
        let helper = self.acp.off();
        let server = match (self.refused_as_old(provider), self.command(provider)) {
            (Some(version), _) => Some(old(acp, &version)),
            (None, None) => Some(tr!("{{name}} was not found", name = acp.name)),
            (None, Some(_)) => None,
        };
        Some(AcpStatus {
            ready: helper.is_none() && server.is_none(),
            helper,
            server,
            about: self.acp.about(agent.id),
        })
    }
}
