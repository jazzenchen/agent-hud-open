//! Agent HUD's ACP helper: drives coding agents through their own Agent
//! Client Protocol servers (`kimi acp`) for the app, which starts it, writes
//! orders to its standard input and reads events from its standard output
//! (`wire`). It ends with its input, so it never outlives the app.
//!
//! Nothing here sets a mode or approves a tool: every permission request
//! goes to the person through the app. Session updates are read only as far
//! as a turn's end; Agent HUD reads the agents' own logs for the rest.
//! Standard error says what failed, never a prompt's words.
mod about;
mod agents;
mod events;
mod link;
mod lock;
mod serve;
mod steer;
#[cfg(test)]
mod tests;
mod turns;
mod v1;
mod v2;
mod wire;

/// How long an agent that shows nothing of a turn has to turn its prompt
/// down. It does so at once; its model can take longer to say anything.
const QUIET: std::time::Duration = std::time::Duration::from_secs(5);

fn main() -> std::process::ExitCode {
    let orders = std::io::stdin().lock();
    let events = std::io::stdout();
    match serve::serve(orders, events, link::spawn_connector(), QUIET) {
        Ok(()) => std::process::ExitCode::SUCCESS,
        Err(reason) => {
            serve::log(&reason);
            std::process::ExitCode::FAILURE
        }
    }
}
