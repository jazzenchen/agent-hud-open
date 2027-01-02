//! One selection for discovery, session controls, message options and dispatch.
//! Runtime facts constrain the brand's ways. They never supply a missing Can.
use super::{
    asked::session_agent, Access, Asked, By, LocalClients, Operation, Provider, SendRequest, Use,
};
use agent_hud_agents::brand::{
    self, Ask, Brand, Can, Choice, Means, OptionKind, Pick, Switch, Way,
};

impl Operation {
    pub(super) fn capability(self) -> Can {
        match self {
            Self::Steer => Can::Steer,
            Self::Interrupt => Can::Stop,
            Self::Start => Can::Start,
            Self::Automatic | Self::Enqueue => Can::TurnEnd,
        }
    }

    fn explicit_on(self, way: &Way) -> bool {
        match self {
            Self::Start => way.options.contains(&OptionKind::StartTurn),
            Self::Enqueue => way.options.contains(&OptionKind::Enqueue),
            _ => true,
        }
    }

    pub(super) fn controls_turn(self) -> bool {
        matches!(self, Self::Steer | Self::Interrupt)
    }
}

pub(super) fn switched_on(access: Access, switch: &Switch) -> bool {
    if switch.id == agent_hud_agents::antigravity::brand::LANGUAGE_SERVER.id {
        access
            .closed_for_all("antigravity", Use::LocalService)
            .is_none()
    } else {
        crate::brand::switched_on(switch)
    }
}

/// Per-caller policy on a way. Here::pick checks its OS, version and switch.
pub(super) fn permitted(access: Access, agent: &str, by: By, usage: Use, way: &Way) -> bool {
    let open = |what| access.closed(agent, what, by).is_none();
    open(usage)
        && (way.means != Means::Acp || open(Use::CommandLine))
        && (!matches!(way.means, Means::LanguageServer | Means::AgentHost)
            || open(Use::LocalService))
        && (by != By::Agent
            || (!way.person
                && crate::brand::agents_allowed(if way.means == Means::AgentHost {
                    agent_hud_agents::grok::build::SOURCE.reads_as
                } else {
                    agent
                })))
}

/// The actual writer is evidence of ownership only for the operation being
/// attempted. A shared Codex turn grants no access to change session settings.
pub(super) struct Route {
    pub(super) brand: &'static Brand,
    pub(super) engine: Option<&'static str>,
    pub(super) ours: bool,
    pub(super) codex_turn: Option<String>,
}

impl LocalClients {
    /// Recheck the same writer at publication and when the person's
    /// answer arrives. A hook on an unrelated client cannot answer MCP.
    pub fn can_answer_request(&self, request: &serde_json::Value, by: By) -> bool {
        let (Some(source), Some(session)) =
            (request["source"].as_str(), request["sessionId"].as_str())
        else {
            return false;
        };
        if let Some(turn) = request.get("computerUseTurnId") {
            let way = &agent_hud_agents::codex::brand::MANAGED;
            return by != By::Agent
                && source == "codex"
                && turn.as_str().is_some_and(|id| {
                    !id.is_empty() && self.codex_turn(session).as_deref() == Some(id)
                })
                && way.can(Can::Answer)
                && way.options.contains(&OptionKind::ComputerUse)
                && permitted(self.access, source, by, Use::Requests, way);
        }
        self.can_answer(source, session, by)
    }

    /// A native ticket is required in addition to this policy check.
    pub fn can_answer(&self, source: &str, session: &str, by: By) -> bool {
        let Some(brand) = brand::by_id(crate::brand::agent_of(source)) else {
            return false;
        };
        let ours = Provider::parse(brand.id).is_some_and(|p| self.to_server(p, session));
        crate::brand::for_session_with(
            brand,
            &[Can::Answer],
            brand.source_engine_id(),
            ours,
            &|switch| switched_on(self.access, switch),
            &|_, way| {
                permitted(self.access, brand.id, by, Use::Requests, way) && (!ours || way.own)
            },
        )
        .took
        .is_some()
    }

    /// Only a declared question-reply transport on the current writer can
    /// answer a delivered question. A transcript is never a native ticket.
    pub fn can_reply_in_turn(&self, provider: Provider, session: &str, turn: &str, by: By) -> bool {
        if by == By::Agent {
            return false;
        }
        let route = self.route(provider, session, true);
        route.codex_turn.as_deref() == Some(turn)
            && route
                .pick(self.access, by, Operation::Steer, false)
                .took
                .is_some_and(|(_, way)| {
                    way.can(Can::Answer)
                        && way.options.contains(&brand::OptionKind::AsyncReply)
                        && permitted(self.access, route.brand.id, by, Use::Requests, way)
                })
    }

