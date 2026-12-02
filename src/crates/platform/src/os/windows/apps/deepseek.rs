//! DeepSeek Harness's apps: DeepSeek Harness and its 2.x build, DSH NEXT,
//! which can run at once and share one home (agent-hud-open#199).
use super::super::home_dir;
use super::{
    found_executable, installed_in, link, programs, running, running_pids, start, surface, window,
    Environment, BROWSERS, DEEPSEEK,
};
use std::path::{Path, PathBuf};

fn deepseek_executable() -> Option<PathBuf> {
    if let Some(found) = found_executable(DEEPSEEK) {
        return Some(found);
    }
    let home = home_dir().ok()?;
    let env: Environment = std::env::vars().collect();
    installed_in(&home, &env, DEEPSEEK)
        .into_iter()
        .find(|path| path.is_file())
}

/// Whether DeepSeek Harness is here without a registered `dsh://`: its
/// desktop app runs or is installed, or a browser window shows it.
pub(in crate::os) fn registered_deepseek() -> bool {
    !running::processes(programs(DEEPSEEK)).is_empty()
        || deepseek_executable().is_some()
        || window::with_title_containing(&running_pids(BROWSERS), "DeepSeek Harness").is_some()
}

/// Opens Harness's link, `dsh://open` or one naming a session, in the
/// Harness app it belongs to. DeepSeek Harness and DSH NEXT can both run,
/// sharing one home, while `dsh://` names at most one of them. So the app is
/// the one whose process `host` is (the session's plugin host runs as its
/// app's own program), else the running one whose window is in front. Its
/// window comes forward, and the link then goes to it: through `dsh://`
/// (None) when that names it, else, for a session link, to its program, which
/// hands it to the running copy as `dsh://` would. None also when no app
/// runs and the scheme is registered. With no app running, a browser window showing
/// Harness Web comes forward, else an installed Harness starts.
pub(in crate::os) fn open_deepseek(url: &str, host: Option<u32>) -> Option<bool> {
    let session = url != "dsh://open";
    let running = running::processes(programs(DEEPSEEK));
    if running.is_empty() {
        if link::scheme_registered("dsh") {
            return None;
        }
        let browser_pids = running_pids(BROWSERS);
        if let Some(window) = window::with_title_containing(&browser_pids, "DeepSeek Harness") {
            return Some(window::bring_forward(window));
        }
        return Some(
            deepseek_executable().is_some_and(|program| start(&program, session.then_some(url))),
        );
    }
    let pids = running.iter().map(|(pid, _)| *pid).collect::<Vec<_>>();
    let chosen = host.filter(|host| pids.contains(host)).or_else(|| {
        window::of(&pids)
            .first()
            .map(|&window| window::process(window))
    });
    let program = running
        .iter()
        .find(|(pid, _)| Some(*pid) == chosen)
        .map_or(&running[0].1, |(_, path)| path);
    let own = running
        .iter()
        .filter(|(_, path)| same_path(path, program))
        .cloned()
        .collect::<Vec<_>>();
    // Raised here first: a running app asked to show itself by its second
    // copy may not be let in front.
    let own_pids = own.iter().map(|(pid, _)| *pid).collect::<Vec<_>>();
    let raised = window::of(&own_pids)
        .first()
        .is_some_and(|&window| window::bring_forward(window));
    if link::scheme_program("dsh").is_some_and(|registered| same_path(&registered, program)) {
        return None;
    }
    if !session {
        return Some(raised || surface(&own));
    }
    Some(start(program, Some(url)) || raised)
}

fn same_path(a: &Path, b: &Path) -> bool {
    a.to_string_lossy()
        .eq_ignore_ascii_case(&b.to_string_lossy())
}
