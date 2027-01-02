//! Antigravity starts a session as a headless run of its command line while
//! its language server is closed and Agent HUD cannot drive its ACP server
//! (`start_antigravity`), and the language server is then never looked for.
//! Unlike the ACP server, the run keeps its conversation in the command
//! line's own folder, where an `agy` older than 1.5.24 resumes what another
//! one runs (`agents::antigravity::acp`).
//! `agy` takes its prompts as lines on its standard input (`--input-format
//! stream-json`), so the words are never an argument: none can be read as an
//! option, such as the one that skips its permission checks, or show in the
//! system's process list. With one line and its input closed, it runs one
//! turn and ends. Its first event names the new conversation.
//!
//! No option touches permissions: the run goes by the person's own settings.
//! Nobody is asked. A tool that would need an answer is turned down, and the
//! turn goes on (antigravity.google/docs/cli/headless).
use super::super::process::ProcessOutput;
use super::runs::plain_text;
use super::*;
use agent_hud_agents::antigravity::process::{first_command_line, PROGRAM};

/// How long a start waits for the new conversation's id: `agy` signs in
/// before it names one.
const NAMED: Duration = crate::delivery::DELIVERY_TIMEOUT;

impl SessionStarts {
    /// Whether Antigravity's language server may be used. While it may not,
    /// its command line does everything here.
    pub(super) fn antigravity_service(&self) -> bool {
        closed_entirely(self.access, Provider::Antigravity, Use::LocalService).is_none()
    }
    /// In smart mode prefer the running Desktop service. An installed
    /// app, the IDE and agy's own language server do not count as Desktop.
    pub(super) fn antigravity_apps(&self) -> (StartApp, Vec<StartApp>) {
        use agent_hud_agents::brand::Kind;
        use StartApp::{Cli, Desktop};
        match pinned_kind() {
            Some(Kind::Cli) => return (Cli, vec![]),
            Some(_) => return (Desktop, vec![]),
            None => {}
        }
        if !self.antigravity_service() {
            (Cli, vec![])
        } else if self.agy().is_err() {
            (Desktop, vec![])
        } else if (self.antigravity_running)() {
            (Desktop, vec![Desktop, Cli])
        } else {
            (Cli, vec![])
        }
    }
    pub fn agy_starts(&self) -> bool {
        self.antigravity_apps().0 == StartApp::Cli
    }
    pub(super) fn start_antigravity_headless(
        &self,
        folder: &Path,
        request: &StartRequest,
        register_project: bool,
    ) -> Result<StartReceipt> {
        let mut arguments = ["--input-format", "stream-json"].map(String::from).to_vec();
        arguments.extend(["--output-format", "stream-json"].map(String::from));
        if let Some(model) = request.model.as_deref() {
            // Never a word `agy` reads as an option. It checks the name
            // itself, and refuses one it does not know.
            if !valid_slug(model) {
                return Err(Failure::InvalidInput(format!(
                    "Antigravity has no model named {model}"
                )));
            }
            arguments.extend(["--model".into(), model.to_owned()]);
        }
        let program = self.agy()?;
        if register_project {
            // Only newer headless clients expose these project options.
            // ACP handles its own session/new with cwd.
            let help = self
                .runner
                .run(&self.plan(&program, vec!["--help".into()], None, 5));
            if let Some(help) = help
                .ok()
                .filter(|help| help.code == Some(0) && !help.timed_out)
            {
                let has = |flag: &str| {
                    [&help.stdout, &help.stderr].iter().any(|bytes| {
                        String::from_utf8_lossy(bytes)
                            .split_whitespace()
                            .any(|word| word == flag)
                    })
                };
                let projects = self.antigravity_projects(&self.client_environment());
                match antigravity::projects_holding(folder, &projects).as_slice() {
                    [] if has("--new-project") => arguments.push("--new-project".into()),
                    [] if has("--project") => arguments.extend([
                        "--project".into(),
                        antigravity::ensure_project(folder, &projects)?,
                    ]),
                    [id] if has("--project") => arguments.extend(["--project".into(), id.clone()]),
                    _ => {}
                }
            }
        }
        let prompt =
            serde_json::json!({"event": "user", "message": {"content": request.text}}).to_string();
        let launched = self.runner.launch_printing(
            &self.run_plan(&program, arguments, folder),
            &format!("{prompt}\n"),
            &self.receipts,
        )?;
        let began = std::time::Instant::now();
        loop {
            // Read before what it printed, so nothing it printed is missed.
            let ended = launched.ended();
            let printed = launched.printed();
            let id = conversation(&printed);
            let failed = ended.as_ref().and_then(|ended| failure(&printed, ended));
            let (state, reason) = match (&id, &ended) {
                // The prompt may have run before the turn failed, so this is
                // not refused: a refused start may be asked for again.
                (Some(_), _) if failed.is_some() => ("uncertain", failed),
                (Some(_), _) => ("started", None),
                (None, Some(ended)) if ended.code.is_some_and(|code| code != 0) => {
                    return Err(Failure::Rejected(match failed {
                        Some(why) => format!("Antigravity CLI did not start a session: {why}"),
                        None => "Antigravity CLI did not start a session".into(),
                    }))
                }
                (None, Some(_)) => return Err(Failure::AcceptanceUncertain),
                (None, None) if began.elapsed() >= NAMED => (
                    "uncertain",
                    Some("Antigravity CLI is running but has not named its session yet".into()),
                ),
                (None, None) => {
                    std::thread::sleep(Duration::from_millis(250));
                    continue;
                }
            };
            return Ok(StartReceipt {
                channel: Some(agent_hud_agents::brand::Means::Run),
                code: None,
                words: None,
                provider: Provider::Antigravity,
                request_id: request.request_id.clone(),
                session_id: id,
                thread_id: None,
                turn_id: None,
                state: state.into(),
                reason,
                job_id: None,
                handoff_pending: false,
                permission: None,
            });
        }
    }
    /// The models `agy models` lists: each line a name for `--model`, then
    /// the one its picker shows. It does not say which one is the default.
    pub(super) fn antigravity_cli_models(&self) -> Result<models::Models> {
        let output = self
            .runner
            .run(&self.plan(&self.agy()?, vec!["models".into()], None, 30))?;
        if output.timed_out {
            return Err(Failure::TimedOut);
        }
        let models = listed(&String::from_utf8_lossy(&output.stdout));
        if output.code != Some(0) || models.is_empty() {
            return Err(Failure::Unavailable(match last_line(&output.stderr) {
                Some(why) => format!("Antigravity CLI could not list its models: {why}"),
                None => "Antigravity CLI could not list its models".into(),
            }));
        }
        Ok(models::Models {
            provider: Provider::Antigravity,
            default: None,
            default_reasoning_effort: None,
            models,
            aliases: false,
        })
    }
    /// The command line, while it may be run at all: everything here that
    /// starts it takes it from here. Never the launcher of Antigravity's
    /// desktop IDE, which goes by the same name.
    pub(super) fn agy(&self) -> Result<PathBuf> {
        if let Some(rule) = closed_entirely(self.access, Provider::Antigravity, Use::CommandLine) {
            return Err(Failure::Unsupported(closed_notice(self.access, rule)));
        }
        self.agy_program()
            .ok_or_else(|| Failure::Unavailable("Antigravity CLI was not found".into()))
    }
    /// The command line, looked for each time ([`installed_agy`]); in tests
    /// that name the command lines, only one they name.
    pub(super) fn agy_program(&self) -> Option<PathBuf> {
        match &self.commands {
            Some(commands) if self.config.antigravity_executable.is_none() => {
                let named = commands.get(&Provider::Antigravity).cloned();
                first_command_line(named, read_head)
            }
            _ => installed_agy(&self.config),
        }
    }
}

