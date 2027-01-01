//! Clients driven through their own ACP servers (`kimi acp`, `agy acp`), for
//! what their hooks cannot do: a message into a session that sits idle
//! (`wake`) and a new session (`SessionStarts`). Antigravity's is driven for
//! starts and follow-ups in its own store, and for a single turn at a time
//! in a released terminal session (`terminal`). What differs
//! between the clients is each agent's definition (`agents::acp::Acp`). One driver per app, made where
//! `LocalClients` is (`LocalClients::with_acp`); the clients' permission
//! requests become the HUD's cards (`Cards`).
mod cards;
mod found;
mod images;
mod left;
mod modes;
mod own;
mod queue;
mod server;
mod steer;
mod terminal;
#[cfg(test)]
mod tests;
mod wake;

use super::{starts::environment, Provider, StartConfig};
use crate::acp::{self, Acp, AcpError, AgentCommand, ErrorMark, Launch, PackagedHelper};
pub use agent_hud_agents::acp::standing;
use agent_hud_agents::{acp::Mark, Agent, ALL};
use agent_hud_core::requests::Requests;
pub use cards::Cards;
pub(super) use images::prompt;
pub use own::AcpStatus;
use std::{
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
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
    /// for the messages that follow; none, and none is kept. Every copy of
    /// the driver has the same.
    kept: Arc<Mutex<Option<PathBuf>>>,
    /// Shared with the idle listener, which is installed before with_acp.
    manager_folders: Arc<std::sync::OnceLock<Arc<super::manager_folders::ManagerFolders>>>,
    /// The messages that wait for a turn of Agent HUD's to end (`queue`).
    waiting: queue::Waiting,
    /// The servers refused as older than is driven (`own`).
    old: Arc<Mutex<Old>>,
    /// The sessions a turn of this run runs in (`left`).
    live: Arc<Mutex<Live>>,
    /// Each session's permission mode: the one it was started or last sent
    /// in, and one the person changed it to that the next send sets first.
    modes: Arc<Mutex<Modes>>,
    /// Each client's command line as last looked up (`found`).
    found: Arc<Mutex<found::Found>>,
}

use modes::Modes;

/// By client and the server's session.
type Live = std::collections::HashSet<(Provider, String)>;

