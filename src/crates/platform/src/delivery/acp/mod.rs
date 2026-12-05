//! Clients driven through their own ACP servers (`kimi acp`, `agy acp`), for
//! what their hooks cannot do: a message into a session that sits idle
//! (`wake`) and a new session (`SessionStarts`). Antigravity's is driven for
//! its starts and for messages into what it started (`send_to_started`): it
//! keeps those apart from the sessions its other programs run. What differs
//! between the clients is each agent's definition (`agents::acp::Acp`). One driver per app, made where
//! `LocalClients` is (`LocalClients::with_acp`); the clients' permission
//! requests become the HUD's cards (`Cards`).
mod cards;
#[cfg(test)]
mod tests;
mod wake;

use super::{starts::environment, Provider, StartConfig};
use crate::acp::{self, Acp, AcpError, AgentCommand, ErrorMark, Launch, PackagedHelper};
pub use agent_hud_agents::acp::standing;
use agent_hud_agents::{acp::Mark, Agent, ALL};
use agent_hud_core::requests::Requests;
pub use cards::Cards;
use std::{
    path::{Path, PathBuf},
    sync::Arc,
    time::Duration,
};

/// How long a server stays up after its last order, so that the next need
/// not start it again, where its client's definition names no time of its
/// own (`agents::acp::Acp::stays`). No session is open in it meanwhile.
const GRACE: Duration = Duration::from_secs(120);

/// Why a message woke no idle session and waits after all: the client was
/// busy with the session.
pub const IN_USE: &str = "The session was busy in its client";

/// Agent HUD's way into the clients' ACP servers, shared by sends and starts.
#[derive(Clone)]
pub struct AcpDriver {
    acp: Arc<Acp>,
    config: StartConfig,
    /// A client's command line as a test names it, on every system; none,
    /// and it is looked up on disk at every use, so one installed while the
    /// app runs is used.
    executable: Option<PathBuf>,
    /// Where the folder of each session started here is kept (`started`),
    /// for the messages that follow; none, and none is kept.
    kept: Option<PathBuf>,
}

/// An agent with its definition for ACP, and its id for `Provider`s.
type Driven = (&'static Agent, &'static agent_hud_agents::acp::Acp);

fn defined(client: &str) -> Option<Driven> {
    let agent = agent_hud_agents::by_id(client)?;
    Some((agent, agent.acp?))
}

impl AcpDriver {
    /// None where Agent HUD drives no client. `config` gives the home and
    /// environment the clients run in.
    pub fn new(requests: Requests, config: StartConfig) -> Option<Self> {
        let helper = Arc::new(PackagedHelper);
        let any = ALL.iter().filter_map(|agent| agent.acp).any(driven_here);
        any.then(|| Self::with(requests, helper, config, None))
    }

    /// Over `helper` (a fake one) and `executable` in place of this
    /// computer's clients, everywhere.
    #[cfg(any(test, feature = "fixtures"))]
    pub fn with_helper(
        requests: Requests,
        helper: Arc<dyn Launch>,
        config: StartConfig,
        executable: PathBuf,
    ) -> Self {
        Self::with(requests, helper, config, Some(executable))
    }

    fn with(
        requests: Requests,
        helper: Arc<dyn Launch>,
        config: StartConfig,
        executable: Option<PathBuf>,
    ) -> Self {
        Self {
            acp: acp::Acp::new(Arc::new(Cards::new(requests)), helper, GRACE),
            config,
            executable,
            kept: None,
        }
    }

    /// Keeps the folder of each session started from now on in `folder`,
    /// which lasts beyond this run of the app.
    pub(crate) fn keeping(mut self, folder: PathBuf) -> Self {
        self.kept = Some(folder);
        self
    }

    /// The file that says where `provider`'s server session `session` was
    /// started; none for an id that is no file name.
    fn kept_at(&self, provider: Provider, session: &str) -> Option<PathBuf> {
        let plain = |c: char| c.is_ascii_alphanumeric() || c == '-' || c == '_';
        let named = !session.is_empty() && session.len() <= 128 && session.chars().all(plain);
        let name = format!("{}-{session}.json", provider.as_str());
        let kept = self.kept.as_ref().filter(|_| named);
        kept.map(|kept| kept.join(name))
    }

    /// Notes that Agent HUD started the server session `session` in
    /// `folder`. Where that cannot be written, no later message goes to it.
    pub(crate) fn started(&self, provider: Provider, session: &str, folder: &Path) {
        if let Some(file) = self.kept_at(provider, session) {
            let _ = super::atomic_json(&file, &serde_json::json!({ "folder": folder }));
        }
    }

