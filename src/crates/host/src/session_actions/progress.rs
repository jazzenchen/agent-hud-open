//! An agent's card once the person confirmed it (`proposals`): it stays
//! while the agents are asked, and strikes each session through as its own
//! agent has answered.
use super::{card::goes_along, proposals::keys};
use serde_json::{json, Value};
use std::{
    collections::BTreeSet,
    sync::{Mutex, PoisonError},
};

/// How far the sessions the person confirmed are, for the card: which those
/// are (`chosen`), whether in Agent HUD alone (`hereOnly`), and which are done
/// with (`archived`). One whose agent has no way in is so at once.
pub(super) struct Progress {
    chosen: Vec<Value>,
    here_only: bool,
    archived: Mutex<BTreeSet<(String, String)>>,
}

impl Progress {
    pub fn new(chosen: &[Value], here_only: bool) -> Self {
        let here = chosen.iter().filter(|row| here_only || !goes_along(row));
        let here = here.cloned().collect::<Vec<_>>();
        Self {
            chosen: chosen.iter().map(named).collect(),
            here_only,
            archived: Mutex::new(keys(&here)),
        }
    }
    /// Whether `answers` say something new of them: others may be asked
    /// about at the same time.
    pub fn came(&self, answers: &[Value]) -> bool {
        let mut archived = self.archived.lock().unwrap_or_else(PoisonError::into_inner);
        let before = archived.len();
        archived.extend(keys(answers).intersection(&keys(&self.chosen)).cloned());
        archived.len() != before
    }
    pub fn shown(&self) -> Value {
        let archived = self.archived.lock().unwrap_or_else(PoisonError::into_inner);
        let archived = archived
            .iter()
            .map(|(source, id)| json!({"source":source,"id":id}));
        json!({"chosen":self.chosen,"hereOnly":self.here_only,"archived":archived.collect::<Vec<_>>()})
    }
}

fn named(row: &Value) -> Value {
    json!({"source":row["source"],"id":row["id"]})
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The card strikes each session through as its own agent has answered;
    /// what else is asked about at the same time is none of its business.
    #[test]
    fn the_card_shows_each_session_as_its_agent_answers() {
        let row = |source: &str, id: &str, along: &str| json!({"source":source,"id":id,"title":id,"along":along});
        let chosen = [
            row("codex", "a", "yes"),
            row("claude", "b", "whenRunning"),
            row("cursor", "c", "no"),
        ];
        let progress = Progress::new(&chosen, false);
        let archived = || {
            let shown = progress.shown();
            let rows = shown["archived"].as_array().unwrap().iter();
            rows.map(|one| one["id"].as_str().unwrap().to_owned())
                .collect::<Vec<_>>()
        };
        assert_eq!(progress.shown()["chosen"].as_array().unwrap().len(), 3);
        assert_eq!(archived(), ["c"], "its agent is not asked");
        assert!(!progress.came(&[row("codex", "another", "yes")]));
        assert!(progress.came(&[row("codex", "a", "yes")]));
        assert_eq!(archived(), ["a", "c"]);
        assert!(progress.came(&[row("claude", "b", "yes")]));
        assert!(!progress.came(&[row("claude", "b", "yes")]), "once");
        assert_eq!(archived(), ["b", "a", "c"]);
        let alone = Progress::new(&chosen, true).shown();
        assert_eq!(alone["archived"].as_array().unwrap().len(), 3);
        assert_eq!(alone["hereOnly"], true);
    }
}
