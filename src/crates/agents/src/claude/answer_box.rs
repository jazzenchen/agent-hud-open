//! The next-step box the Claude desktop app draws itself under an answer. A session whose agent has
//! no wrap-up call to ask with ends its turn on a plain question; the app then writes the question
//! and its buttons after the turn, into its own record of the session and nowhere else.
use super::desktop_ask::{next_step, trimmed_str};
use super::transcript::{claude_prompt, uuid};
use crate::transcript::live::{timestamp, DesktopAsk, LiveLog};
use serde_json::Value;

/// A next-step box as the app keeps it in a session's record (`answerBox`).
#[derive(Clone, Debug, PartialEq)]
pub struct ClaudeAnswerBox {
    /// The answer it stands under: the id (`uuid`) of that line in the
    /// session's log.
    pub after: String,
    /// The box itself: `recap`, `ask` and `actions`, as a wrap-up call
    /// names them.
    pub content: Value,
}

impl ClaudeAnswerBox {
    /// The box a session's record holds under its latest answer, when it
    /// asks something: one that only recaps the turn has nothing to answer.
    pub(super) fn read(value: &Value) -> Option<Self> {
        let after = value["afterUuid"].as_str().filter(|id| uuid(id))?;
        trimmed_str(&value["ask"])?;
        Some(Self {
            after: after.to_owned(),
            content: value.clone(),
        })
    }

    /// The question it asks, the same as a wrap-up call's box. No call asks
    /// it, so the answer it stands under names it; `at` is when that answer
    /// came. None for a box the app draws no button for.
    pub fn ask(&self, at: i64) -> Option<DesktopAsk> {
        let (question, options) = next_step(&self.content)?;
        Some(DesktopAsk {
            id: format!("answer-box:{}", self.after),
            response: None,
            kind: "next_step".into(),
            question,
            recap: trimmed_str(&self.content["recap"]),
            options,
            at,
            offset: None,
        })
    }
}

impl LiveLog {
    /// Names the answer the latest turn ended with (`answer_uuid`), from a
    /// line the reducer has just taken. An answer stands as the turn's last
    /// word only until something follows it: a prompt, or the agent going on.
    pub(crate) fn name_answer(&mut self, value: &Value) {
        if self.is_subagent || value["isSidechain"] == true {
            return;
        }
        let Some(at) = timestamp(&value["timestamp"]) else {
            return;
        };
        // A line older than the latest turn changed nothing.
        if self.turns.back().is_some_and(|turn| at < turn.observed) {
            return;
        }
        let message = &value["message"];
        let assistant = message["role"].as_str().or(value["type"].as_str()) == Some("assistant")
            && message["model"] != "<synthetic>";
        if assistant {
            let ended = matches!(
                message["stop_reason"].as_str(),
                Some("end_turn" | "stop_sequence")
            );
            self.answer_uuid = ended
                .then(|| value["uuid"].as_str().map(str::to_owned))
                .flatten();
        } else if claude_prompt(value) {
            self.answer_uuid = None;
        }
    }
}
