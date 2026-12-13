//! A stretch of a log read again for its conversation, with the client's own
//! turn and item rules only: no usage, no live state. The conversation store
//! is given the spans it lacks this way (`conversation_catchup`), and a
//! session older than the store keeps is read this way when it is opened
//! (`older`).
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
pub(super) struct Reading<'a> {
    source: &'a str,
    gathered: Gathered,
    turn: Option<String>,
    first: Option<u64>,
}

impl<'a> Reading<'a> {
    pub(super) fn new(source: &'a str) -> Self {
        Self {
            source,
            gathered: Gathered::default(),
            turn: None,
            first: None,
        }
    }

    /// Takes in the line at `here`.
    pub(super) fn line(&mut self, value: &Value, here: u64) {
        let at_ms = timestamp(value);
        let entries = (items::of(self.source).read)(value, here);
        let mut starts = false;
        if let Some(begun) = (turns::of(self.source).start)(value) {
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
            .entries(self.source, &entries, turn, here, at_ms, starts);
    }

    pub(super) fn end(mut self, log: &LogHead) -> Stretch {
        if let (Some(open), Some(last)) = (&self.turn, log.live.turns.back()) {
            if last.id.as_deref() == Some(open) && !last.running {
                self.gathered.facts.push(Fact::TurnEnded {
                    turn: open.clone(),
                    at_ms: None,
                    outcome: last.outcome.clone(),
                });
            }
        }
        Stretch {
            facts: self.gathered.facts,
            first: self.first,
        }
    }
}

/// The facts of `path` between `start` (the line that starts the turn that
/// holds `from`, or None to begin at the first whole line after `from`) and
/// `to`.
pub(crate) fn replay(
    source: &str,
    path: &Path,
    start: Option<u64>,
    from: u64,
    to: u64,
    log: &LogHead,
) -> Result<Stretch, String> {
    use std::io::{BufRead, BufReader, Read, Seek, SeekFrom};
    let mut file = std::fs::File::open(path).map_err(|e| e.to_string())?;
    let begin = start.unwrap_or(from);
    // Offsets address a compressed log's decoded text, which has no seeking.
    let text: Box<dyn Read> = if crate::compressed::is_archive(path) {
        let mut decoded = zstd::stream::read::Decoder::new(file).map_err(|e| e.to_string())?;
        std::io::copy(&mut (&mut decoded).take(begin), &mut std::io::sink())
            .map_err(|e| e.to_string())?;
        Box::new(decoded)
    } else {
        file.seek(SeekFrom::Start(begin))
            .map_err(|e| e.to_string())?;
        Box::new(file)
    };
    let mut reader = BufReader::new(text.take(to.saturating_sub(begin)));
    let mut offset = begin;
    if start.is_none() && from > 0 {
        let mut partial = Vec::new();
        offset += reader
            .read_until(b'\n', &mut partial)
            .map_err(|e| e.to_string())? as u64;
    }
    let mut reading = Reading::new(source);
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
            reading.line(&value, here);
        }
    }
    Ok(reading.end(log))
}
