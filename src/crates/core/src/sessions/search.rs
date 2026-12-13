//! Case-folded session search with a zero-allocation ASCII fast path.
use crate::{AgentHudCore, LogHead};

pub(crate) struct FoldedQuery {
    raw: String,
}

impl FoldedQuery {
    pub(crate) fn new(raw: &str) -> Self {
        Self {
            raw: raw.trim().to_lowercase(),
        }
    }

    pub(crate) fn is_empty(&self) -> bool {
        self.raw.is_empty()
    }

    pub(crate) fn matches(&self, haystack: &str) -> bool {
        if self.raw.is_empty() {
            return true;
        }
        if haystack.is_ascii() {
            if !self.raw.is_ascii() {
                return false;
            }
            let needle = self.raw.as_bytes();
            return needle.len() <= haystack.len()
                && haystack
                    .as_bytes()
                    .windows(needle.len())
                    .any(|window| window.eq_ignore_ascii_case(needle));
        }
        haystack.to_lowercase().contains(&self.raw)
    }

    pub(crate) fn matches_any<'a>(
        &self,
        fields: impl IntoIterator<Item = Option<&'a str>>,
    ) -> bool {
        self.is_empty()
            || fields
                .into_iter()
                .flatten()
                .any(|field| self.matches(field))
    }
}

impl AgentHudCore {
    /// Whether a search finds the session: by its names, its folder or its
    /// model.
    pub(crate) fn session_matches(&self, search: &FoldedQuery, log: &LogHead) -> bool {
        search.matches_any([
            Some(log.id.as_str()),
            Some(log.source.as_str()),
            agent_hud_agents::by_id(&log.source).map(|agent| agent.name),
            // The client as the list names it: "Codex Desktop".
            crate::naming::clients::client_name(&log.source, log.client.as_deref()).as_deref(),
            Some(log.title.as_str()),
            Some(log.model.as_str()),
            log.cwd.as_deref(),
            self.usage_projection
                .as_ref()
                .and_then(|p| p.titles.get(&log.id))
                .map(String::as_str),
        ])
            // The model as people read it: "Opus 4.5".
            || (!log.model.is_empty()
                && search.matches(&crate::naming::model_names::consumer_name(&format!(
                    "{}-model:{}",
                    log.source, log.model
                ))))
    }
}

#[cfg(test)]
mod tests {
    use super::FoldedQuery;

    #[test]
    fn ascii_and_unicode_queries_match_case_insensitively_without_false_positives() {
        let q = FoldedQuery::new("  OpUs 4.5 ");
        assert!(!q.is_empty());
        assert!(q.matches("claude-OPUS 4.5-preview"));
        assert!(!q.matches("claude-sonnet-4.5"));

        let cjk = FoldedQuery::new("调研报告");
        assert!(cjk.matches("项目：AI 调研报告 v2"));
        assert!(!cjk.matches("项目：周报"));
        assert!(!cjk.matches("claude-opus-4.5"));

        // Multi-codepoint Unicode folding: 'İ' lowercases to 'i' + U+0307.
        let unicode = FoldedQuery::new("i\u{307}stanbul");
        assert!(unicode.matches("Welcome to İSTANBUL!"));

        // Context-sensitive Greek final sigma matches str::to_lowercase() semantics.
        let final_sigma = FoldedQuery::new("ος");
        assert!(final_sigma.matches("ΛΟΓΟΣ"));
        assert!(!FoldedQuery::new("οσ").matches("ΛΟΓΟΣ"));

        let ascii_in_cjk = FoldedQuery::new("codex");
        assert!(ascii_in_cjk.matches("会话 · CoDeX Desktop · 终端"));
        assert!(FoldedQuery::new("").matches_any([None, Some("anything")]));
    }
}