    /// The folder Agent HUD started the server session `session` in.
    fn started_in(&self, provider: Provider, session: &str) -> Option<PathBuf> {
        let bytes = std::fs::read(self.kept_at(provider, session)?).ok()?;
        let kept: serde_json::Value = serde_json::from_slice(&bytes).ok()?;
        kept["folder"].as_str().map(PathBuf::from)
    }

    /// `provider`'s definition, where it is driven. A test's executable
    /// stands in for a system's, and not for a client driven on none.
    fn driven(&self, provider: Provider) -> Option<Driven> {
        let here = |acp| match self.executable {
            Some(_) => driven_anywhere(acp),
            None => driven_here(acp),
        };
        defined(provider.as_str()).filter(|(_, acp)| here(acp))
    }

    /// `provider`'s server in the environment a started client gets, while
    /// its command line is installed.
    fn command(&self, provider: Provider) -> Option<AgentCommand> {
        let (agent, acp) = self.driven(provider)?;
        let mut environment = environment(&self.config);
        let executable = match &self.executable {
            Some(executable) => executable.clone(),
            None => {
                let lookup = std::env::vars()
                    .filter(|(key, _)| !super::host::is_path_key(key))
                    .chain(environment.clone())
                    .collect();
                let found = crate::os::find_engines(&self.config.home, &lookup, agent.program?);
                (acp.command_line)(found, &super::starts::read_head)?
            }
        };
        let own = |&(key, value): &(&str, &str)| (key.to_owned(), value.to_owned());
        environment.extend(acp.environment.iter().map(own));
        Some(AgentCommand {
            client: agent.id.into(),
            executable,
            arguments: acp.arguments.iter().map(|&a| a.into()).collect(),
            environment,
            stale: mark(&acp.stale),
            in_use: mark(&acp.in_use),
            oldest: acp.oldest.map(str::to_owned),
            grace_ms: acp.stays.map(|stays| stays.as_millis() as u64),
        })
    }

    /// Whether `provider` can be driven now: its command line is there, and
    /// so is Agent HUD's ACP helper.
    pub(crate) fn ready(&self, provider: Provider) -> bool {
        self.command(provider).is_some() && self.acp.off().is_none()
    }

    /// Why `provider` cannot be driven though its command line is there, for
    /// the person (`Acp::off`).
    pub(crate) fn off(&self, provider: Provider) -> Option<String> {
        self.command(provider).and_then(|_| self.acp.off())
    }

    /// Whether a turn Agent HUD sent still runs in the HUD's session `session`.
    pub(crate) fn running(&self, provider: Provider, session: &str) -> bool {
        self.driven(provider)
            .is_some_and(|(agent, acp)| self.acp.running(agent.id, (acp.server_session)(session)))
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
        let (agent, acp) = self.driven(provider)?;
        let ends = self.acp.ends(agent.id, (acp.server_session)(session));
        let (_, end) = ends.into_iter().find(|(at, _)| *at >= since)?;
        let said = end.words.as_deref().and_then(acp.failure);
        let refused = (end.stop.as_deref() == Some("refusal")).then_some("the model refused");
        let why = end.error.as_deref().or(said).or(refused)?;
        Some(format!("{}: {why}", acp.name))
    }

    /// `text` into the HUD's session `session`, opened in `folder` for it.
    pub(crate) fn send(
        &self,
        provider: Provider,
        session: &str,
        folder: &Path,
        text: &str,
    ) -> Result<(), AcpError> {
        let (acp, command) = self.installed(provider)?;
        no_command(text)?;
        let session = (acp.server_session)(session);
        let sent = self.acp.send(&command, session, folder, text);
        sent.map_err(|error| signed_out(provider, error))
    }

    /// `text` into the HUD's session `session`, where Agent HUD started it
    /// with this server (`started`), and opened in the folder it was
    /// started in; nothing goes to a session it did not start. The server
    /// is not asked for its list of sessions, which has Antigravity's open
    /// every conversation its other programs keep in the same Gemini
    /// folder (`acp-beside-desktop`).
    pub(crate) fn send_to_own(
        &self,
        provider: Provider,
        session: &str,
        text: &str,
    ) -> Result<(), AcpError> {
        let server = defined(provider.as_str()).map(|(_, acp)| (acp.server_session)(session));
        let folder = server.and_then(|server| self.started_in(provider, server));
        let Some(folder) = folder else {
            let words = format!(
                "Agent HUD did not start this session through {}",
                name(provider)
            );
            return Err(AcpError::Failed(words));
        };
        self.send(provider, session, &folder, text)
    }

