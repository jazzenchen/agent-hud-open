use super::*;

#[test]
fn debugger_binding_rejects_other_renderers_and_socket_addresses() {
    let id = "A0123412341234123412341234123412";
    let page = |location: String, socket: String| {
        json!({
            "id": id,
            "type": "page",
            "url": location,
            "webSocketDebuggerUrl": socket
        })
    };
    let good = format!("ws://127.0.0.1:40000/devtools/page/{id}");
    let pages = json!([
        page(format!("file://{RENDERER}#/session/test"), good.clone()),
        page(format!("file://{RENDERER}?foreign=1"), good.clone()),
        page("https://example.com/".into(), good.clone()),
        page(
            format!("file://{RENDERER}"),
            format!("ws://127.0.0.1:40001/devtools/page/{id}")
        ),
        page(
            format!("file://{RENDERER}"),
            format!("ws://127.0.0.2:40000/devtools/page/{id}")
        ),
        page(format!("file://{RENDERER}"), format!("{good}?foreign=1"))
    ]);
    let matched = target_sockets(pages, 40000).unwrap();
    assert_eq!(matched.len(), 1);
    assert_eq!(matched[0].as_str(), good);
}

#[test]
#[ignore = "requires the signed WisCode app with its actual Usage view open on this Mac"]
fn reads_live_wiscode_usage_view() {
    let values = read_when_running(&AtomicBool::new(false)).expect("verified native quota read");
    assert!(values["observedAt"].as_str().is_some());
    let groups = values["groups"].as_array().unwrap();
    assert!(!groups.is_empty());
    assert!(groups.iter().all(|group| {
        group["windows"]
            .as_array()
            .is_some_and(|rows| !rows.is_empty())
    }));
    eprintln!(
        "Verified {} native quota groups, {} windows",
        groups.len(),
        groups
            .iter()
            .map(|group| group["windows"].as_array().unwrap().len())
            .sum::<usize>()
    );
}
