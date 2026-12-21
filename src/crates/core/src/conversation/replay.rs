//! Decode conversation pages and live appends with the same provider rules.
use crate::{
    checkpoints::LogHead,
    conversation_collect::{timestamp, Gathered},
    conversation_feed::Fact,
};
use agent_hud_agents::transcript::{items, turns};
use serde_json::Value;
use std::path::Path;

/// What a stretch held.
pub(crate) struct Stretch {
    pub facts: Vec<Fact>,
    /// Where the line that starts its first turn begins; None where no turn
    /// starts in it.
    pub first: Option<u64>,
}

/// Gathers a stretch's facts line by line. A turn ends where the next
/// begins; the last one ends as the session's live facts say.
#[derive(Default, Clone)]
pub(super) struct Reading {
    gathered: Gathered,
    turn: Option<String>,
    first: Option<u64>,
}

impl Reading {
    pub(super) fn take(&mut self) -> Vec<Fact> {
        std::mem::take(&mut self.gathered.facts)
    }
    /// Takes in the line at `here`.
    pub(super) fn line(&mut self, source: &str, value: &Value, here: u64) {
        let at_ms = timestamp(value);
        let entries = (items::of(source).read)(value, here);
        let mut starts = false;
        if let Some(begun) = (turns::of(source).start)(value) {
            let begins = begun.whole || begun.started.is_some() || self.turn.is_none();
            if begins && begun.turn.is_some() && begun.turn != self.turn {
                if let Some(ended) = self.turn.take() {
                    self.gathered.facts.push(Fact::TurnEnded {
                        turn: ended,
                        at_ms,
                        outcome: None,
                    });
                }
                self.turn = begun.turn.clone();
                self.first.get_or_insert(here);
                starts = true;
                self.gathered.started(
                    self.turn.clone().unwrap_or_default(),
                    entries.iter().find(|entry| entry.is_prompt),
                    at_ms,
                );
            }
        }
        let turn = &self.turn;
        self.gathered
            .entries(source, &entries, turn, here, at_ms, starts);
    }

    pub(super) fn end(mut self, log: &LogHead) -> Stretch {
        let end = log
            .live
            .turns
            .back()
            .filter(|last| !last.running)
            .and_then(|last| Some((last.id.clone()?, last.outcome.clone())));
        self.finish(end.as_ref());
        Stretch {
            facts: self.gathered.facts,
            first: self.first,
        }
    }
}

impl Reading {
    pub(super) fn finish(&mut self, end: Option<&(String, Option<String>)>) {
        if let Some((turn, outcome)) = end.filter(|(id, _)| self.turn.as_ref() == Some(id)) {
            self.gathered.facts.push(Fact::TurnEnded {
                turn: turn.clone(),
                at_ms: None,
                outcome: outcome.clone(),
            });
        }
    }
    pub(super) fn read(
        &mut self,
        source: &str,
        path: &Path,
        start: Option<u64>,
        from: u64,
        to: u64,
    ) -> Result<u64, String> {
        use std::io::{BufRead, BufReader, Read};
        let begin = start.unwrap_or(from);
        let text =
            agent_hud_agents::transcript::native::open(path, begin).map_err(|e| e.to_string())?;
        let mut reader = BufReader::new(text.take(to.saturating_sub(begin)));
        let mut offset = begin;
        if start.is_none() && from > 0 {
            let mut partial = Vec::new();
            offset += reader
                .read_until(b'\n', &mut partial)
                .map_err(|e| e.to_string())? as u64;
        }

        let mut line = Vec::new();
        loop {
            line.clear();
            let read = reader
                .read_until(b'\n', &mut line)
                .map_err(|e| e.to_string())? as u64;
            if read == 0 || line.last() != Some(&b'\n') {
                break;
            }
            let here = offset;
            offset += read;
            if line.len() > crate::MAX_LINE {
                continue;
            }
            if let Ok(value) = serde_json::from_slice::<Value>(&line) {
                self.line(source, &value, here);
            }
        }
        Ok(offset)
    }
}