    pub(super) fn route(&self, provider: Provider, session: &str, control: bool) -> Route {
        let mut agent = session_agent(provider, session).unwrap_or(provider.as_str());
        let mut codex_turn = None;
        let ours = match provider {
            Provider::Codex if control => {
                codex_turn = self.codex_turn(session).filter(|id| !id.trim().is_empty());
                codex_turn.is_some()
            }
            Provider::Codex => self.taken_over(provider, session),
            Provider::Claude => self.claude_sessions.owns(session),
            // Gemini code mode uses Gemini's text-only Accessibility channel.
            Provider::Antigravity if self.gemini_antigravity(session) => {
                agent = Provider::Gemini.as_str();
                false
            }
            _ => self.to_server(provider, session),
        };
        let (brand, engine) = if provider == Provider::Cursor && self.grok_build_session(session) {
            (
                &agent_hud_agents::grok::brand::BRAND,
                Some(agent_hud_agents::grok::build::CLIENT),
            )
        } else {
            let brand = brand::by_id(agent).expect("every delivery client has a brand");
            (brand, brand.source_engine_id())
        };
        Route {
            brand,
            engine,
            ours,
            codex_turn,
        }
    }

    pub(super) fn way_of(&self, request: &SendRequest, asked: Asked<'_>) -> super::Result<Means> {
        let operation = request.operation;
        let route = self.route(
            request.provider,
            &request.session_id,
            operation.controls_turn(),
        );
        route.resolve(
            self.access,
            request,
            asked.by,
            crate::brand::chosen(route.brand),
        )
    }
}

impl Route {
    pub(super) fn resolve(
        &self,
        access: Access,
        request: &SendRequest,
        by: By,
        choice: Choice,
    ) -> super::Result<Means> {
        let operation = request.operation;
        if operation.controls_turn() && (request.sets_session() || request.model.is_some()) {
            return Err(super::Failure::Unsupported(
                "Turn controls cannot change session options".into(),
            ));
        }
        if operation.controls_turn()
            && request.provider == Provider::Codex
            && (self.codex_turn.is_none() || request.expected_turn_id != self.codex_turn)
        {
            return Err(super::Failure::Rejected("staleTurn".into()));
        }
        let pick = self.pick_with(access, by, operation, request.model.is_some(), choice);
        let (_, way) = pick
            .took
            .ok_or_else(|| super::Failure::Unsupported(pick.told()))?;
        if !super::MessageChoices::for_way(way).allows(request)
            || (way.means != Means::AgentHost
                && !(request.provider == Provider::Codex && way.means == Means::Run)
                && request
                    .model
                    .as_ref()
                    .is_some_and(|m| m.parameters().is_some()))
        {
            return Err(super::Failure::Unsupported(
                "Unsupported message options".into(),
            ));
        }
        Ok(way.means)
    }

    pub(super) fn pick(&self, access: Access, by: By, op: Operation, model: bool) -> Pick {
        self.pick_with(access, by, op, model, crate::brand::chosen(self.brand))
    }

    fn pick_with(
        &self,
        access: Access,
        by: By,
        op: Operation,
        model: bool,
        choice: Choice,
    ) -> Pick {
        let what = [op.capability(), Can::Model];
        let ask = Ask {
            what: &what[..if model { 2 } else { 1 }],
            engine: self.engine,
            ours: self.ours,
        };
        // An exact Desktop turn is controlled by its writer even when Desktop
        // is pinned. Still require the writer's own declaration and switches.
        let writer = op.controls_turn() && self.codex_turn.is_some() && by != By::Agent;
        let here = crate::brand::Here {
            os: crate::brand::OS,
            record: &[],
            on: &|switch| switched_on(access, switch),
            known: &|_| true,
            chosen: &|_| if writer { Choice::Smart } else { choice },
        };
        let bound = self.ours
            && self
                .brand
                .engines
                .iter()
                .any(|e| e.ways.iter().any(|w| w.own));
        let live = |_: &_, way: &Way| {
            // No fallback from a live ACP writer into another client's store.
            (!bound || way.own)
                && op.explicit_on(way)
                && permitted(access, self.brand.id, by, Use::Messages, way)
                && (!model || access.closed(self.brand.id, Use::Models, by).is_none())
        };
        here.pick(self.brand, ask, &live)
    }
}

/// Generic operations never assume that a managed writer owns an external
/// thread. An ACP-only route describes the sessions it started.
pub(super) fn operations(clients: &LocalClients, provider: Provider) -> Vec<Operation> {
    let Some(brand) = brand::by_id(provider.as_str()) else {
        return Vec::new();
    };
    let route = Route {
        engine: brand.source_engine_id(),
        brand,
        ours: clients.to_started_alone(provider),
        codex_turn: None,
    };
    let pick = |op| {
        route
            .pick(clients.access, By::Here, op, false)
            .took
            .map(|(_, way)| way)
    };
    let Some(writer) = pick(Operation::Automatic) else {
        return Vec::new();
    };
    // Start here is the explicit send operation on an existing conversation.
    // A separate CLI for starting *new* sessions cannot supply it.
    use Operation::*;
    [Automatic, Start, Steer, Enqueue, Interrupt]
        .into_iter()
        .filter(|&op| match op {
            Automatic => true,
            Start | Enqueue => op.explicit_on(writer),
            Steer | Interrupt => pick(op).is_some(),
        })
        .collect()
}
