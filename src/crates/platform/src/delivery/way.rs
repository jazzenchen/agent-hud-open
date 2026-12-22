//! The way a message goes by its agent's brand (`agents::brand`).
use super::{Operation, SendRequest};
use agent_hud_agents::brand::Means;

/// The way `request` goes by its agent's brand, or why it does not go;
/// none for an agent with no brand yet.
pub(super) fn way_of(
    request: &SendRequest,
    ours: bool,
    on: &dyn Fn(&agent_hud_agents::brand::Switch) -> bool,
) -> Option<std::result::Result<Means, String>> {
    let named = request.model.is_some();
    way_for(request.provider, request.operation, named, ours, on)
}

fn way_for(
    provider: super::Provider,
    operation: Operation,
    named: bool,
    ours: bool,
    on: &dyn Fn(&agent_hud_agents::brand::Switch) -> bool,
) -> Option<std::result::Result<Means, String>> {
    use agent_hud_agents::brand::Can;
    let brand = agent_hud_agents::brand::by_id(provider.as_str())?;
    let mut what = vec![match operation {
        Operation::Steer => Can::Steer,
        Operation::Interrupt => Can::Stop,
        Operation::Start => Can::Start,
        Operation::Automatic | Operation::Enqueue => Can::TurnEnd,
    }];
    if named {
        what.push(Can::Model);
    }
    let pick = crate::brand::for_session_with(brand, &what, None, ours, on, &|_, _| true);
    Some(pick.means().ok_or_else(|| pick.told()))
}

/// Whether `operation` is offered for `provider`'s sessions on this system,
/// by its brand and the switches that are on, whichever engine has the
/// session and whether or not Agent HUD started it; none for an agent with
/// no brand yet.
pub(super) fn offered(
    clients: &super::LocalClients,
    provider: super::Provider,
    operation: Operation,
) -> Option<bool> {
    use super::{closed_entirely, Use};
    let service_on = closed_entirely(
        clients.access,
        super::Provider::Antigravity,
        Use::LocalService,
    )
    .is_none();
    let on = |switch: &agent_hud_agents::brand::Switch| {
        if switch.id == agent_hud_agents::antigravity::brand::LANGUAGE_SERVER.id {
            service_on
        } else {
            crate::brand::switched_on(switch)
        }
    };
    // Generic capabilities do not grant the controls of a live writer to
    // every external thread. ACP-only clients have no external alternative.
    let brand = agent_hud_agents::brand::by_id(provider.as_str())?;
    let own_only = brand.engines.iter().any(|e| e.ways.iter().any(|w| w.own));
    Some(way_for(provider, operation, false, own_only, &on)?.is_ok())
}
