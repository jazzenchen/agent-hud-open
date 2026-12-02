//! Explicit installation coordinator. Status is refreshed only at delegation or
//! a user setting action, never by the five-second snapshot projection.
use super::{install, observers, InstallContext};
use agent_hud_core::l10n::tr;
use serde_json::{json, Value};
#[derive(Default)]
pub(super) struct Clients {
    context: Option<InstallContext>,
    rows: Vec<Value>,
    notice: Option<String>,
    /// The clients whose opt-in approval hooks the user turned on.
    opted_in: Vec<String>,
    /// Whether the steer hooks go in: "Steer Codex through its hooks", a
    /// setting of its own (`codexHookSteer`).
    steer: bool,
    /// Whether the clients' hooks are in: the last install put them in.
    on: bool,
    /// Agent HUD's hook channel folder, written into the observer scripts
    /// whose mailbox hands their sessions messages (`observers::script`).
    channel: Option<std::path::PathBuf>,
}
/// Every hook the client has, in install order, each with whether it goes
/// in: an approval hook that waits for the user only once they turned it on
/// (`opted_in`), the steer hooks only with their own setting (`steer`).
fn flags(source: &str, opted_in: bool, steer: bool) -> Vec<(&'static str, bool)> {
    agent_hud_agents::hooks::hooks_by_id(source)
        .map(|hooks| hooks.all_flags())
        .unwrap_or_default()
        .into_iter()
        .map(|(flag, opt_in)| {
            let wanted = if flag == STEER {
                steer && steers_here(source)
            } else {
                opted_in || !opt_in
            };
            (flag, wanted)
        })
        .collect()
}
/// The steer hooks' flag.
const STEER: &str = "--steer-hook";
/// Whether `source` takes a steer through its own hooks on this operating
/// system (`agent_hud_agents::hooks::steer`).
pub fn steers_here(source: &str) -> bool {
    agent_hud_agents::hooks::hooks_by_id(source)
        .and_then(|hooks| hooks.steer.as_ref())
        .is_some_and(|steer| steer.on.on(crate::os::OS).value().is_some())
}
/// Whether the client's hooks have a way to launch on `os`. Where they have
/// none (Antigravity's on Windows) its settings are left alone, and that is
/// not a failure of the switch: the other clients' hooks still go in.
fn launches(source: &str, os: agent_hud_agents::Os) -> bool {
    agent_hud_agents::hooks::hooks_by_id(source)
        .is_some_and(|hooks| hooks.launch.on(os).value().is_some())
}
/// Whether Agent HUD puts `source`'s hooks in on `os`. Where it does not, a
/// client that takes messages through its hooks cannot take one there (Open #89).
pub fn launches_on(source: &str, os: agent_hud_agents::Os) -> bool {
    launches(source, os)
}
/// Whether Agent HUD puts `source`'s hooks in on this operating system. Where
/// it does not, a client that takes messages through its hooks cannot take
/// one here (Open #89).
pub fn launches_here(source: &str) -> bool {
    launches(source, crate::os::OS)
}
/// An operating system's name as people read it.
pub fn os_name(os: agent_hud_agents::Os) -> &'static str {
    match os {
        agent_hud_agents::Os::MacOs => "macOS",
        agent_hud_agents::Os::Windows => "Windows",
        agent_hud_agents::Os::Linux => "Linux",
    }
}
/// This operating system's name as people read it.
pub fn system_name() -> &'static str {
    os_name(crate::os::OS)
}
/// Why a client found here has no hooks: Agent HUD does not put them in on
/// `os` yet. Shared by Settings and delivery capabilities so every surface
/// uses the same localized notice (Open #115).
pub(crate) fn unsupported_notice_on(source: &str, os: agent_hud_agents::Os) -> String {
    let system = os_name(os);
    if crate::delivery::Provider::parse(source).is_some_and(|p| p.uses_hook_channel()) {
        tr!("Agent HUD doesn't put this client's hooks in on {{system}} yet, so its sessions can send agent messages but can't take them.", system = system)
    } else {
        tr!(
            "Agent HUD doesn't put this client's hooks in on {{system}} yet.",
            system = system
        )
    }
}
fn unsupported_notice(source: &str) -> String {
    unsupported_notice_on(source, crate::os::OS)
}
/// Whether the client reports its sessions through an observer plugin.
fn observed(source: &str) -> bool {
    agent_hud_agents::by_id(source).is_some_and(|agent| agent.observer.is_some())
}
/// Whether Agent HUD's `flag` hook is in one of `source`'s settings files
/// now, current or not: taking it out would change one.
fn ours_in(context: &InstallContext, source: &str, flag: &str) -> bool {
    install::install_plans(context, source, flag, false)
        .into_iter()
        .any(|plan| plan.is_ok_and(|plan| plan.changed))
}
/// The clients that take a steer through their own hooks here.
fn steered() -> Vec<&'static str> {
    agent_hud_agents::ALL
        .iter()
        .map(|agent| agent.id)
        .filter(|id| steers_here(id))
        .collect()
}
/// The clients found on this computer, whose settings the hooks go into.
fn found(context: &InstallContext) -> Vec<String> {
    crate::discovery::discover_at(&context.home, &context.environment)
        .into_iter()
        .filter(|p| p.installed || p.configured || p.usage)
        .map(|p| p.id)
        .collect()
}
impl Clients {
    /// The installer for the clients, with the hook channel folder the
    /// observers' mailboxes read.
    pub(super) fn with_channel(channel: std::path::PathBuf) -> Self {
        Self {
            channel: Some(channel),
            ..Self::default()
        }
    }
    pub(super) fn context(&self) -> Option<&InstallContext> {
        self.context.as_ref()
    }
    pub fn delegate(&mut self, context: InstallContext) -> Result<(), String> {
        install::canonical(&context)?;
        self.context = Some(context);
        self.refresh(None);
        Ok(())
    }
    /// Puts in, or takes out, every found client's hooks and observer. A client that fails is left out and named in
    /// the notice; the others still go in, so one broken client folder never turns the switch off (Open #16). The
    /// error is only what stops every client.
    pub fn install(&mut self, enabled: bool) -> Result<(), String> {
        let context=self.context.as_ref().ok_or_else(|| tr!("No fixed hook-owner executable has been delegated; no client configuration was changed"))?;
        if enabled {
            install::canonical(context)?;
        }
        self.on = enabled;
        let mut errors = Vec::new();
        for source in found(context) {
            if observed(&source) {
                if let Err(error) =
                    observers::observer_plan(context, &source, enabled, self.channel.as_deref())
                        .and_then(|plan| observers::apply_observer_plan(&plan))
                {
                    errors.push(format!("{source}: {error}"));
                }
            }
            // Removing ours stays possible everywhere, the hooks that wait
            // for the user included; adding only where the hooks can launch,
            // and an opt-in hook only once the user turned it on.
            let hooked = !enabled || launches(&source, crate::os::OS);
            let opted_in = self.opted_in.contains(&source);
            // A client that stops running changed hooks until the user
            // reviews them (Codex) keeps ours as they are; only a missing
            // one goes in, and an older one when the user asks (`update`).
            let kept = enabled && agent_hud_agents::hooks::asks_again(&source);
            // Every settings file, one per profile where the client keeps
            // them: a file that cannot be changed leaves the others to go in.
            for (flag, wanted) in flags(&source, opted_in, self.steer)
                .into_iter()
                .filter(|_| hooked)
            {
                if kept && wanted && ours_in(context, &source, flag) {
                    continue;
                }
                for plan in install::install_plans(context, &source, flag, enabled && wanted) {
                    if let Err(error) = plan.and_then(|plan| install::apply_plan(&plan)) {
                        errors.push(format!("{source}: {error}"));
                    }
                }
            }
        }
        self.refresh((!errors.is_empty()).then(|| errors.join("; ")));
        Ok(())
    }
    /// Brings `source`'s hooks up to this copy, the ones a client keeps
    /// until the user reviews them included: only when the user asks.
    pub fn update(&mut self, source: &str) -> Result<(), String> {
        let context = self.context.as_ref().ok_or_else(|| tr!("No fixed hook-owner executable has been delegated; no client configuration was changed"))?;
        install::canonical(context)?;
        if !launches(source, crate::os::OS) {
            return Err(unsupported_notice(source));
        }
        let mut errors = Vec::new();
        let opted_in = self.opted_in.iter().any(|kept| kept == source);
        for (flag, wanted) in flags(source, opted_in, self.steer) {
            for plan in install::install_plans(context, source, flag, wanted) {
                if let Err(error) = plan.and_then(|plan| install::apply_plan(&plan)) {
                    errors.push(error);
                }
            }
        }
        let notice = self.notice.take();
        self.refresh(notice);
        if errors.is_empty() {
            Ok(())
        } else {
            Err(errors.join("; "))
        }
    }
    pub fn opted_in(&self) -> &[String] {
        &self.opted_in
    }
    /// Turns the opt-in hooks of the clients in `sources` on and every other
    /// client's off. While the hooks are in, a changed client's opt-in hooks
    /// go in or come out at once and its other hooks stay as they are; else
    /// the next install follows the list. When one cannot, the list and
    /// every file stay as they were and the error names the client.
    pub fn set_opted_in(&mut self, sources: Vec<String>) -> Result<(), String> {
        let previous = std::mem::replace(&mut self.opted_in, sources);
        let changed: Vec<String> = previous
            .iter()
            .chain(&self.opted_in)
            .filter(|source| previous.contains(source) != self.opted_in.contains(source))
            .cloned()
            .collect();
        self.put_changed(&changed, false, |clients| clients.opted_in = previous)
    }
    fn refresh(&mut self, notice: Option<String>) {
        self.notice = notice;
        self.rows.clear();
        let Some(context) = self.context.as_ref() else {
            return;
        };
        for source in found(context) {
            let mut known = false;
            let mut installed = true;
            // Ours is there but not as this copy writes it.
            let mut older = false;
            let mut error = None;
            if observed(&source) {
                known = true;
                match observers::observer_plan(context, &source, true, self.channel.as_deref()) {
                    Ok(plan) => installed &= !plan.changed,
                    Err(e) => {
                        installed = false;
                        error = Some(e);
                    }
                }
            }
            let hooked = launches(&source, crate::os::OS);
            let wanted = flags(&source, self.opted_in.contains(&source), self.steer)
                .into_iter()
                .filter(|(_, wanted)| *wanted && hooked);
            for (flag, _) in wanted {
                known = true;
                let ours = ours_in(context, &source, flag);
                for plan in install::install_plans(context, &source, flag, true) {
                    match plan {
                        Ok(plan) => {
                            installed &= !plan.changed;
                            older |= plan.changed && ours;
                        }
                        Err(e) => {
                            installed = false;
                            error = Some(e);
                        }
                    }
                }
            }
            if !known
                && !hooked
                && agent_hud_agents::hooks::hooks_by_id(&source)
                    .is_some_and(|hooks| !hooks.all_flags().is_empty())
            {
                self.rows.push(json!({"source":source,"installed":false,
                    "unsupported":true,"notice":unsupported_notice(&source)}));
                continue;
            }
            if known {
                // Installed hooks some clients run only after a step in the client.
                let notice = error.or_else(|| {
                    installed
                        .then(|| agent_hud_agents::hooks::setup_step(&source))
                        .flatten()
                });
                // there, missing, or ours but older than this copy's.
                let state = match (installed, older) {
                    (true, _) => "there",
                    (false, true) => "older",
                    (false, false) => "missing",
                };
                self.rows.push(json!({"source":source,"installed":installed,
                    "state":state,"notice":notice}));
            }
        }
    }
    pub fn status(&self, enabled: bool, desired: bool) -> Value {
        let installed = self.rows.iter().any(|row| row["installed"] == true);
        let notice = self.notice.clone().or_else(|| {
            self.context.is_none().then(|| {
                let copy = crate::launched_executable()
                    .map(|path| path.display().to_string())
                    .unwrap_or_default();
                tr!(
                    "Only the installed Agent HUD can install client hooks; this copy is at {{copy}}. Client settings are unchanged.",
                    copy = copy
                )
            })
        });
        json!({"supported":true,"enabled":enabled,"desired":desired,"installed":installed,"installable":self.context.is_some(),"notice":notice,"clients":self.rows,"steers":steered()})
    }
}

#[path = "clients_opt_in.rs"]
mod opt_in;
#[cfg(test)]
#[path = "clients_tests.rs"]
mod tests;
