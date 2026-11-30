use super::*;
use crate::mausbot::fixtures::serve;

const TAG: &str = "f01234567890abcd12345678";

fn activity(title: &str, arguments: &Value, item: &str) -> Value {
    json!({
        "id":"activity-row", "at":Utc::now().timestamp_millis(), "turnId":"turn-a",
        "role":"bot", "kind":"activity",
        "tool":{"name":title,"input":arguments.to_string(),"itemId":item},
    })
}

#[test]
fn an_installed_mount_proves_its_origin_and_only_the_coordinator_can_delegate() {
    let fixture = agent_hud_platform::delivery::fixtures::StartFixture::new();
    let folder = fixture.home().join("project");
    let args = json!({"client":"codex","text":"Read only. ".repeat(900),"mausbot_request_id":"incident-1",
        "mausbot_reply":{"botId":"helper","threadId":"worker-a"}});
    let title = "hud_mausbot_mausbot_context";
    let attach_args = json!({"call_ref": TAG});
    let mut clipped = activity("hud_mausbot_start_session", &args, "dispatch-a");
    clipped["id"] = json!("dispatch-row");
    clipped["tool"]["input"] = json!("[redacted]\n[… preview shortened]");
    let bot = json!({"bot":{"id":"boss","chiefOfStaff":true,"threadId":"front","tasks":[
        {"threadId":"front","title":"Same title","cwd":fixture.home()},
        {"threadId":"origin","title":"Same title","cwd":folder}
    ]}});
    let helper = json!({"bot":{"id":"helper","threadId":"worker-front","tasks":[
        {"threadId":"worker-a","cwd":fixture.home()}
    ]}});
    let chat = json!({"kind":"session","scopes":["client"]});
    let (url, server) = serve(vec![
        ("GET /api/auth/session", 200, chat.clone()),
        (
            "GET /api/bots?messages=0",
            200,
            json!({"bots":[bot["bot"].clone()]}),
        ),
        (
            "GET /api/threads/front/messages?limit=200",
            200,
            json!({"messages":[activity("unrelated_mount", &attach_args, "x")]}),
        ),
        (
            "GET /api/threads/origin/messages?limit=200",
            200,
            json!({"messages":[activity(title, &attach_args, "tool-a")]}),
        ),
        ("GET /api/auth/session", 200, chat.clone()),
        ("GET /api/bots/boss?messages=0", 200, bot),
        (
            "GET /api/threads/origin/messages?around=activity-row&limit=1",
            200,
            json!({"messages":[activity(title, &attach_args, "tool-a")]}),
        ),
        (
            "GET /api/threads/origin/messages?limit=200",
            200,
            json!({"messages":[clipped]}),
        ),
        ("GET /api/bots/helper?messages=0", 200, helper.clone()),
        ("GET /api/auth/session", 200, chat),
        ("GET /api/bots/helper?messages=0", 200, helper),
        (
            "POST /api/bots/helper/messages",
            200,
            json!({"threadId":"worker-a","queued":true}),
        ),
    ]);
    let path = pairing_path(&fixture.root);
    let key = uuid::Uuid::new_v4();
    delivery::atomic_json(
        &path,
        &json!({"url":url,"sessionToken":"omb_sess_test","relayKey":key,"sharedTools":true}),
    )
    .unwrap();
    let mount = json!({"relayKey":key,"server":"hud-mausbot","tag":TAG});
    let mut scope = json!({"name":"mausbot_context","arguments":attach_args,"mausbot":mount});
    let claim = super::super::authenticate(&mut scope, Some(&path))
        .unwrap()
        .unwrap();
    let mut frame = json!({"name":"start_session","arguments":args,"mausbot":mount});
    frame["mausbot"]["claim"] = claim["claim"].clone();
    let mut foreign = frame.clone();
    foreign["mausbot"]["server"] = json!("other-mount");
    assert_eq!(
        super::super::authenticate(&mut foreign, Some(&path)).unwrap_err(),
        UNPAIRED
    );
    super::super::authenticate(&mut frame, Some(&path)).unwrap();
    assert_eq!(frame["caller"]["sessionId"], "boss/origin");
    assert_eq!(frame["arguments"][ROUTE]["folder"], json!(folder));
    assert_eq!(frame["arguments"][ROUTE]["reply"], "helper/worker-a");
    let reply = Reply {
        pairing: path,
        session: "helper/worker-a".into(),
        send_id: "hud-stable-reply-id".into(),
        text: "Read complete".into(),
    };
    assert_eq!(reply.deliver().0, "queued");
    let posted = server.join().unwrap().pop().unwrap();
    assert_eq!(
        posted,
        json!({"threadId":"worker-a","sendId":"hud-stable-reply-id","text":"Read complete","answer":"never"})
    );
}

