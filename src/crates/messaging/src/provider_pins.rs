//! The provider table (`agents::provider`) held to the clients the
//! clipboard window sends to (`user::USER_CLIENTS`).
use crate::user::USER_CLIENTS;
use agent_hud_agents::provider::{Can, ALL};

/// The window offers the providers a message reaches at a turn's end and
/// while idle, and that Agent HUD starts a session of. Kimi Code is one of
/// them and is left out by name (`delivery::Starts::Agents`): the list and
/// the abilities disagree there, and this says so rather than choose.
#[test]
fn the_clipboard_window_offers_those_that_take_words_any_time() {
    let able = ALL
        .iter()
        .filter(|provider| {
            [Can::TurnEnd, Can::Idle, Can::Start]
                .iter()
                .all(|can| provider.can(*can))
        })
        .map(|provider| provider.id)
        .collect::<Vec<_>>();
    let mut listed = USER_CLIENTS.to_vec();
    listed.push("kimi");
    let mut able_sorted = able.clone();
    able_sorted.sort_unstable();
    listed.sort_unstable();
    assert_eq!(able_sorted, listed);
}