/// Antigravity's command line as a start for `config` would take it now,
/// looked for each time: one installed after Agent HUD started is found
/// without a restart. A configured one, as tests give, is the only one.
pub fn installed_agy(config: &StartConfig) -> Option<PathBuf> {
    let programs = match &config.antigravity_executable {
        Some(fixed) => vec![fixed.clone()],
        None => {
            let look =
                crate::installs::programs(&config.home, &client_environment(config), PROGRAM);
            // The path the person set in Settings is theirs to decide, so
            // it is not asked whether it is the IDE's launcher.
            if look.written.is_some() {
                return look.found.into_iter().next().map(|found| found.path);
            }
            look.paths()
        }
    };
    first_command_line(programs, read_head)
}

/// A file's first `limit` bytes; None when it can't be read.
pub(crate) fn read_head(path: &Path, limit: u64) -> Option<Vec<u8>> {
    use std::io::Read;
    let mut contents = Vec::new();
    fs::File::open(path)
        .and_then(|file| file.take(limit).read_to_end(&mut contents))
        .ok()
        .map(|_| contents)
}

/// The events in what `agy` printed; a line it is still writing is none yet.
fn events(printed: &[u8]) -> impl DoubleEndedIterator<Item = Value> + '_ {
    printed
        .split(|byte| *byte == b'\n')
        .filter_map(|line| serde_json::from_slice(line).ok())
}

