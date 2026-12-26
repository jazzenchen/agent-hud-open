//! Windows Gemini Desktop UIA chat transaction.
//! Mirrors the macOS safety contract: no keystrokes, no clipboard writes,
//! verify target conversation and idle state before filling and submitting.
use super::uia;
use serde_json::{json, Value};
use std::sync::Mutex;
use std::thread::sleep;
use std::time::{Duration, Instant, SystemTime};
use windows::Win32::UI::Accessibility::{
    IUIAutomation, IUIAutomationElement, UIA_ButtonControlTypeId, UIA_DocumentControlTypeId,
    UIA_EditControlTypeId, UIA_HyperlinkControlTypeId, UIA_TextControlTypeId,
};

const CHANGED: &str = "Gemini chat changed. Check the window before sending.";
const BUSY: &str = "Finish the current Gemini response and clear any draft or attachment first.";
pub(super) const UNCERTAIN: &str =
    "Check Gemini before retrying. The message may already have been sent.";
const OPEN_CHAT: &str = "Open Gemini Desktop with a Chat visible.";
pub(super) static SEND: Mutex<()> = Mutex::new(());

#[derive(Default)]
pub(super) struct View {
    pub title: String,
    pub conversation_id: Option<String>,
    pub blank: bool,
    pub input: Option<IUIAutomationElement>,
    pub draft_raw: String,
    pub new_chat: Option<IUIAutomationElement>,
    pub submit: Option<IUIAutomationElement>,
    pub running: bool,
    pub approval: bool,
    pub copy_buttons: usize,
    pub sidebar_links: Vec<(String, String, IUIAutomationElement)>,
    pub user_turns: Vec<String>,
    pub reply_lines: Vec<String>,
}

impl View {
    pub(super) fn read(
        auto: &IUIAutomation,
        hwnd: windows_sys::Win32::Foundation::HWND,
    ) -> Result<Self, String> {
        let root = uia::element_from_hwnd(auto, hwnd)?;
        let walker = unsafe { auto.ControlViewWalker() }.map_err(|e| e.to_string())?;
        let mut view = Self::default();
        let mut stack = vec![root];
        let deadline = Instant::now() + Duration::from_secs(4);
        let mut in_reply = false;
        let mut saw_allow = false;
        let mut saw_cancel = false;
        let mut visited = 0usize;

        while let Some(node) = stack.pop() {
            if Instant::now() > deadline || visited > 4000 {
                break;
            }
            visited += 1;
            let ct = uia::control_type(&node);
            match ct {
                Some(c) if c == UIA_DocumentControlTypeId => {
                    if let Some(url) = uia::value(&node) {
                        if let Some(cid) = uia::parse_conversation_url(&url) {
                            view.conversation_id = Some(cid);
                            view.blank = false;
                            let doc_title = uia::name(&node);
                            view.title = doc_title
                                .strip_suffix(" - Google Gemini")
                                .unwrap_or(&doc_title)
                                .trim()
                                .to_string();
                        } else if uia::is_new_chat_url(&url) {
                            view.blank = true;
                        }
                    }
                    stack.extend(uia::children(&walker, &node).into_iter().rev());
                }
                Some(c) if c == UIA_HyperlinkControlTypeId => {
                    if let Some(url) = uia::value(&node) {
                        let label = uia::name(&node);
                        if let Some(cid) = uia::parse_conversation_url(&url) {
                            view.sidebar_links.push((cid, label, node));
                            continue;
                        }
                        if uia::is_new_chat_url(&url)
                            && (label.contains("新对话")
                                || label.eq_ignore_ascii_case("New chat")
                                || view.new_chat.is_none())
                        {
                            view.new_chat = Some(node);
                            continue;
                        }
                    }
                }
                Some(c) if c == UIA_EditControlTypeId => {
                    if let Some(val) = uia::value(&node) {
                        view.draft_raw = val;
                        view.input = Some(node);
                    }
                }
                Some(c) if c == UIA_ButtonControlTypeId => {
                    let n = uia::name(&node);
                    let id = uia::automation_id(&node);
                    if is_stop_button(&n, &id) {
                        view.running = true;
                    } else if is_send_button(&n, &id) {
                        view.submit = Some(node);
                    } else if is_copy_reply_button(&n, &id) {
                        view.copy_buttons += 1;
                        in_reply = false;
                    } else if is_allow_button(&n, &id) {
                        saw_allow = true;
                    } else if is_cancel_button(&n, &id) {
                        saw_cancel = true;
                    }
                }
                Some(c) if c == UIA_TextControlTypeId => {
                    let s = uia::name(&node);
                    let trimmed = s.trim();
                    if let Some(prompt) = trimmed
                        .strip_prefix("你说 ")
                        .or_else(|| trimmed.strip_prefix("You said "))
                    {
                        view.user_turns.push(prompt.trim().to_string());
                        view.reply_lines.clear();
                        in_reply = false;
                    } else if trimmed == "Gemini 说" || trimmed == "Gemini said" {
                        in_reply = true;
                        view.reply_lines.clear();
                    } else if in_reply && !trimmed.is_empty() {
                        view.reply_lines.push(trimmed.to_string());
                    }
                }
                _ => {
                    stack.extend(uia::children(&walker, &node).into_iter().rev());
                }
            }
        }
        view.approval = saw_allow && saw_cancel;
        Ok(view)
    }

