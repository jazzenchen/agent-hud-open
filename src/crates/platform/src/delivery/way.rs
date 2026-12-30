//! The way a message goes by its agent's brand (`agents::brand`).
use super::{By, Operation, Provider, SendRequest};
use agent_hud_agents::brand::{Means, Pick};

/// The way `request` goes by its agent's brand, or why it does not go;
/// none for an agent with no brand yet.
pub(super) fn way_of(
    request: &SendRequest,
    ours: bool,
    by: By,
    codex_turn: Option<&str>,
    on: &dyn Fn(&agent_hud_agents::brand::Switch) -> bool,
) -> Option<std::result::Result<Means, String>> {
    let named = request.model.is_some();
    let pick = way_for(request.provider, request.operation, named, ours, on)?;
    Some(resolve(&pick, request, by, codex_turn))
}

/// A person's control follows the actual writer, even with Desktop pinned.
/// Both the HUD writer and the shared daemon check the native id again.
pub(super) fn resolve(
    pick: &Pick,
    request: &SendRequest,
    by: By,
    codex_turn: Option<&str>,
) -> std::result::Result<Means, String> {
    if request.provider == Provider::Codex
        && matches!(by, By::Here | By::Remote)
        && matches!(request.operation, Operation::Steer | Operation::Interrupt)
        && request.model.is_none()
        && !request.sets_session()
        && codex_turn.is_some_and(|id| {
            !id.trim().is_empty() && request.expected_turn_id.as_deref() == Some(id)
        })
    {
        return Ok(Means::Run);
    }
    pick.means().ok_or_else(|| pick.told())
}

fn way_for(
    provider: super::Provider,
    operation: Operation,
    named: bool,
    ours: bool,
    on: &dyn Fn(&agent_hud_agents::brand::Switch) -> bool,
) -> Option<Pick> {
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
    Some(pick)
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
    let pick = way_for(provider, operation, false, own_only, &on)?;
    Some(pick.means().is_some())
}