    /// A new session in `folder` with `text` as its first prompt, what
    /// `asked` names set on it first, as the client names its options
    /// (`agents::acp::Acp::options`, `session/set_config_option`): its HUD
    /// id, once the client took the prompt; the turn runs on.
    pub(crate) fn start(
        &self,
        provider: Provider,
        folder: &Path,
        text: &str,
        asked: &agent_hud_agents::acp::Asked,
    ) -> Result<String, AcpError> {
        let (acp, command) = self.installed(provider)?;
        no_command(text)?;
        let option = |(id, value): (&str, String)| crate::acp::SessionOption {
            id: id.into(),
            value,
        };
        let options: Vec<_> = (acp.options)(asked).into_iter().map(option).collect();
        let started = self.acp.start(&command, folder, text, &options);
        let session = started.map_err(|error| signed_out(provider, error))?;
        self.started(provider, &session, folder);
        Ok((acp.session)(&session))
    }

    fn installed(
        &self,
        provider: Provider,
    ) -> Result<(&'static agent_hud_agents::acp::Acp, AgentCommand), AcpError> {
        let name = name(provider);
        let missing = || AcpError::Unsupported(format!("{name} was not found"));
        let (_, acp) = self.driven(provider).ok_or_else(missing)?;
        Ok((acp, self.command(provider).ok_or_else(missing)?))
    }

    /// Closes the sessions Agent HUD has open and ends the clients' servers:
    /// the app quits.
    pub fn stop(&self) {
        self.acp.stop();
    }
}

/// A server takes words that begin with a slash for a command, and answers
/// even one it does not know as it does a prompt it took. Kimi Code 2.8.1's
/// looks at the first character alone, by its own code; looking past spaces
/// is a precaution. No way to a server leaves this out, whatever was checked
/// before.
fn no_command(text: &str) -> Result<(), AcpError> {
    if text.trim_start().starts_with('/') {
        let words = "ACP servers take no slash commands from Agent HUD";
        return Err(AcpError::Failed(words.into()));
    }
    Ok(())
}

/// What the protocol's own error for a server with no sign-in says
/// (`auth_required`), in lower case.
const SIGN_IN_ASKED: &str = "authentication required";

/// `error`, or, where it is the server asking for a sign-in it keeps apart
/// from its command line's (`agents::acp::Acp::sign_in`), how the person
/// gives it one. Nothing was taken either way.
fn signed_out(provider: Provider, error: AcpError) -> AcpError {
    let AcpError::Failed(words) = &error else {
        return error;
    };
    let told = defined(provider.as_str()).and_then(|(agent, acp)| {
        let program = agent.program?;
        let arguments = acp.sign_in?.join(" ");
        Some(format!(
            "{} is not signed in for the sessions Agent HUD starts. Run `{program} {arguments}` in a terminal, sign in, then try again.",
            acp.name
        ))
    });
    match told {
        Some(told) if words.to_lowercase().contains(SIGN_IN_ASKED) => AcpError::Failed(told),
        _ => error,
    }
}

fn driven_anywhere(acp: &agent_hud_agents::acp::Acp) -> bool {
    use agent_hud_agents::Os;
    let on = |os| acp.driven.on(os).value().is_some();
    [Os::MacOs, Os::Windows, Os::Linux].into_iter().any(on)
}

fn driven_here(acp: &agent_hud_agents::acp::Acp) -> bool {
    acp.driven.on(crate::os::OS).value().is_some()
}

fn mark(mark: &Mark) -> ErrorMark {
    let owned = |list: &[&str]| list.iter().map(|&text| text.into()).collect();
    ErrorMark {
        codes: owned(mark.codes),
        words: owned(mark.words),
    }
}

/// The id Agent HUD keeps `session` by, however it was written.
fn session_of(provider: Provider, session: &str) -> Option<String> {
    defined(provider.as_str()).map(|(_, acp)| (acp.session)((acp.server_session)(session)))
}

/// A client driven through its ACP server, as a sentence names it.
pub fn name(provider: Provider) -> &'static str {
    defined(provider.as_str()).map_or(provider.as_str(), |(_, acp)| acp.name)
}