/// The conversation its first event (`init`) names.
fn conversation(printed: &[u8]) -> Option<String> {
    events(printed)
        .filter(|event| event["event"] == "init")
        .find_map(|event| {
            let id = event["conversation_id"].as_str()?;
            valid_uuid(id).then(|| agent_hud_agents::antigravity::acp::session(id))
        })
}

/// Why a run that ended badly did: its result's own error, else the last
/// line it wrote for a person. None for one that went well.
fn failure(printed: &[u8], ended: &ProcessOutput) -> Option<String> {
    let result = events(printed).rfind(|event| event["event"] == "result");
    let result = result.as_ref().map(|event| &event["result"]);
    let error = result
        .filter(|result| result["status"] != "SUCCESS")
        .and_then(|result| result["error"].as_str())
        .and_then(|error| said(error.lines().next().unwrap_or_default()));
    if error.is_none() && ended.code == Some(0) {
        return None;
    }
    error.or_else(|| last_line(&ended.stderr)).or_else(|| {
        Some(match ended.code {
            Some(code) => format!("it ended with code {code}"),
            None => "it was stopped".into(),
        })
    })
}

fn last_line(printed: &[u8]) -> Option<String> {
    let printed = plain_text(&String::from_utf8_lossy(printed));
    printed.lines().rev().find_map(said)
}

fn said(line: &str) -> Option<String> {
    let line = line.trim();
    (!line.is_empty()).then(|| line.chars().take(400).collect())
}

fn listed(printed: &str) -> Vec<models::Model> {
    // Two spaces for a tab, which is a control character.
    plain_text(&printed.replace('\t', "  "))
        .lines()
        .filter_map(|line| {
            // Columns are two spaces or more apart, which a sentence's words
            // are not.
            let (id, name) = line.trim().split_once("  ")?;
            let name = name.trim();
            (valid_slug(id) && !name.is_empty()).then(|| models::Model {
                id: id.into(),
                name: name.into(),
                quota: None,
                supported_reasoning_efforts: None,
                parameters: None,
                default_reasoning_effort: None,
            })
        })
        .collect()
}

fn valid_slug(name: &str) -> bool {
    name.starts_with(|c: char| c.is_ascii_alphanumeric())
        && name.len() <= 128
        && name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"-_./:".contains(&b))
}

/// The kind of engine the person chose alone for Antigravity, where one is.
fn pinned_kind() -> Option<agent_hud_agents::brand::Kind> {
    crate::brand::chosen(&agent_hud_agents::antigravity::brand::BRAND).kind()
}