    fn draft_empty(&self) -> bool {
        uia::is_blank_placeholder(&self.draft_raw)
    }

    fn idle(&self) -> Result<(), String> {
        if self.approval || self.running || !self.draft_empty() {
            return Err(BUSY.into());
        }
        Ok(())
    }

    fn target(&self) -> Result<Value, String> {
        let id = self.conversation_id.as_deref().ok_or(OPEN_CHAT)?;
        Ok(json!({
            "title": self.title,
            "key": id,
            "id": format!("gemini:{id}"),
        }))
    }
}

fn is_stop_button(name: &str, id: &str) -> bool {
    id == "stop_button"
        || name == "停止回答"
        || name == "停止生成"
        || name.eq_ignore_ascii_case("Stop response")
        || name.eq_ignore_ascii_case("Stop")
}

fn is_send_button(name: &str, id: &str) -> bool {
    id == "send_button"
        || name == "发送"
        || name == "提交"
        || name == "发送消息"
        || name.eq_ignore_ascii_case("Send message")
        || name.eq_ignore_ascii_case("Send")
        || name.eq_ignore_ascii_case("Submit")
}

fn is_copy_reply_button(name: &str, id: &str) -> bool {
    id == "copy-button" || name == "复制" || name.eq_ignore_ascii_case("Copy")
}

fn is_allow_button(name: &str, id: &str) -> bool {
    matches!(
        id,
        "tab_stop_Allow" | "tab_stop_允许一次" | "tab_stop_Allow once"
    ) || matches!(
        name,
        "允许" | "允许一次" | "Allow" | "Allow once" | "Allow for this chat"
    )
}

fn is_cancel_button(name: &str, id: &str) -> bool {
    id == "tab_stop_Cancel" || matches!(name, "取消" | "拒绝" | "Cancel" | "Deny")
}

pub fn gemini_chat(snapshot: &Value, params: &Value) -> Result<Value, String> {
    if !super::route::enabled(snapshot) {
        return Err("Enable Gemini Desktop window access first.".into());
    }
    transact(params, None)
}

pub fn gemini_task_origin(_hint: &str, _call: &str) -> Result<String, String> {
    let hwnd = super::main_window()?;
    let _com = uia::ComGuard::init()?;
    let auto = uia::automation()?;
    let view = View::read(&auto, hwnd)?;
    let cid = view
        .conversation_id
        .ok_or_else(|| "Cannot identify the active Gemini Desktop conversation.".to_string())?;
    Ok(format!("gemini:{cid}"))
}

pub(crate) fn open_conversation(id: &str) -> bool {
    let want = id.strip_prefix("gemini:").unwrap_or(id);
    if !agent_hud_agents::gemini::valid_id(want) {
        return false;
    }
    let Ok(hwnd) = super::main_window() else {
        return false;
    };
    let _ = super::super::apps::bring_window_forward(hwnd);
    let Ok(_com) = uia::ComGuard::init() else {
        return false;
    };
    let Ok(auto) = uia::automation() else {
        return false;
    };
    let Ok(view) = View::read(&auto, hwnd) else {
        return false;
    };
    if view.conversation_id.as_deref() == Some(want) {
        return true;
    }
    if let Some((_, _, link)) = view.sidebar_links.iter().find(|(cid, _, _)| cid == want) {
        return uia::invoke(link).is_ok();
    }
    false
}

type Accepted<'a> = &'a dyn Fn(Result<(String, String), crate::delivery::Failure>);

pub(super) fn run(id: Option<&str>, text: &str, ack: Accepted<'_>) -> Result<(), String> {
    let params = json!({
        "action": if id.is_some() { "reply" } else { "new" },
        "text": text,
    });
    transact(&params, Some((id, ack))).map(|_| ())
}

