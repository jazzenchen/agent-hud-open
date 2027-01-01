//! Speak Grok's JSON-RPC extensions as an agent. Exercise both directions
//! through the same connection and wire encoding used by the packaged helper.
use super::*;
use agent_client_protocol::{v1, Client, Error, JsonRpcRequest, JsonRpcResponse};
use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Debug, Clone, Serialize, Deserialize, JsonRpcRequest)]
#[request(method = "_x.ai/interject", response = Reply)]
pub(super) struct Interject(pub Value);

#[derive(Debug, Clone, Serialize, Deserialize, JsonRpcRequest)]
#[request(method = "_x.ai/ask_user_question", response = Reply)]
struct Question(Value);

#[derive(Debug, Clone, Serialize, Deserialize, JsonRpcRequest)]
#[request(method = "_x.ai/exit_plan_mode", response = Reply)]
struct Plan(Value);

#[derive(Debug, Clone, Serialize, Deserialize, JsonRpcResponse)]
pub(super) struct Reply(pub Value);

pub(super) async fn decide(
    fake: &Fake,
    cx: &v1::ConnectionTo<Client>,
    session: &str,
    text: &str,
    prompt_id: Value,
) -> Result<(), Error> {
    fake.note(format!("promptId {prompt_id}"));
    let mut params = json!({"sessionId":session,"toolCallId":"gate"});
    let reply = if text == "question" {
        params["questions"] = json!([{"question":"Which?"}]);
        cx.send_request(Question(params)).block_task().await?
    } else {
        params["planContent"] = json!("Review changes");
        cx.send_request(Plan(params)).block_task().await?
    };
    fake.note(format!("answered {}", reply.0));
    Ok(())
}

fn grok() -> AgentCommand {
    AgentCommand {
        client: "grok-cli".into(),
        v1: true,
        ..kimi()
    }
}

#[test]
fn grok_cards_and_interjections_use_one_native_prompt() {
    for (text, expected, body, choice) in [
        (
            "question",
            Interaction::Question,
            json!([{"question":"Which?"}]),
            r#"{"outcome":"accepted","answers":{"Which?":"B"},"partial_answers":{}}"#,
        ),
        (
            "plan",
            Interaction::Plan,
            json!("Review changes"),
            r#"{"outcome":"cancelled","feedback":"Limit the scope."}"#,
        ),
    ] {
        let fake = Fake::new(Offers {
            resume: true,
            close: true,
            ..Default::default()
        });
        let held = fake.hold();
        let app = App::new(fake.connector(), LONG, Person::Chooses(choice));
        let session = app
            .order(|id| Order::Start {
                id,
                command: grok(),
                folder: std::env::temp_dir(),
                prompt: Prompt {
                    turn_id: Some("native".into()),
                    ..text.into()
                },
                options: Vec::new(),
            })
            .unwrap()
            .unwrap();
        let reply: Value = serde_json::from_str(choice).unwrap();
        until("the decision", || {
            fake.count(&format!("answered {reply}")) == 1
        });
        assert_eq!(fake.count(r#"promptId "native""#), 1);
        assert!(app
            .events()
            .iter()
            .any(|event| matches!(event, Event::Ask{question,..}
            if question.interaction == Some(expected) && question.input == body
                && question.session == session && question.call.as_deref()==Some("gate"))));
        assert!(app.events().iter().any(|event| matches!(event, Event::Running{running:true,turn_id:Some(turn),..} if turn=="native")));
        let steer = |words: &str| {
            app.order(|id| Order::Steer {
                id,
                command: grok(),
                session: session.clone(),
                text: words.into(),
            })
        };
        assert_eq!(steer("note"), Ok(None));
        assert_eq!(fake.count(&format!("interject {session} note")), 1);
        assert!(matches!(steer("too late"), Err(AcpError::Uncertain(_))));
        assert_eq!(
            fake.log()
                .iter()
                .filter(|s| s.starts_with("prompt "))
                .count(),
            1
        );
        held.send(()).unwrap();
        until("turn ends", || !app.running(&session));
        assert_eq!(
            app.events()
                .iter()
                .filter(|event| matches!(event, Event::Ended { .. }))
                .count(),
            1
        );
        app.stop().unwrap();
    }
}
