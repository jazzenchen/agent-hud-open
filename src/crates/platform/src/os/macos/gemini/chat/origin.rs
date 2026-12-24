//! Bind an MCP call to the visible Task with the matching prompt.
use super::*;

pub(super) fn matching_hint(view: &View, hint: &str) -> bool {
    view.task
        && !view.blank
        && view.running
        && !view.approval
        && (4..=96).contains(&hint.chars().count())
        && view.last.as_deref().is_some_and(|s| s.contains(hint))
}

pub fn gemini_task_origin(hint: &str, call: &str) -> Result<String, String> {
    use super::super::route;
    const MISS:&str="Cannot verify the originating Gemini Task. Keep the calling Task visible and use a distinctive exact phrase from its current user message. Nothing sent.";
    if !route::available(None) || uuid::Uuid::parse_str(call).is_err() {
        return Err("Gemini window access or call identity unavailable. Nothing sent.".into());
    }
    let root = application()?;
    let deadline = Instant::now() + Duration::from_secs(5);
    let mut reason = "window busy";
    loop {
        if let Ok(_guard) = SEND.try_lock() {
            let pending = route::pending()?;
            reason = if pending.is_empty() {
                "no outstanding turn"
            } else {
                "multiple outstanding turns"
            };
            if let [id] = pending.as_slice() {
                let window = attribute(&root, "AXFocusedWindow").ok_or(MISS)?;
                let view = View::read(&window)?;
                reason = if !view.task || view.blank {
                    "Task not visible"
                } else if !view.running || view.approval {
                    "Task not running"
                } else if view.last.is_none() {
                    "prompt unavailable"
                } else if !matching_hint(&view, hint.trim()) {
                    "prompt mismatch"
                } else {
                    "session changed or unavailable"
                };
                if matching_hint(&view, hint.trim())
                    && route::available(Some(id))
                    && route::pending()? == pending
                    && attribute(&root, "AXFocusedWindow").as_ref() == Some(&window)
                {
                    return route::bind(call, id.clone(), view.anchor().ok_or(MISS)?);
                }
            }
        }
        if Instant::now() >= deadline {
            return Err(format!("{MISS} ({reason})"));
        }
        sleep(Duration::from_millis(180));
    }
}
