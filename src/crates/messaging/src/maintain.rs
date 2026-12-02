//! The look every 5 seconds: what became of the messages that still wait.
use super::*;

impl Messaging {
    /// Captures each waiting Claude Code or DeepSeek Harness message's state
    /// while the plugin's file still says it (its files go a minute after
    /// they are taken), and forgets messages older than a week.
    /// Whether any message still waits for something maintenance does: its
    /// delivery to be captured, its answer to be thrown back, or its session
    /// to be opened for it.
    pub fn waiting(&self) -> bool {
        self.journal.pending() || self.holding() || self.wakeable().next().is_some()
    }
    /// The 5-second look under the lock; the checks and follow-ups it plans
    /// are delivered with the lock let go, then `finish`ed.
    pub fn plan_maintenance(&mut self, host: &Host<'_>, now: i64) -> Vec<Pending> {
        self.preferences = Preferences::read(&host.snapshot["settings"]);
        // A follow-up steers by it with no tool called since the app started.
        self.sync_hook_steer(host);
        let clients = self.clients.clone();
        let mut planned = Vec::new();
        // Until a call names the sessions, as after the app opens, none reads
        // loaded: a waiting message would seem stuck.
        if self.holding() {
            clients.add_targets(sessions_targets(host.snapshot));
        }
        // While agent messages are off, only what the person has goes on.
        if !self.preferences.enabled {
            if self.look_at_held(host, now) {
                self.journal.save();
            }
            self.plan_told(host, now, &mut planned);
            return planned;
        }
        let mut changed = self.journal.prune(now);
        changed |= self.fly_answers(host, now);
        changed |= self.follow_ups(host, now, &mut planned);
        changed |= self.capture(&clients);
        changed |= self.note_hook_failures();
        changed |= self.look_at_held(host, now);
        if changed {
            self.journal.save();
        }
        self.release_after_a_stop(host);
        self.plan_told(host, now, &mut planned);
        self.plan_wakes(host, now, &mut planned);
        planned
    }
}
