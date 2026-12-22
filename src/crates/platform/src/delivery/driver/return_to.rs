//! Only an explicit hand-back reopens the previous client. Archiving
//! releases the writer without bringing the conversation back on screen.
use super::*;
use agent_hud_agents::brand::{by_id, Kind};

impl Holder {
    pub(super) fn client(self, provider: Provider) -> Option<&'static str> {
        let kind = match self {
            Self::ClaudeDesktop | Self::CodexApp | Self::AntigravityApp => Kind::Desktop,
            Self::ClaudeTerminal | Self::CodexCli => Kind::Cli,
            Self::ClaudeBackground => return None,
        };
        Some(by_id(provider.as_str())?.engine_of(kind)?.id)
    }
}

impl SessionDrivers {
    pub(super) fn return_to_origin(&self, provider: Provider, target: &SessionRef) -> Result<()> {
        let id = &target.id;
        let driver = self
            .of(provider.as_str())
            .filter(|_| provider.sessions().is_some_and(|s| s.take.takes()))
            .ok_or_else(|| Failure::Unsupported(NOT_TAKEN_OVER.into()))?;
        if driver.ours(id) == Ours::Busy {
            return Err(Failure::Rejected(
                "A turn is still running. Wait for it to finish before handing back.".into(),
            ));
        }
        let note = record::read(&self.receipts, provider, id);
        let Some(origin) = note.as_ref().and_then(|note| note.origin.as_deref()) else {
            // A session started here has no previous client to reopen.
            return self.release(provider, id);
        };
        if !valid_uuid(id) {
            return Err(Failure::InvalidInput(
                "Invalid session ID for hand-back".into(),
            ));
        }
        let engine = by_id(provider.as_str())
            .and_then(|b| b.engine(origin))
            .ok_or_else(|| {
                Failure::Unavailable(format!(
                    "Original client {origin} is unknown. The session was not released."
                ))
            })?;
        let folder = note
            .as_ref()
            .and_then(|n| n.folder.as_deref())
            .or(target.folder.as_deref());
        let cli = match (provider, engine.kind) {
            (Provider::Claude | Provider::Codex, Kind::Desktop) => None,
            (Provider::Claude | Provider::Codex, Kind::Cli) => {
                let (program, args) = if provider == Provider::Claude {
                    (self.config.claude(), vec!["--resume", id])
                } else {
                    (
                        self.config.codex(),
                        vec!["-c", super::super::codex::RESUME_CONFIG, "resume", id],
                    )
                };
                let exe = program.ok_or_else(|| {
                    Failure::Unavailable(format!(
                        "{} is not installed. The session was not released.",
                        engine.name
                    ))
                })?;
                let cwd = folder.filter(|dir| dir.is_absolute() && dir.is_dir()).ok_or_else(||
                    Failure::Unavailable("The original working folder is unavailable. The session was not released.".into()))?;
                Some((exe, args, cwd))
            }
            _ => {
                return Err(Failure::Unavailable(format!(
                    "Cannot reopen this session in {}.",
                    engine.name
                )))
            }
        };
        if !driver.release(id)? {
            return Err(Failure::Unavailable(
                "The session is no longer controlled by Agent HUD.".into(),
            ));
        }
        let open = match cli {
            Some((exe, args, cwd)) => crate::os::run_in_terminal(&exe, &args, cwd),
            None if provider == Provider::Claude => {
                crate::os::open_session_url(&format!("claude://resume?session={id}"))
            }
            None => crate::os::open_session_url(&format!("codex://threads/{id}")),
        };
        open.map_err(|why| {
            Failure::Unavailable(format!(
                "Released the session, but {} could not open it. {why}",
                engine.name
            ))
        })?;
        let since = std::time::Instant::now();
        loop {
            if self
                .held_by(provider.as_str(), id)
                .and_then(|h| h.client(provider))
                == Some(origin)
            {
                events::session_action(SessionAction::Returned, provider, id);
                return Ok(());
            }
            if since.elapsed() >= Duration::from_secs(12) {
                return Err(Failure::Unavailable(format!(
                    "Released the session. {} has not confirmed reopening it.",
                    engine.name
                )));
            }
            std::thread::sleep(Duration::from_millis(150));
        }
    }
}
