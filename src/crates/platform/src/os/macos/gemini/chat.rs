//! The same transaction guards local tests and routed sends. No keystrokes, clipboard or remote endpoint.
use super::*;
use serde_json::json;
use std::sync::Mutex;
use std::thread::sleep;

extern "C" {
    fn AXUIElementSetAttributeValue(element: CFTypeRef, name: CFStringRef, value: CFTypeRef)
        -> i32;
}

const CHANGED: &str = "Gemini chat changed. Check the window before sending.";
const BUSY: &str = "Finish the current Gemini response and clear any draft or attachment first.";
pub(super) const UNCERTAIN: &str =
    "Check Gemini before retrying. The message may already have been sent.";
const OPEN_CHAT: &str = "Open a regular Chat in Gemini Desktop (English).";
pub(super) static SEND: Mutex<()> = Mutex::new(());

pub(super) fn press(button: &CFType) -> Result<(), String> {
    let result = unsafe {
        AXUIElementPerformAction(
            button.as_CFTypeRef(),
            CFString::new("AXPress").as_concrete_TypeRef(),
        )
    };
    if result == 0 {
        Ok(())
    } else {
        Err(UNCERTAIN.into())
    }
}

#[derive(Default)]
struct View {
    title: String,
    input: Option<CFType>,
    new_chat: Option<CFType>,
    submit: Option<CFType>,
    running: bool,
    blank: bool,
    assign: Option<CFType>,
    task: bool,
    turns: i64,
    headings: Vec<String>,
    first: Option<String>,
    approval: bool,
    last: Option<String>,
    reply: Vec<String>,
    complete: bool,
}

impl View {
    fn read(window: &CFType) -> Result<Self, String> {
        // Gemini temporarily removes AXTitle while opening a conversation.
        // Wait only on the same AX window and only for a read. Never replay an action.
        let title = (0..=15)
            .find_map(|attempt| {
                if attempt > 0 {
                    sleep(Duration::from_millis(100));
                }
                text(window, "AXTitle").filter(|v| !v.trim().is_empty())
            })
            .ok_or("Gemini window title is unavailable.")?;
        let mut view = Self {
            title,
            ..Self::default()
        };
        let mut stack = vec![window.clone()];
        let deadline = Instant::now() + Duration::from_secs(4);
        while let Some(node) = stack.pop() {
            if Instant::now() > deadline {
                return Err("Gemini window timed out".into());
            }
            unsafe {
                AXUIElementSetMessagingTimeout(node.as_CFTypeRef(), 0.4);
            }
            match text(&node, "AXRole").as_deref() {
                Some(
                    "AXWindow" | "AXGroup" | "AXSplitGroup" | "AXScrollArea" | "AXTable" | "AXRow"
                    | "AXCell" | "AXList" | "AXOutline" | "AXToolbar",
                ) => {
                    stack.extend(children(&node, "AXChildren").into_iter().rev());
                }
                Some("AXSheet") => return Err(BUSY.into()),
                Some("AXTextArea") => {
                    if view.input.is_some() {
                        return Err(BUSY.into());
                    }
                    view.task |= text(&node, "AXDescription").as_deref() == Some("What’s next?");
                    view.input = Some(node);
                }
                Some("AXButton") => match text(&node, "AXIdentifier").as_deref() {
                    Some(
                        "tab_stop_Allow"
                        | "tab_stop_Cancel"
                        | "tab_stop_允许一次"
                        | "tab_stop_Allow once",
                    ) => view.approval = true,
                    Some("send_button") => view.submit = Some(node),
                    Some("stop_button") => view.running = true,
                    Some("copy-button") => view.complete = true,
                    Some("chat-input-mode-ask") => {
                        view.blank = true;
                        view.task |= !attribute(&node, "AXSelected")
                            .and_then(|v| v.downcast_into::<core_foundation::boolean::CFBoolean>())
                            .is_some_and(bool::from);
                    }
                    Some("chat-input-mode-assign") => view.assign = Some(node),
                    Some("omnichatOverviewButton") => view.task = true,
                    _ if text(&node, "AXDescription").as_deref() == Some("New chat") => {
                        view.new_chat = Some(node)
                    }
                    _ => {}
                },
                Some("AXHeading") => {
                    let heading = text(&node, "AXValue")
                        .filter(|s| !s.is_empty())
                        .or_else(|| text(&node, "AXDescription"))
                        .or_else(|| text(&node, "AXTitle"));
                    view.heading(heading);
                }
                Some("AXStaticText") if view.last.is_some() && !view.complete => {
                    if let Some(s) = text(&node, "AXValue").filter(|s| !s.trim().is_empty()) {
                        view.reply.push(s);
                    }
                }
                _ => {}
            }
        }
        Ok(view)
    }
    fn heading(&mut self, heading: Option<String>) {
        self.headings.extend(heading.iter().cloned());
        // Task summaries are also AXHeadings. Only the first heading after
        // the previous response's copy button starts another user turn.
        if self.turns > 0 && !self.complete {
            return;
        }
        self.turns += 1;
        self.last = heading;
        if self.turns == 1 {
            self.first = self.last.clone();
        }
        self.reply.clear();
        self.complete = false;
    }
    fn copies(&self, message: &str) -> usize {
        self.headings.iter().filter(|h| h.trim() == message).count()
    }
    fn draft(&self) -> Result<String, String> {
        text(
            self.input
                .as_ref()
                .ok_or("Gemini chat input is unavailable.")?,
            "AXValue",
        )
        .ok_or_else(|| "Cannot verify the Gemini draft.".into())
    }
    fn idle(&self) -> Result<(), String> {
        if self.approval || self.running || self.submit.is_some() || !self.draft()?.is_empty() {
            return Err(BUSY.into());
        }
        Ok(())
    }
    fn anchor(&self) -> Option<u64> {
        use std::hash::{DefaultHasher, Hash, Hasher};
        let mut h = DefaultHasher::new();
        (self.first.as_ref()?, self.last.as_ref()?, self.turns).hash(&mut h);
        Some(h.finish())
    }
    fn target(&self) -> Result<Value, String> {
        use std::hash::{DefaultHasher, Hash, Hasher};
        if self.blank {
            return Err(OPEN_CHAT.into());
        }
        let mut hash = DefaultHasher::new();
        (&self.title, self.last.as_ref().ok_or(OPEN_CHAT)?).hash(&mut hash);
        Ok(json!({"title":self.title,"key":hash.finish().to_string()}))
    }
}

