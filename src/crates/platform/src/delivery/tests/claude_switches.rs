use super::*;

/// A session whose plugin runs a model, a thinking level and the commands
/// it listed (channel version 3).
fn switching(fixture: &Fixture) {
    let channel = fixture.paths().claude_channel;
    private_dir(&channel.join("sessions")).unwrap();
    atomic_json(
        &channel.join("sessions").join(format!("{SESSION}.json")),
        &json!({"at":millis(SystemTime::now()),"channelVersion":3}),
    )
    .unwrap();
    private_dir(&channel.join("commands")).unwrap();
    atomic_json(
        &channel.join("commands").join(format!("{SESSION}.json")),
        &json!({"at":1,"commands":[
            {"name":"compact","description":"Compact","source":"builtin"},
            {"name":"model","description":"Model","source":"builtin"},
            {"name":"config","description":"Settings","source":"builtin"},
            {"name":"tidy","description":"Mine","source":"user"},
        ]}),
    )
    .unwrap();
}

fn from(by: By) -> Asked<'static> {
    Asked { by, agent: None }
}

fn left(fixture: &Fixture) -> Value {
    serde_json::from_slice(&fs::read(fixture.prompt()).unwrap()).unwrap()
}

#[test]
fn a_claude_session_takes_a_model_and_thinking_level_once_its_plugin_runs_them() {
    let fixture = Fixture::new();
    fixture.checkin();
    let service = fixture.service(Provider::Claude);
    assert_eq!(
        service.message_choices(Provider::Claude, SESSION, By::Remote),
        MessageChoices::default(),
        "an older plugin leaves them out"
    );
    let mut asked = request(Provider::Claude);
    asked.model = Some("opus".into());
    assert!(matches!(
        service.send_as(asked.clone(), from(By::Remote), SystemTime::now()),
        Err(Failure::Unsupported(_))
    ));
    assert!(!fixture.prompt().exists());

    switching(&fixture);
    assert_eq!(
        service.message_choices(Provider::Claude, SESSION, By::Remote),
        MessageChoices {
            model: true,
            reasoning_effort: true,
            permission: false,
        }
    );
    asked.reasoning_effort = Some("high".into());
    service
        .send_as(asked, from(By::Remote), SystemTime::now())
        .unwrap();
    let file = left(&fixture);
    assert_eq!(file["model"], "opus");
    assert_eq!(file["effort"], "high");
    assert!(file.get("command").is_none());
}

#[test]
fn a_claude_session_takes_no_permission_mode_with_a_message() {
    let fixture = Fixture::new();
    switching(&fixture);
    let service = fixture.service(Provider::Claude);
    let mut asked = request(Provider::Claude);
    asked.permission = Some("acceptEdits".into());
    assert!(matches!(
        service.send_as(asked, from(By::Remote), SystemTime::now()),
        Err(Failure::Unsupported(_))
    ));
}

#[test]
fn the_person_runs_a_listed_command_and_an_agent_none() {
    let fixture = Fixture::new();
    switching(&fixture);
    let service = fixture.service(Provider::Claude);
    let names = |by| {
        service
            .claude_commands(SESSION, by)
            .into_iter()
            .map(|c| (c.name, c.needs_args))
            .collect::<Vec<_>>()
    };
    assert_eq!(
        names(By::Remote),
        [
            ("compact".to_string(), false),
            ("model".to_string(), true),
            ("tidy".to_string(), false)
        ]
    );
    assert!(names(By::Agent).is_empty());

    let command = |text: &str| SendRequest {
        text: text.into(),
        ..request(Provider::Claude)
    };
    for (text, by) in [
        ("/compact", By::Agent),
        ("/config", By::Remote),
        ("/model", By::Remote),
        ("/missing", By::Remote),
    ] {
        assert!(
            service
                .send_as(command(text), from(by), SystemTime::now())
                .is_err(),
            "{text} {by:?}"
        );
        assert!(!fixture.prompt().exists(), "{text}");
    }
    service
        .send_as(
            command("/compact keep the plan"),
            from(By::Remote),
            SystemTime::now(),
        )
        .unwrap();
    let file = left(&fixture);
    assert_eq!(
        file["command"],
        json!({"name":"compact","args":"keep the plan"})
    );
    assert_eq!(file["text"], "/compact keep the plan");
}
