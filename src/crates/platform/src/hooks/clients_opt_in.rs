//! The opt-in hooks of one kind going in or out at once: a client's approval
//! hook, or the steer hooks with their own setting.
use super::{found, install, launches, steered, steers_here, Clients, STEER};

impl Clients {
    pub fn steer(&self) -> bool {
        self.steer
    }
    /// Turns the steer hooks on or off, as `set_opted_in` does a client's
    /// approval hook: at once while the hooks are in, else at the next install.
    pub fn set_steer(&mut self, on: bool) -> Result<(), String> {
        let previous = std::mem::replace(&mut self.steer, on);
        let changed = if previous == on {
            Vec::new()
        } else {
            steered().into_iter().map(str::to_owned).collect()
        };
        self.put_changed(&changed, true, |clients| clients.steer = previous)
    }
    /// Puts the changed clients' opt-in hooks (the steer hooks when `steer`,
    /// else the approval hooks) in or out while the hooks are in. When one
    /// cannot, `undo` puts the setting back, every file goes back as it was,
    /// and the error names the client.
    pub(super) fn put_changed(
        &mut self,
        changed: &[String],
        steer: bool,
        undo: impl FnOnce(&mut Self),
    ) -> Result<(), String> {
        if !self.on || changed.is_empty() {
            let notice = self.notice.take();
            self.refresh(notice);
            return Ok(());
        }
        let errors = self.put_opt_in(changed, steer);
        if !errors.is_empty() {
            // Puts back what went in for the other clients.
            undo(self);
            self.put_opt_in(changed, steer);
        }
        let notice = self.notice.take();
        self.refresh(notice);
        if errors.is_empty() {
            Ok(())
        } else {
            Err(errors.join("; "))
        }
    }
    /// Puts each found client's opt-in hooks of one kind (the steer hooks
    /// when `steer`, else the approval hooks) in, or takes them out, as the
    /// settings say; the errors of those that could not.
    fn put_opt_in(&self, sources: &[String], steer: bool) -> Vec<String> {
        let Some(context) = self.context.as_ref() else {
            return Vec::new();
        };
        let found = found(context);
        let mut errors = Vec::new();
        for source in sources {
            if !found.contains(source) || !launches(source, crate::os::OS) {
                continue;
            }
            let opt_in = agent_hud_agents::hooks::hooks_by_id(source)
                .map(|hooks| hooks.all_flags())
                .unwrap_or_default()
                .into_iter()
                .filter(|(flag, opt_in)| *opt_in && (*flag == STEER) == steer);
            for (flag, _) in opt_in {
                let wanted = if steer {
                    self.steer && steers_here(source)
                } else {
                    self.opted_in.contains(source)
                };
                for plan in install::install_plans(context, source, flag, wanted) {
                    if let Err(error) = plan.and_then(|plan| install::apply_plan(&plan)) {
                        errors.push(format!("{source}: {error}"));
                    }
                }
            }
        }
        errors
    }
}