/// Each refused server's command line, and the version it named.
type Old = std::collections::HashMap<Provider, (own::Stamp, String)>;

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
        let driver = Self {
            acp: acp::Acp::new(Arc::new(Cards::new(requests)), helper, GRACE),
            config,
            executable,
            kept: Arc::default(),
            manager_folders: Arc::default(),
            waiting: queue::Waiting::default(),
            old: Arc::default(),
            live: Arc::default(),
            modes: Arc::default(),
            found: Arc::default(),
        };
        driver.send_when_idle();
        driver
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

    /// What `provider`'s server said of itself when it was last started in
    /// this run of the app: its version, what it offers, and the ways it is
    /// signed in to. None before that.
    pub fn about(&self, provider: Provider) -> Option<crate::acp::AgentAbout> {
        let (agent, _) = self.driven(provider)?;
        self.acp.about(agent.id)
    }

    /// `provider`'s server in the environment a started client gets, while
    /// its command line is installed.
    fn command(&self, provider: Provider) -> Option<AgentCommand> {
        let (agent, acp) = self.driven(provider)?;
        let mut environment = environment(&self.config);
        let executable = match (&self.executable, self.named(provider)) {
            (Some(executable), _) => executable.clone(),
            (None, Some(named)) => named,
            (None, None) => self.found(provider, || {
                let lookup = std::env::vars()
                    .filter(|(key, _)| !super::host::is_path_key(key))
                    .chain(environment.clone())
                    .collect();
                let found = crate::os::find_engines(&self.config.home, &lookup, agent.program?);
                (acp.command_line)(found, &super::starts::read_head)
            })?,
        };
        let own = |&(key, value): &(&str, &str)| (key.to_owned(), value.to_owned());
        environment.extend(acp.environment.iter().map(own));
        Some(AgentCommand {
            client: agent.id.into(),
            executable,
            arguments: acp.arguments.iter().map(|&a| a.into()).collect(),
            environment,
            stale: acp.stale.as_ref().map(mark).unwrap_or_default(),
            in_use: acp.in_use.as_ref().map(mark).unwrap_or_default(),
            v1: acp.v1,
            oldest: acp.oldest.map(str::to_owned),
            grace_ms: acp.stays.map(|stays| stays.as_millis() as u64),
            lock: acp.lock.map(|lock| lock(&self.config.home)),
        })
    }

    /// Whether `provider` can be driven now: its command line is there, and
    /// so is Agent HUD's ACP helper.
    pub(crate) fn ready(&self, provider: Provider) -> bool {
        self.command(provider).is_some()
            && self.acp.off().is_none()
            && self.refused_as_old(provider).is_none()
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

    /// `text` into the HUD's session `session`, opened in `folder` for it,
    /// in the mode the person changed it to since, if they did (`want_mode`).
    pub(crate) fn send(
        &self,
        provider: Provider,
        session: &str,
        folder: &Path,
        text: &str,
    ) -> Result<(), AcpError> {
        let (acp, command) = self.installed(provider)?;
        self.send_with(
            provider,
            (acp.server_session)(session),
            folder,
            text.into(),
            &command,
            &Default::default(),
        )
        .map_err(|error| self.told(provider, error))
    }

    fn send_with(
        &self,
        provider: Provider,
        session: &str,
        folder: &Path,
        prompt: acp::Prompt,
        command: &AgentCommand,
        asked: &agent_hud_agents::acp::Asked,
    ) -> Result<(), AcpError> {
        no_command(&prompt.text)?;
        let (_, acp) = defined(provider.as_str())
            .ok_or_else(|| AcpError::Unsupported(name(provider).into()))?;
        let (wanted, options) = self.wanted_options(provider, acp, session, asked);
        let sent = self.acp.send(command, session, folder, prompt, &options);
        if sent.is_ok() {
            self.mode_set(provider, session, wanted);
        }
        sent
    }

    /// A new session in `folder` with `text` as its first prompt, what
    /// `asked` names set on it first, as the client names its options
    /// (`agents::acp::Acp::options`, `session/set_config_option`): its HUD
    /// id, once the client took the prompt; the turn runs on.
    pub(crate) fn start(
        &self,
        provider: Provider,
        folder: &Path,
        prompt: impl Into<acp::Prompt>,
        asked: &agent_hud_agents::acp::Asked,
    ) -> Result<(String, Option<String>), AcpError> {
        let (acp, command) = self.installed(provider)?;
        let prompt = prompt.into();
        no_command(&prompt.text)?;
        // Only a client whose later messages go by Agent HUD's own notes
        // has turns noted, and left ones to stop first.
        let noted = !provider.over_acp();
        if noted {
            self.halt_left(provider)?;
        }
        let option = |(id, value): (&str, String)| crate::acp::SessionOption {
            id: id.into(),
            value,
        };
        let options: Vec<_> = (acp.options)(asked).into_iter().map(option).collect();
        let started = self.acp.start(&command, folder, prompt, &options);
        let session = started.map_err(|error| self.told(provider, error))?;
        self.mode_set(provider, &session, asked.permission.map(str::to_owned));
        let noted = match noted {
            true => {
                self.turn_began(provider, &session, folder, None);
                self.started(provider, &session, folder)
            }
            false => Ok(()),
        };
        let unnoted = noted.err().map(|error| {
            format!("The session started, but Agent HUD could not note where ({error}): later messages to it will not go")
        });
        Ok(((acp.session)(&session), unnoted))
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
        self.stop_running();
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

/// An error's words, whichever it is.
fn words(error: AcpError) -> String {
    match error {
        AcpError::InUse(words)
        | AcpError::Old(words)
        | AcpError::SignedOut(words)
        | AcpError::Unsupported(words)
        | AcpError::Failed(words)
        | AcpError::Uncertain(words) => words,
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
