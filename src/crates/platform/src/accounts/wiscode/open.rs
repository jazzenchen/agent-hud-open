//! Open one known WisCode session through the signed renderer's own preload.
use super::renderer::{
    evaluate, inventory, remaining, target_socket, target_sockets, Renderer, RENDERER,
};
use reqwest::Url;
use serde_json::{json, Value};
use std::time::{Duration, Instant};

pub(crate) fn open_exact_session(id: &str) -> bool {
    try_open(id).unwrap_or(false)
}

fn try_open(id: &str) -> Option<bool> {
    let id = id.strip_prefix("wiscode:")?;
    if id.len() != 36 || uuid::Uuid::parse_str(id).is_err() {
        return None;
    }
    let owner = Renderer::verified()?;
    let deadline = Instant::now() + Duration::from_secs(4);
    let scope = format!(
        "location.protocol==='file:'&&!location.search&&decodeURIComponent(location.pathname)==={}",
        json!(RENDERER)
    );
    let probe = format!("({scope})&&typeof globalThis.electronAPI?.openSessionWindow==='function'");
    let open = format!(
        "(async()=>{{if(!({probe}))return false;return await globalThis.electronAPI.openSessionWindow({},'codex')===true;}})()",
        json!(id)
    );
    let route = format!("/session/{id}?provider=codex");
    for &port in &owner.ports {
        let Some(before) =
            inventory(&owner.http, port, deadline).and_then(|pages| target_sockets(pages, port))
        else {
            continue;
        };
        let Some(target) = before.iter().find(|target| {
            evaluate(target, port, deadline, &probe, false) == Some(Value::Bool(true))
        }) else {
            continue;
        };
        if !owner.still_owns(port, deadline) {
            return None;
        }
        // The preload's command runs once. Even a lost acknowledgment does
        // not cause it to run again in a second renderer.
        if evaluate(target, port, deadline, &open, true) != Some(Value::Bool(true)) {
            return None;
        }
        while remaining(deadline).is_some() {
            if inventory(&owner.http, port, deadline)
                .and_then(|pages| new_session_window(&pages, &before, port, &route))
                == Some(true)
                && owner.still_owns(port, deadline)
            {
                return Some(true);
            }
            std::thread::sleep(Duration::from_millis(75));
        }
        return None;
    }
    None
}

fn new_session_window(pages: &Value, before: &[Url], port: u16, route: &str) -> Option<bool> {
    let count = pages
        .as_array()?
        .iter()
        .filter(|page| {
            let exact = page["url"]
                .as_str()
                .and_then(|url| Url::parse(url).ok())
                .is_some_and(|url| url.fragment() == Some(route));
            exact && target_socket(page, port).is_some_and(|socket| !before.contains(&socket))
        })
        .count();
    Some(count == 1)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn confirms_only_the_new_exact_session_on_the_same_signed_inventory() {
        let port = 44100;
        let id = "ce7a14b2-a419-4d75-94d1-fef6d2e9822d";
        let route = format!("/session/{id}?provider=codex");
        let page = |key: &str, address: &str, fragment: &str| {
            json!({
                "id": key,
                "type": "page",
                "url": format!("file://{RENDERER}#{fragment}"),
                "webSocketDebuggerUrl": format!("ws://{address}/devtools/page/{key}")
            })
        };
        let key = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
        let local = "127.0.0.1:44100";
        let valid = page(key, local, &route);
        let previous = target_socket(&valid, port).unwrap();
        assert_eq!(
            new_session_window(&json!([valid.clone()]), &[], port, &route),
            Some(true)
        );
        assert_eq!(
            new_session_window(&json!([valid]), &[previous], port, &route),
            Some(false)
        );
        assert_eq!(
            new_session_window(
                &json!([page(key, "127.0.0.1:44101", &route)]),
                &[],
                port,
                &route
            ),
            Some(false)
        );
        assert_eq!(
            new_session_window(
                &json!([page(key, local, "/session/other?provider=codex")]),
                &[],
                port,
                &route
            ),
            Some(false)
        );
    }
}
