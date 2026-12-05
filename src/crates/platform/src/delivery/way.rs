//! The way a message goes by its agent's brand (`agents::brand`).
use super::{Operation, SendRequest};
use agent_hud_agents::brand::Means;

/// The way `request` goes by its agent's brand, or why it does not go;
/// none for an agent with no brand yet.
pub(super) fn way_of(
    request: &SendRequest,
    ours: bool,
    on: &dyn Fn(&agent_hud_agents::brand::Switch) -> bool,
) -> Option<std::result::Result<Means, &'static str>> {
    use agent_hud_agents::brand::Can;
    let brand = agent_hud_agents::brand::by_id(request.provider.as_str())?;
    let mut what = vec![match request.operation {
        Operation::Steer => Can::Steer,
        Operation::Interrupt => Can::Stop,
        Operation::Start => Can::Start,
        Operation::Automatic | Operation::Enqueue => Can::TurnEnd,
    }];
    if request.model.is_some() {
        what.push(Can::Model);
    }
    let pick = crate::brand::for_session_with(brand, &what, None, ours, on, &|_, _| true);
    Some(pick.means().ok_or(pick.reason.words()))
}
