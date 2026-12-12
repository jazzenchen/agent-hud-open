//! Words in Harness's own queue (Open #145): the plugin says when they wait
//! there behind a turn (`queuedAt`), and takes them out again when the app
//! leaves a withdrawal beside them, or says that a turn took them first.
use super::DeepSeekChannel;
use crate::claude_plugin::{file_age, millis, queued, write_json, PromptState, Refusal, TakenBack};
use serde_json::json;
use std::time::{Duration, SystemTime};

/// How long a withdrawal of words in Harness's own queue waits for the
/// plugin to say how it went: it looks every second while its host runs.
const WITHDRAW_WAIT: Duration = Duration::from_secs(30);

impl DeepSeekChannel {
    /// Whether the words `id` left for `session` wait in Harness's own
    /// queue, from which the plugin can still take them (channel 6 on).
    fn in_queue(&self, session: &str, id: &str) -> Result<bool, Refusal> {
        Ok(self.outcome(session, id)?.as_ref().is_some_and(queued))
    }

    /// How the words `id` left for `session` stand: taken while they wait in
    /// Harness's queue, being withdrawn once asked to.
    pub fn state(
        &self,
        session: &str,
        id: &str,
        now: SystemTime,
    ) -> Result<Option<(PromptState, Option<String>)>, Refusal> {
        if self.in_queue(session, id)? && self.prompts.cancel_path(session, id)?.exists() {
            return Ok(Some((PromptState::CancelRequested, None)));
        }
        self.prompts.state(session, id, now)
    }

    /// Asks the plugin not to submit `id`, or to take it out of Harness's
    /// queue while it waits there.
    pub fn cancel(&self, session: &str, id: &str) -> Result<PromptState, Refusal> {
        if self.in_queue(session, id)? {
            let cancel = self.prompts.cancel_path(session, id)?;
            write_json(&cancel, &json!({"cancelledAt":millis(SystemTime::now())}))?;
            return Ok(PromptState::CancelRequested);
        }
        self.prompts.cancel(session, id)
    }

    /// Takes back the words `id` left for `session`. Harness's plugin takes
    /// words without claiming them first. Words that wait in Harness's own
    /// queue are taken out of it by the plugin, which then says whether that
    /// was in time (`cancelledAt`) or a turn had taken them (`startedAt`).
    pub fn take_back(
        &self,
        session: &str,
        id: &str,
        now: SystemTime,
    ) -> Result<TakenBack, Refusal> {
        if self.in_queue(session, id)? {
            let cancel = self.prompts.cancel_path(session, id)?;
            if !cancel.exists() {
                write_json(&cancel, &json!({"cancelledAt": millis(now)}))?;
            }
            return Ok(match file_age(&cancel, now) < WITHDRAW_WAIT {
                true => TakenBack::NotYet,
                false => TakenBack::Unknown,
            });
        }
        self.prompts.take_back(session, id, false, now)
    }
}
