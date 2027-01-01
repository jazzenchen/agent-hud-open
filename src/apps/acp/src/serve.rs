//! The helper's side of the line protocol: orders in, events out.
use crate::{
    agents::Agents,
    events::{Asks, Events, Replies},
    link::Connector,
    wire::{Event, Order, PROTOCOL},
};
use std::{
    io::{BufRead, Write},
    time::Duration,
};

/// Says what failed on standard error, which may have gone with the app:
/// `eprintln!` would end the helper then.
pub fn log(words: &str) {
    let _ = writeln!(std::io::stderr(), "agent-hud-acp: {words}");
}

/// Follows `orders` until they say to stop or end, as when the app quits or
/// crashes; then closes the open sessions and ends the agents. Fails when
/// the app does not speak this helper's protocol. An agent that shows
/// nothing of a turn has `quiet` to turn its prompt down.
pub fn serve(
    orders: impl BufRead,
    events: impl Write + Send + 'static,
    connect: Connector,
    quiet: Duration,
) -> Result<(), String> {
    let events = Events::new(events);
    events.tell(&Event::Hello { protocol: PROTOCOL });
    let mut lines = orders.lines().map_while(Result::ok);
    let grace = match lines.next().map(|line| serde_json::from_str(&line)) {
        Some(Ok(Order::Hello { protocol, grace_ms })) if protocol == PROTOCOL => {
            Duration::from_millis(grace_ms)
        }
        _ => return Err(format!("the app's hello is not for protocol {PROTOCOL}")),
    };
    let replies = Replies::new(events.clone());
    let asks = Asks::new(events.clone());
    let agents = Agents::new(events, asks.clone(), connect, grace, quiet);
    for line in lines {
        match serde_json::from_str(&line) {
            Ok(Order::Start {
                id,
                command,
                folder,
                prompt,
                options,
            }) => {
                let reply = replies.expect(id, &command.client);
                agents.start(command, folder, prompt, options, reply);
            }
            Ok(Order::Send {
                id,
                command,
                session,
                folder,
                prompt,
                options,
            }) => {
                let reply = replies.expect(id, &crate::agents::send_key(&command, &session));
                agents.send(command, session, folder, prompt, options, reply);
            }
            Ok(Order::Steer {
                id,
                command,
                session,
                text,
            }) => {
                let reply = replies.expect(id, &command.client);
                agents.steer(command, session, text, reply);
            }
            Ok(Order::GiveUp { id }) => {
                if let Some(client) = replies.give_up(id) {
                    agents.gave_up(&client);
                }
            }
            Ok(Order::Halt {
                id,
                command,
                session,
                folder,
            }) => {
                let reply = replies.expect(id, &command.client);
                agents.halt(command, session, folder, reply);
            }
            Ok(Order::Cancel { client, session }) => agents.cancel(&client, session),
            Ok(Order::Answer { ask, option }) => asks.answer(ask, option),
            Ok(Order::Stop) => break,
            // Never the line or the parser's words for it: they can hold a
            // prompt.
            Ok(Order::Hello { .. }) | Err(_) => {
                log("skipped a line that is no order");
            }
        }
    }
    agents.stop();
    Ok(())
}