fn transact(params: &Value, remote: Option<(Option<&str>, Accepted<'_>)>) -> Result<Value, String> {
    if params["action"] == "preview" {
        let hwnd = super::main_window()?;
        let _com = uia::ComGuard::init()?;
        let auto = uia::automation()?;
        let view = View::read(&auto, hwnd)?;
        return view.target();
    }
    let _guard = SEND
        .try_lock()
        .map_err(|_| crate::delivery::undelivered::GEMINI_BUSY.to_string())?;
    let hwnd = super::main_window()?;
    if remote.is_some() {
        let _ = super::super::apps::bring_window_forward(hwnd);
        sleep(Duration::from_millis(200));
    }
    let _com = uia::ComGuard::init()?;
    let auto = uia::automation()?;
    let mut view = View::read(&auto, hwnd)?;

    let message = params["text"]
        .as_str()
        .map(str::trim)
        .filter(|s| !s.is_empty() && s.len() <= 32000 && !s.contains('\0'))
        .ok_or("Invalid message")?;

    view.idle()?;

    let new = params["action"] == "new";
    if new && !view.blank {
        let btn = view.new_chat.as_ref().ok_or(OPEN_CHAT)?;
        uia::invoke(btn)?;
        for _ in 0..20 {
            sleep(Duration::from_millis(150));
            view = View::read(&auto, hwnd)?;
            if view.blank && view.input.is_some() {
                break;
            }
        }
        view.idle()?;
    } else if let Some((Some(requested), _)) = remote {
        let want = requested.strip_prefix("gemini:").unwrap_or(requested);
        if view.conversation_id.as_deref() != Some(want) {
            let (_, _, link) = view
                .sidebar_links
                .iter()
                .find(|(cid, _, _)| cid == want)
                .ok_or_else(|| {
                    format!("Conversation {want} is not visible in Gemini Desktop sidebar.")
                })?;
            uia::invoke(link)?;
            for _ in 0..25 {
                sleep(Duration::from_millis(160));
                view = View::read(&auto, hwnd)?;
                if view.conversation_id.as_deref() == Some(want) && view.input.is_some() {
                    break;
                }
            }
            if view.conversation_id.as_deref() != Some(want) {
                return Err(CHANGED.into());
            }
            view.idle()?;
        }
    }

    let input = view.input.as_ref().ok_or(OPEN_CHAT)?;
    let before_copies = view.copy_buttons;
    uia::set_value(input, message)?;
    sleep(Duration::from_millis(250));

    let ready = View::read(&auto, hwnd)?;
    if ready.draft_raw.trim() != message {
        return Err(CHANGED.into());
    }
    let submit = ready
        .submit
        .as_ref()
        .ok_or("Check the Gemini draft. No Send button found.")?;
    uia::invoke(submit)?;

    let turn = uuid::Uuid::new_v4().to_string();
    let started_at_ms = SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as i64;
    let deadline = Instant::now() + Duration::from_secs(180);
    let mut accepted_session: Option<String> = None;

    while Instant::now() < deadline {
        sleep(Duration::from_millis(600));
        let cur = match View::read(&auto, hwnd) {
            Ok(v) => v,
            Err(_) => {
                if let Some(session_id) = accepted_session.as_deref() {
                    super::route::emit_turn_finished(session_id, &turn, None);
                }
                return Err(UNCERTAIN.into());
            }
        };
        let accepted = if new {
            cur.running || cur.conversation_id.is_some()
        } else {
            cur.running || cur.copy_buttons > before_copies || cur.draft_empty()
        };
        if accepted_session.is_none() && accepted {
            if let Some(cid) = cur.conversation_id.as_deref() {
                let session_id = format!("gemini:{cid}");
                super::route::emit_turn_started(&session_id, &turn, message, started_at_ms);
                if let Some((_, ack)) = remote {
                    ack(Ok((session_id.clone(), turn.clone())));
                }
                accepted_session = Some(session_id);
            }
        }
        if !cur.running && cur.copy_buttons > before_copies && !cur.reply_lines.is_empty() {
            let reply = cur.reply_lines.join("\n");
            let session_id = accepted_session.clone().or_else(|| {
                cur.conversation_id
                    .as_deref()
                    .map(|cid| format!("gemini:{cid}"))
            });
            if let Some(session_id) = session_id.as_deref() {
                if accepted_session.is_none() {
                    super::route::emit_turn_started(session_id, &turn, message, started_at_ms);
                }
                super::route::emit_turn_finished(session_id, &turn, Some(reply.clone()));
            }
            return Ok(json!({
                "reply": reply,
                "target": cur.target()?,
            }));
        }
    }
    if let Some(session_id) = accepted_session.as_deref() {
        super::route::emit_turn_finished(session_id, &turn, None);
    }
    Err(UNCERTAIN.into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recognizes_zh_and_en_controls() {
        assert!(is_stop_button("停止回答", ""));
        assert!(is_stop_button("Stop response", ""));
        assert!(is_send_button("发送", ""));
        assert!(is_send_button("Send message", ""));
        assert!(is_copy_reply_button("复制", ""));
        assert!(is_copy_reply_button("Copy", ""));
        assert!(is_allow_button("允许", ""));
        assert!(is_cancel_button("取消", ""));
    }
}