#[test]
fn explicit_folders_take_priority_and_group_names_do_not_supply_a_working_directory() {
    let fixture = agent_hud_platform::delivery::fixtures::StartFixture::new();
    let cwd = fixture.home().join("project");
    let profile = json!({
        "threadId":"front", "cwd":fixture.home(),
        "tasks":[
            {"threadId":"with-cwd","cwd":cwd},
            {"threadId":"group-only","projectId":"group-a"}
        ],
        "projects":[{"id":"group-a","name":cwd}]
    });
    assert_eq!(
        automatic_folder(&profile, "front", None).unwrap(),
        Some(fixture.home())
    );
    assert_eq!(
        automatic_folder(&profile, "with-cwd", None).unwrap(),
        Some(cwd)
    );
    let explicit = json!(fixture.home());
    assert_eq!(
        automatic_folder(&profile, "with-cwd", Some(&explicit)).unwrap(),
        Some(fixture.home())
    );
    assert_eq!(
        automatic_folder(&profile, "group-only", Some(&explicit)).unwrap(),
        Some(fixture.home())
    );
    assert_eq!(
        automatic_folder(&profile, "group-only", None).unwrap(),
        None
    );
    assert_eq!(
        automatic_folder(&profile, "with-cwd", Some(&json!("IDC"))).unwrap_err(),
        "Enter an absolute path to an existing task folder"
    );
}

#[test]
fn repeated_names_and_switching_threads_never_supply_a_missing_proof() {
    const TOOL: &str = "fixture_start_session_h0123456789";
    let bot = json!({"threadId":"foreground","tasks":[{"threadId":"original","title":"Same"},{"threadId":"foreground","title":"Same"}]});
    let input = json!({"client":"deepseek","text":"Read","folder":"project"});
    let prove = |profile: &Value, title, input, messages: &mut dyn FnMut(&str) -> Result<Value>| {
        prove_from(
            threads(profile).into_iter().map(|thread| ("boss", thread)),
            title,
            input,
            messages,
        )
    };
    let proof = activity(TOOL, &input, "1");
    let elsewhere = activity(TOOL, &json!({"client":"codex"}), "2");
    let valid = prove(&bot, TOOL, &input, &mut |thread| Ok(json!({"messages":[if thread == "original" { proof.clone() } else { elsewhere.clone() }]}))).unwrap();
    assert_eq!(valid.thread, "original");
    assert!(prove(&bot, TOOL, &input, &mut |_| Ok(
        json!({"messages":[proof.clone()]})
    ))
    .is_err());
    let mut no_input = proof.clone();
    no_input["tool"].as_object_mut().unwrap().remove("input");
    assert!(prove(&bot, TOOL, &input, &mut |_| Ok(
        json!({"messages":[no_input.clone()]})
    ))
    .is_err());
    let mut finished = proof;
    finished["tool"]["ok"] = json!(true);
    assert!(prove(&bot, TOOL, &input, &mut |_| Ok(
        json!({"messages":[finished.clone()]})
    ))
    .is_err());
}

#[test]
fn a_shared_mount_finds_the_bot_and_thread_by_the_exact_call_reference() {
    let own = json!({"call_ref":TAG});
    let other = json!({"call_ref":"other"});
    let title = "hud_mausbot_mausbot_context";
    let proof = prove_from(
        [("MausBot", "thread-a".into()), ("Scout", "thread-b".into())],
        title,
        &own,
        |thread| {
            Ok(json!({"messages":[if thread == "thread-b" {
                activity(title, &own, "b")
            } else {
                activity(title, &other, "a")
            }]}))
        },
    )
    .unwrap();
    assert_eq!(proof.bot, "Scout");
    assert_eq!(proof.thread, "thread-b");
}
