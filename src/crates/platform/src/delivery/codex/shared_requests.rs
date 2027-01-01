//! Desktop sends server requests to clients joined to the thread. Keep
//! that subscription off both the metadata watcher and the control socket.
use super::*;
use std::thread::JoinHandle;

#[derive(Default)]
pub(super) struct Subscriptions(BTreeMap<(String, String), JoinHandle<()>>);

impl Subscriptions {
    pub(super) fn follow(&mut self, share: &Arc<Share>) {
        self.0.retain(|_, worker| !worker.is_finished());
        let Some(requests) = SHARING
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .requests
            .clone()
        else {
            return;
        };
        let turns = share
            .seen
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .turns
            .clone();
        for (thread, turn) in turns {
            if turn.is_empty() || managed::owns(&share.data, &thread, &turn) {
                continue;
            }
            self.0
                .entry((thread.clone(), turn.clone()))
                .or_insert_with(|| {
                    let share = share.clone();
                    let requests = requests.clone();
                    std::thread::spawn(move || {
                        let live = || {
                            active(&share.data).is_some_and(|s| Arc::ptr_eq(&share, &s))
                                && current(&share.data, &thread).as_deref() == Some(&turn)
                                && !managed::owns(&share.data, &thread, &turn)
                        };
                        if live() {
                            if let Ok(server) = open(&share.data, Duration::from_secs(5)) {
                                let _ = listen(server, &thread, &turn, requests, live);
                            }
                        }
                    })
                });
        }
    }
}

fn listen(
    mut server: StdioServer,
    thread: &str,
    turn: &str,
    requests: Requests,
    live: impl Fn() -> bool,
) -> Result<()> {
    // Rejoin only a loaded, running thread. No config overrides, history
    // reload, turn/start, unsubscribe or takeover. Keep early RPCs until
    // the daemon confirms this is still the observed turn.
    if !live() || !loaded_ids(&mut server)?.contains(thread) {
        return Ok(());
    }
    let status = server.request(
        "thread/read",
        json!({"threadId":thread,"includeTurns":false}),
    )?;
    if status["thread"]["status"]["type"] != "active" || !live() {
        return Ok(());
    }
    server.begin_turn();
    let joined = server.request(
        "thread/resume",
        json!({"threadId":thread,"excludeTurns":true}),
    )?;
    if joined["thread"]["id"] != thread
        || !live()
        || !matches!(latest(&mut server,thread)?, Some((id,state)) if id==turn && state=="inProgress")
    {
        return Ok(());
    }
    server.bind_turn(Some(approvals::Approvals::desktop(requests, thread, turn)))?;
    while live()
        && server
            .completion(thread, turn, Duration::from_millis(100))?
            .is_none()
    {}
    server.finish();
    Ok(())
}

#[cfg(all(test, target_os = "macos"))]
mod tests {
    use super::*;
    use std::os::unix::net::UnixListener;
    use tungstenite::Message;

    #[test]
    fn desktop_replay_can_deny_and_steer_without_waiting_for_the_tool() {
        const ID: &str = "0194ce37-d060-719a-9242-5063f9c304ab";
        let dir = tempfile::tempdir_in("/private/tmp").unwrap();
        let sockets = dir.path().join("app-server-control");
        std::fs::create_dir_all(&sockets).unwrap();
        let listener = UnixListener::bind(sockets.join("app-server-control.sock")).unwrap();
        let requests = Requests::default();
        let ui = requests.clone();
        let timeout = Duration::from_secs(5);
        let peer = std::thread::spawn(move || {
            let stream = listener.accept().unwrap().0;
            stream.set_read_timeout(Some(timeout)).unwrap();
            let mut ws = tungstenite::accept(stream).unwrap();
            let mut steered = false;
            loop {
                let req: Value =
                    serde_json::from_str(ws.read().unwrap().to_text().unwrap()).unwrap();
                let result = match req["method"].as_str() {
                    Some("initialize") => json!({}),
                    Some("initialized") => continue,
                    Some("thread/loaded/list") => json!({"data":[ID]}),
                    Some("thread/read") => json!({"thread":{"status":{"type":"active"}}}),
                    Some("thread/resume") => {
                        assert_eq!(req["params"], json!({"threadId":ID,"excludeTurns":true}));
                        let rpc = json!({"method":"mcpServer/elicitation/request","id":"rpc-id","params":{
                            "threadId":ID,"turnId":"t","serverName":"cua_repl","mode":"form",
                            "message":"Allow Computer Use to use Calculator?",
                            "requestedSchema":{"type":"object","properties":{}},
                            "_meta":{"codex_approval_kind":"mcp_tool_call","connector_id":"computer-use","tool_name":"get_app_state"}
                        }});
                        ws.send(Message::Text(rpc.to_string().into())).unwrap();
                        json!({"thread":{"id":ID}})
                    }
                    Some("thread/turns/list") => json!({"data":[{"id":"t","status":"inProgress"}]}),
                    Some("turn/steer") => {
                        assert_eq!(
                            req["params"],
                            json!({"threadId":ID,"expectedTurnId":"t","input":[{"type":"text","text":"continue without the app"}]})
                        );
                        assert!(!steered);
                        steered = true;
                        json!({"turnId":"t"})
                    }
                    None => {
                        assert!(steered);
                        assert_eq!(
                            req,
                            json!({"id":"rpc-id","result":{"action":"decline","content":null,"_meta":null}})
                        );
                        let done = json!({"method":"turn/completed","params":{"threadId":ID,"turn":{"id":"t","status":"completed"}}});
                        ws.send(Message::Text(done.to_string().into())).unwrap();
                        break;
                    }
                    m => panic!("unexpected request {m:?}"),
                };
                ws.send(Message::Text(
                    json!({"id":req["id"],"result":result}).to_string().into(),
                ))
                .unwrap();
            }
        });
        let server = open(dir.path(), timeout).unwrap();
        let until = Instant::now() + timeout;
        let subscription = std::thread::spawn(move || {
            listen(server, ID, "t", requests, || Instant::now() < until)
        });
        while ui.views(0).is_empty() && Instant::now() < until {
            std::thread::sleep(Duration::from_millis(10));
        }
        let views = ui.views(0);
        assert_eq!(views.len(), 1);
        ui.answer(
            views[0]["id"].as_str().unwrap(),
            &json!({"kind":"deny","message":"continue without the app"}),
            0,
        )
        .unwrap();
        subscription.join().unwrap().unwrap();
        peer.join().unwrap();
        assert!(ui.views(0).is_empty());
    }
}
