//! How a client's command line runs: in the person's shell environment and
//! the configured one, with the folders command lines are installed in on
//! its `PATH`.
use super::super::process::CommandPlan;
use super::*;

impl SessionStarts {
    pub(super) fn plan(
        &self,
        executable: &Path,
        arguments: Vec<String>,
        directory: Option<&Path>,
        seconds: u64,
    ) -> CommandPlan {
        plan(&self.config, executable, arguments, directory, seconds)
    }
}

/// The environment a client starts in, on top of this app's own: what the
/// person's shell sets (`installs::shell_environment`), so a command line
/// runs as it does in their terminal, with the sign-in or proxy only
/// a start-up file names; then the configured variables; and on its `PATH`
/// the shell's folders, then the places command lines are installed in,
/// which a GUI app lacks.
pub(in crate::delivery) fn environment(config: &StartConfig) -> BTreeMap<String, String> {
    environment_given(config, crate::installs::shell_environment())
}
/// [`environment`] with what the shell set stated, as tests do.
pub(super) fn environment_given(
    config: &StartConfig,
    shell: Option<(Vec<PathBuf>, BTreeMap<String, String>)>,
) -> BTreeMap<String, String> {
    let (shell_path, mut env) = shell.unwrap_or_default();
    env.extend(config.environment.clone());
    let path_key = env.keys().find(|key| host::is_path_key(key)).cloned();
    let base = path_key
        .and_then(|key| env.remove(&key))
        .map(std::ffi::OsString::from)
        .or_else(|| std::env::var_os("PATH"))
        .unwrap_or_default();
    let mut folders = shell_path;
    folders.extend([config.home.join(".local/bin"), config.home.join(".bun/bin")]);
    folders.extend(host::command_folders());
    folders.extend(std::env::split_paths(&base));
    let mut seen = std::collections::HashSet::new();
    folders.retain(|folder| seen.insert(folder.clone()));
    if let Ok(path) = std::env::join_paths(folders) {
        env.insert("PATH".into(), path.to_string_lossy().into_owned());
    }
    env
}
/// The environment a client started for `config` sees: this app's own, with
/// the configured variables and the command folders on its `PATH`.
pub(in crate::delivery) fn client_environment(config: &StartConfig) -> HashMap<String, String> {
    std::env::vars()
        .filter(|(key, _)| !host::is_path_key(key))
        .chain(environment(config))
        .collect()
}
pub(in crate::delivery) fn plan(
    config: &StartConfig,
    executable: &Path,
    arguments: Vec<String>,
    directory: Option<&Path>,
    seconds: u64,
) -> CommandPlan {
    CommandPlan {
        executable: executable.into(),
        arguments,
        directory: directory.map(Path::to_path_buf),
        environment: environment(config),
        timeout: Duration::from_secs(seconds),
    }
}

impl StartConfig {
    /// A client's command line now, by the name its descriptor gives: the
    /// path set in Settings, else looked for at this use.
    pub(in crate::delivery) fn program(&self, name: &str) -> Option<PathBuf> {
        crate::os::find_engine(&self.home, &client_environment(self), name)
    }
    /// The folders `location` names for a client started here.
    pub(in crate::delivery) fn folders(
        &self,
        location: &agent_hud_agents::Location,
    ) -> Vec<PathBuf> {
        crate::os::resolve(&self.home, &client_environment(self), location)
    }
    /// Claude Code's command line now, as the install record has it: the
    /// path set in Settings, else looked for at this use. A fixed one, as
    /// tests give, is the only one; an empty fixed path says there is none.
    ///
    /// Never the copy the Claude desktop app carries: it has no sign-in of
    /// its own (the desktop app hands one to each it starts), so a session
    /// started with it asks the person to sign in again. With only the
    /// desktop app here, Claude sessions are not started.
    pub fn claude(&self) -> Option<PathBuf> {
        match &self.claude_executable {
            Some(fixed) => {
                // A host may have saved an npm shim before its target changed.
                if fixed.as_os_str().is_empty()
                    || crate::os::incompatible_engine("claude", fixed, &client_environment(self))
                {
                    return None;
                }
                Some(fixed.clone())
            }
            None => own_program(crate::installs::programs(
                &self.home,
                &client_environment(self),
                "claude",
            )),
        }
    }
}

/// The first copy of a command line that is the person's own, not one an
/// app carries inside itself.
pub(super) fn own_program(programs: crate::installs::Programs) -> Option<PathBuf> {
    programs
        .found
        .into_iter()
        .find(|program| program.source != crate::installs::Source::App)
        .map(|program| program.path)
}
