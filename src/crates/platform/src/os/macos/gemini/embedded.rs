//! A Gemini code-mode window is authoritative only for its visible cascade.
//! Discovery is a hint. Verify the document again at each write boundary.
use super::*;
use crate::delivery::{antigravity_cascade_id, valid_uuid, Failure};
use core_foundation::url::CFURL;
use std::{sync::Mutex, thread::sleep};
static CURRENT: Mutex<Option<(String, Instant)>> = Mutex::new(None);

fn cascade(url: &str) -> Option<&str> {
    let (path, query) = url.strip_prefix("http://127.0.0.1:")?.split_once('?')?;
    let (port, id) = path.split_once("/c/")?;
    (port.parse::<u16>().ok()? != 0
        && valid_uuid(id)
        && query.split('&').any(|v| v == "hostVariant=gemini-app"))
    .then_some(id)
}
fn document(node: &CFType) -> Option<String> {
    let url = attribute(node, "AXURL")?
        .downcast_into::<CFURL>()?
        .get_string()
        .to_string();
    cascade(&url).map(str::to_owned)
}
pub(super) fn observe(node: Option<&CFType>) {
    let found = node.and_then(document);
    if let Ok(mut current) = CURRENT.lock() {
        *current = found.map(|id| (id, Instant::now()));
    }
}
pub(crate) fn current() -> Option<String> {
    let current = CURRENT.lock().ok()?;
    let (id, time) = current.as_ref()?;
    (time.elapsed() < Duration::from_secs(15)).then(|| id.clone())
}
fn changed() -> Failure {
    Failure::Unavailable(
        "Open the requested Antigravity conversation in Gemini Desktop and clear any draft first."
            .into(),
    )
}
fn editor(id: &str, expected: &str) -> Result<(CFType, Option<CFType>), Failure> {
    let root = application().map_err(Failure::Unavailable)?;
    let window = attribute(&root, "AXFocusedWindow").ok_or_else(changed)?;
    let mut stack = vec![window];
    let mut page = None;
    let mut input = None;
    let mut button = None;
    let deadline = Instant::now() + Duration::from_secs(3);
    while let Some(node) = stack.pop() {
        if Instant::now() > deadline {
            return Err(changed());
        }
        match text(&node, "AXRole").as_deref() {
            Some("AXWebArea") => {
                if document(&node).as_deref() != Some(id) || page.replace(node.clone()).is_some() {
                    return Err(changed());
                }
            }
            Some("AXSheet" | "AXDialog") => return Err(changed()),
            Some("AXComboBox") => {
                if page.is_none()
                    || text(&node, "AXDescription").as_deref() != Some("Message input")
                    || text(&node, "AXValue").as_deref().unwrap_or_default() != expected
                    || input.replace(node).is_some()
                {
                    return Err(changed());
                }
                continue;
            }
            Some("AXButton") => {
                let label = text(&node, "AXDescription")
                    .or_else(|| text(&node, "AXTitle"))
                    .unwrap_or_default();
                if label.starts_with("Cancel")
                    || label.starts_with("Stop ")
                    || (label == "Send message" && button.replace(node).is_some())
                {
                    return Err(changed());
                }
                continue;
            }
            Some("AXStaticText" | "AXLink" | "AXImage") => continue,
            _ => {}
        }
        stack.extend(children(&node, "AXChildren"));
    }
    if document(&page.ok_or_else(changed)?).as_deref() != Some(id) {
        return Err(changed());
    }
    Ok((input.ok_or_else(changed)?, button))
}
pub(crate) fn send(session: &str, message: &str) -> Result<(), Failure> {
    let _guard = chat::SEND.try_lock().map_err(|_| changed())?;
    let id = antigravity_cascade_id(session);
    if !route::available(None) || current().as_deref() != Some(id) {
        return Err(changed());
    }
    let (input, button) = editor(id, "")?;
    if button.is_some() {
        return Err(changed());
    }
    chat::fill(&input, message).map_err(Failure::Unavailable)?;
    sleep(Duration::from_millis(250));
    let (same, button) = editor(id, message)?;
    if same != input {
        return Err(changed());
    }
    chat::press(&button.ok_or_else(changed)?).map_err(|_| Failure::AcceptanceUncertain)?;
    for _ in 0..10 {
        sleep(Duration::from_millis(100));
        if text(&input, "AXValue").as_deref() == Some("") {
            return Ok(());
        }
    }
    Err(Failure::AcceptanceUncertain)
}
#[test]
fn gemini_embedded_requires_local_code_mode_and_exact_cascade() {
    let id = "23cbe0d3-2a7d-4edb-9fdf-b4953ab8df8d";
    let good = format!("http://127.0.0.1:60390/c/{id}?hostVariant=gemini-app&useWebSocket=true");
    assert_eq!(cascade(&good), Some(id));
    for bad in [
        good.replace("gemini-app", "other"),
        good.replace(id, "bad"),
        good.replace("127.0.0.1", "example.org"),
        good.replace("/c/", "/other/"),
    ] {
        assert_eq!(cascade(&bad), None);
    }
}
