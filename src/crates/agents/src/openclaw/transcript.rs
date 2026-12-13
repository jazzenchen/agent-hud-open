//! OpenClaw JSONL session reducer.
use crate::sessions::There;
use crate::transcript::{at, n, text};
use crate::{Log, Usage};
use serde_json::Value;

/// What OpenClaw did with the session of a log whose name goes on as `rest`
/// after `<id>.jsonl`: nothing more for its own log; `.deleted.<time>` for
/// one deleted, and `.reset.<time>` for the conversation before the session
/// started over, its time with `-` for `:` (its `archiveFileOnDisk` and
/// `timestampMsToIsoFileStamp`). Any other name is a copy it keeps aside
/// (`.bak.`, a repair's, a migration's), of no session of its list.
fn there(rest: &str) -> There {
    if rest.is_empty() {
        return There::Listed;
    }
    let Some(stamp) = rest.strip_prefix(".reset.") else {
        return There::Deleted;
    };
    let at = stamp.split_once('T').and_then(|(day, time)| {
        crate::transcript::metering::date_ms(&format!("{day}T{}", time.replace('-', ":")))
    });
    There::Archived(at)
}

impl Log {
    pub fn openclaw(&mut self, v: &Value) {
        let name = self.path.file_name().unwrap_or_default();
        let name = name.to_string_lossy().into_owned();
        let (stem, rest) = name.split_once(".jsonl").unwrap_or((&name, ""));
        self.own_id(stem);
        self.set_there(there(rest));
        if let Some(agent) = self
            .path
            .parent()
            .and_then(|dir| dir.parent())
            .and_then(|dir| dir.file_name())
        {
            self.naming
                .fallback(format!("OpenClaw · {}", agent.to_string_lossy()));
        }
        if v["type"] == "session" {
            self.cwd = text(&v["cwd"]).map(str::to_owned);
            return;
        }
        if v["type"] == "model_change" {
            if let Some(model) = text(&v["modelId"]) {
                self.model = model.into();
            }
            return;
        }
        let m = &v["message"];
        if v["type"] != "message" || m["role"] != "assistant" || !m["usage"].is_object() {
            return;
        }
        if m["api"] == "openclaw-transcript"
            || text(&m["provider"]).is_some_and(|s| s.eq_ignore_ascii_case("claude-cli"))
            || (m["provider"] == "openclaw"
                && matches!(
                    text(&m["model"]),
                    Some("delivery-mirror" | "gateway-injected")
                ))
            || text(&m["idempotencyKey"]).is_some_and(|s| s.starts_with("codex-app-server:"))
        {
            return;
        }
        let Some(at) = at(&m["timestamp"]).or_else(|| at(&v["timestamp"])) else {
            return;
        };
        let u = &m["usage"];
        let model = text(&m["model"]).unwrap_or("Unknown");
        let provider = text(&m["provider"]).unwrap_or("Unknown");
        let key = text(&m["responseId"])
            .map(|id| format!("response:{provider}:{id}"))
            .or_else(|| text(&v["id"]).map(|id| format!("entry:{id}:{at}")))
            .unwrap_or_else(|| format!("{}:o{}", self.id, self.meter_line_start));
        let out = n(&u["output"]);
        let reasoning = 0;
        self.count_source(
            key,
            &format!("{model}#{provider}"),
            at,
            Usage {
                input: n(&u["input"]),
                output: out - reasoning,
                read: n(&u["cacheRead"]),
                write: n(&u["cacheWrite"]),
                reasoning,
            },
            false,
        );
    }
}