fn matching_hint(view: &View, hint: &str) -> bool {
    view.task
        && !view.blank
        && view.running
        && !view.approval
        && (4..=96).contains(&hint.chars().count())
        && view.last.as_deref().is_some_and(|s| s.contains(hint))
}

pub fn gemini_task_origin(hint: &str, call: &str) -> Result<String, String> {
    use super::route;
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

pub fn gemini_chat(snapshot: &Value, params: &Value) -> Result<Value, String> {
    if !super::route::enabled(snapshot) {
        return Err("Enable Gemini Desktop window access first.".into());
    }
    transact(params, None, None)
}
type Accepted<'a> = &'a dyn Fn(Result<(String, String), crate::delivery::Failure>);
pub(super) fn run(
    id: Option<&str>,
    text: &str,
    binding: Option<super::route::Binding>,
    ack: Accepted<'_>,
) -> Result<(), String> {
    let params = json!({"action":if id.is_some(){"reply"}else{"new"},"text":text});
    transact(&params, Some((id, ack)), binding).map(|_| ())
}
fn transact(
    params: &Value,
    remote: Option<(Option<&str>, Accepted<'_>)>,
    binding: Option<super::route::Binding>,
) -> Result<Value, String> {
    let start_task = matches!(remote, Some((None, _)));
    let mut task = binding.is_some() || start_task;
    let until = Instant::now() + Duration::from_secs(32);
    // A reply may beat Gemini's tool result. Let the current Task finish,
    // without holding the UI lock while other tasks need to bind their calls.
    let guard = loop {
        if let Ok(guard) = SEND.try_lock() {
            if remote.is_none() {
                break guard;
            }
            let root = application()?;
            let window = attribute(&root, "AXFocusedWindow").ok_or(OPEN_CHAT)?;
            let current = View::read(&window)?;
            if !current.running && !current.approval {
                break guard;
            }
        }
        if remote.is_none() || Instant::now() >= until {
            return Err(crate::delivery::undelivered::GEMINI_BUSY.into());
        }
        sleep(Duration::from_millis(350));
    };
    let mut window_lock = Some(guard);
    let allowed = || remote.is_none_or(|(id, _)| super::route::available(id));
    if !allowed() {
        return Err(CHANGED.into());
    }
    let mut route = remote
        .map(|(id, _)| super::route::Route::prepare(id, task))
        .transpose()?;
    let app =
        application().map_err(|_| "Open Gemini Desktop and allow Accessibility for Agent HUD.")?;
    // macOS can leave AXFocusedWindow unset while the browser is frontmost.
    // Resolve the focused window only after activation. Never pick an arbitrary window.
    if remote.is_some() {
        crate::os::activate_app(agent_hud_agents::gemini::BUNDLE);
        for _ in 0..15 {
            sleep(Duration::from_millis(100));
            if attribute(&app, "AXFocusedWindow").is_some() {
                break;
            }
        }
    }
    let window = attribute(&app, "AXFocusedWindow")
        .ok_or("Gemini has no focused window. Bring Chat to the front.")?;
    let mut view = View::read(&window)?;
    // A previous response can finish before Gemini restores its composer.
    // Only wait for controls, never repeat a press or touch an existing draft.
    if remote.is_some() {
        for _ in 0..10 {
            if view.running
                || view.task
                || (view.input.is_some() && (view.blank || view.new_chat.is_some()))
            {
                break;
            }
            sleep(Duration::from_millis(150));
            view = View::read(&window)?;
        }
        if view.input.is_none() || (!view.blank && view.new_chat.is_none()) {
            return Err(
                "Gemini chat controls are not ready. Keep a regular Chat open in English.".into(),
            );
        }
    }
    if view.task && remote.is_none() {
        return Err(OPEN_CHAT.into());
    }
    if params["action"] == "preview" {
        return view.target();
    }
    let message = params["text"]
        .as_str()
        .map(str::trim)
        .filter(|s| !s.is_empty() && s.len() <= 32000 && !s.contains('\0'))
        .ok_or("Invalid message")?;
    view.idle()?;
    let new = params["action"] == "new";
    if (new || route.is_some()) && !view.blank {
        press(view.new_chat.as_ref().ok_or(OPEN_CHAT)?)?;
        for _ in 0..15 {
            sleep(Duration::from_millis(150));
            view = View::read(&window)?;
            if view.blank
                && view.draft().is_ok()
                && view.last.is_none()
                && (remote.is_some() || !view.task)
            {
                break;
            }
        }
        view.idle()?;
    }
    // A new session must use the selected composer. Never toggle an existing
    // conversation or accept a consent sheet on behalf of a remote caller.
    if start_task {
        if !new || !view.blank || view.last.is_some() {
            return Err(CHANGED.into());
        }
        if !view.task {
            let button = &view.assign;
            press(
                button
                    .as_ref()
                    .ok_or("Enable Task mode in Gemini Desktop first.")?,
            )?;
            for _ in 0..15 {
                sleep(Duration::from_millis(150));
                view = View::read(&window)?;
                if view.blank && view.task == task && view.input.is_some() {
                    break;
                }
            }
            view.idle()?;
        }
    }
    // Leave the old conversation first. A failed URL must never submit to it.
    let mut target = params["target"].clone();
    if let Some(r) = route.as_ref().filter(|_| !new) {
        if !view.blank || view.last.is_some() {
            return Err(CHANGED.into());
        }
        let count = r.open()?;
        let matches_target = |v: &View| {
            !v.blank
                && v.complete
                && (binding.is_none() || v.task)
                && !v.approval
                && binding
                    .as_ref()
                    .map_or_else(|| v.turns == count, |b| v.anchor() == Some(b.anchor))
        };
        for _ in 0..25 {
            sleep(Duration::from_millis(160));
            view = View::read(&window)?;
            if matches_target(&view)
                && view.draft().is_ok()
                && text(&window, "AXTitle").as_ref() == Some(&view.title)
            {
                break;
            }
        }
        if !matches_target(&view) {
            return Err(format!(
                "{CHANGED} Expected {count} turns, found {} (complete: {}).",
                view.turns, view.complete
            ));
        }
        view.idle()?;
        // A Task that has not used local tools can have no workspace yet.
        // The opened conversation supplies its actual mode.
        task = view.task;
        target = view.target()?;
    }
    let verify = |v: &View| -> Result<(), String> {
        if !allowed()
            || route.as_ref().is_some_and(|r| !r.check())
            || v.task != task
            || v.approval
            || binding
                .as_ref()
                .is_some_and(|b| v.anchor() != Some(b.anchor))
            || v.running
            || attribute(&app, "AXFocusedWindow").as_ref() != Some(&window)
        {
            return Err(CHANGED.into());
        }
        if new {
            if start_task {
                let selected = &v.assign;
                if !selected
                    .as_ref()
                    .and_then(|node| attribute(node, "AXSelected"))
                    .and_then(|v| v.downcast_into::<core_foundation::boolean::CFBoolean>())
                    .is_some_and(bool::from)
                {
                    return Err("Gemini Desktop did not select the requested mode.".into());
                }
            }
            if !v.blank || v.last.is_some() {
                return Err(OPEN_CHAT.into());
            }
        } else if params["action"] != "reply" || target != v.target()? {
            return Err(CHANGED.into());
        }
        Ok(())
    };
    verify(&view)?;
    let expected_turns = view.turns + 1;
    let input = view.input.as_ref().ok_or(OPEN_CHAT)?;
    fill(input, message)?;
    sleep(Duration::from_millis(250));
    let ready = View::read(&window)?;
    verify(&ready)?;
    if ready.draft()? != message {
        return Err(CHANGED.into());
    }
    press(
        ready
            .submit
            .as_ref()
            .ok_or("Check the Gemini draft. No Submit button.")?,
    )?;
    let deadline = Instant::now() + Duration::from_secs(90);
    let mut started = false;
    let mut accepted = false;
    let result = (|| -> Result<Value, String> {
        while Instant::now() < deadline {
            sleep(Duration::from_millis(600));
            let current = View::read(&window).map_err(|_| UNCERTAIN)?;
            if !allowed()
                || current.task != task
                || attribute(&app, "AXFocusedWindow").as_ref() != Some(&window)
            {
                return Err(UNCERTAIN.into());
            }
            // Task progress can add or move headings. Require a new exact
            // copy and the independent session increment checked by observe.
            let visible = if task {
                current.copies(message) == ready.copies(message) + 1
            } else {
                current.turns == expected_turns
                    && current.last.as_deref().map(str::trim) == Some(message)
            };
            if !visible {
                if started {
                    return Err(UNCERTAIN.into());
                }
                continue;
            }
            started = true;
            if let (Some(r), Some((_, ack))) = (route.as_mut(), remote) {
                if !accepted {
                    let Some(session) = r.observe(message).map_err(|_| UNCERTAIN)? else {
                        continue;
                    };
                    accepted = true;
                    ack(Ok((session, r.turn.clone())));
                    // A return is complete once Gemini accepted it. Do not hold
                    // the shared window for another model generation.
                    if binding.is_some() {
                        return Ok(json!({"accepted":true}));
                    }
                    // Let the Task call its own connector while we watch for
                    // the response. Never interact with the window again.
                    if task {
                        drop(window_lock.take());
                    }
                } else if !r.check() {
                    return Err(UNCERTAIN.into());
                }
            }
            if started && current.complete && !current.running && !current.reply.is_empty() {
                if task
                    && (current.last.as_deref().map(str::trim) != Some(message)
                        || current.turns != expected_turns)
                {
                    return Err(UNCERTAIN.into());
                }
                return Ok(json!({"reply":current.reply.join("\n"),"target":current.target()?}));
            }
        }
        Err(UNCERTAIN.into())
    })();
    if let Some(r) = route.filter(|_| accepted) {
        let answer = result
            .as_ref()
            .ok()
            .and_then(|v| v["reply"].as_str())
            .map(str::to_owned);
        r.finish(answer, binding.is_some() && result.is_ok())
            .map_err(|_| UNCERTAIN)?;
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn task_summaries_do_not_count_as_prompts() {
        let mut view = View::default();
        view.heading(Some("first".into()));
        view.heading(Some("Provided requested content".into()));
        assert_eq!(view.turns, 1);
        assert_eq!(view.last.as_deref(), Some("first"));
        view.complete = true;
        view.heading(Some("second".into()));
        assert_eq!(view.turns, 2);
        assert!(!view.complete);
        assert_eq!(view.last.as_deref(), Some("second"));
    }
    #[test]
    fn task_echo_is_distinct_from_a_quoted_ack_and_progress() {
        let mut view = View::default();
        view.headings.push("Please reply ACK-123".into());
        assert_eq!(view.copies("ACK-123"), 0);
        view.headings
            .extend(["ACK-123".into(), "Verifying ACK-123".into()]);
        assert_eq!(view.copies("ACK-123"), 1);
        assert_eq!(view.copies("ACK-456"), 0);
    }

    #[test]
    fn task_identity_needs_a_running_task_and_its_own_prompt() {
        let mut a = View {
            task: true,
            running: true,
            first: Some("A".into()),
            last: Some("code red-731".into()),
            turns: 2,
            ..Default::default()
        };
        assert!(matching_hint(&a, "red-731"));
        assert!(!matching_hint(&a, "blue-456"));
        assert!(!matching_hint(&a, ""));
        let key = a.anchor();
        a.first = Some("B".into());
        assert_ne!(a.anchor(), key);
        a.approval = true;
        assert!(!matching_hint(&a, "red-731"));
        a.approval = false;
        a.running = false;
        assert!(!matching_hint(&a, "red-731"));
    }
}

pub(super) fn fill(input: &CFType, message: &str) -> Result<(), String> {
    let result = unsafe {
        AXUIElementSetAttributeValue(
            input.as_CFTypeRef(),
            CFString::new("AXValue").as_concrete_TypeRef(),
            CFString::new(message).as_CFTypeRef(),
        )
    };
    if result != 0 {
        return Err("Cannot fill the Gemini message field".into());
    }
    Ok(())
}
