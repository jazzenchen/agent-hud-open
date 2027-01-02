//! Snapshot badges are positive hook evidence only. A transcript may confirm
//! an end or supply a parent/title, but never starts a badge.
use super::*;
use agent_hud_agents::claude::processes::ClaudeProcesses;

impl Evidence {
    pub(super) fn active_starts(&self) -> impl Iterator<Item = &HookEvent> {
        self.origin
            .iter()
            .filter(|e| {
                !agent_hud_agents::hooks::configuration::thread_events(&e.source).is_empty()
                    && e.data["eventName"] == "UserPromptSubmit"
                    && self.threads.get("").is_none_or(|end| {
                        end.at_ms < e.at_ms
                            || (end.data["turnId"].is_string()
                                && e.data["turnId"].is_string()
                                && end.data["turnId"] != e.data["turnId"]
                                && end.data["eventName"] != "SessionEnd")
                    })
            })
            .chain(self.threads.values().filter(|e| {
                e.data["eventName"] == "SubagentStart"
                    && self.threads.get("").is_none_or(|end| {
                        end.data["eventName"] != "SessionEnd" || end.at_ms < e.at_ms
                    })
            }))
    }
}

impl HookEvidence {
    pub(crate) fn mark_activity(
        &self,
        rows: &mut [Value],
        now: i64,
        held: HashSet<(String, String, String)>,
        processes: &ClaudeProcesses,
    ) {
        if self.sessions.is_empty() && held.is_empty() {
            return;
        }
        let index: HashMap<_, _> = rows
            .iter()
            .enumerate()
            .filter_map(|(i, r)| Some(((r["source"].as_str()?, r["id"].as_str()?), i)))
            .collect();
        let mut groups = HashMap::<usize, std::collections::BTreeMap<String, Value>>::new();
        let mut add =
            |source: &str, id: &str, child: &str, name: Option<&str>, state: &str, at: i64| {
                let Some(&owner) = index.get(&(source, id)) else {
                    return;
                };
                let child_id =
                    if source == "claude" && !child.is_empty() && !child.starts_with("agent-") {
                        format!("agent-{child}")
                    } else {
                        child.to_owned()
                    };
                let own = if child.is_empty() {
                    Some(owner)
                } else {
                    index.get(&(source, &child_id)).copied()
                };
                let mut root = owner;
                // A completed intermediate thread can still have active children.
                let mut seen = HashSet::new();
                while let Some(&parent) = rows[root]["parentId"]
                    .as_str()
                    .and_then(|p| index.get(&(source, p)))
                {
                    if !seen.insert(root) {
                        return;
                    }
                    root = parent;
                }
                let thread = if child.is_empty() { id } else { &child_id };
                if state == "running"
                    && (own.is_some_and(|i| {
                        date(&rows[i]["liveFacts"]["endedAt"]).is_some_and(|end| end >= at)
                    }) || (source == "claude" && processes.ended(id, Some(at))))
                {
                    return;
                }
                let group = groups.entry(root).or_default();
                if group.get(thread).is_some_and(|r| r["state"] == "waiting") {
                    return;
                }
                let label = own
                    .and_then(|i| rows[i]["title"].as_str())
                    .or(name)
                    .or_else(|| group.get(thread)?.get("name")?.as_str())
                    .unwrap_or(thread);
                group.insert(
                    thread.into(),
                    json!({"id":thread,"name":label,"state":state}),
                );
            };
        for (&(source, id), &i) in &index {
            let Some(ev) = self.sessions.get(source).and_then(|s| s.get(id)) else {
                continue;
            };
            for start in ev.active_starts().filter(|e| valid(e, now, ASKED)) {
                add(
                    source,
                    id,
                    start.data["agentId"].as_str().unwrap_or_default(),
                    start.data["agentType"].as_str(),
                    "running",
                    start.at_ms,
                );
            }
            if let Some(event) = &ev.observation {
                // Existing observers already arbitrate heartbeat, completion and
                // attention in the overlay. A newer log alone cannot opt in.
                if matches!(observation_state(event, now), Some("running" | "waiting"))
                    || asked(ev, now).is_some()
                {
                    if let Some(state @ ("running" | "waiting")) = rows[i]["state"].as_str() {
                        add(source, id, "", None, state, event.at_ms);
                    }
                }
            }
        }
        for (source, id, child) in held {
            add(&source, &id, &child, None, "waiting", now);
        }
        for (i, mut threads) in groups {
            let own = threads.remove(rows[i]["id"].as_str().unwrap_or_default());
            rows[i]["hookActivity"] = json!({"state":own.map(|r|r["state"].clone()),"children":threads.into_values().collect::<Vec<_>>()});
        }
    }
}
