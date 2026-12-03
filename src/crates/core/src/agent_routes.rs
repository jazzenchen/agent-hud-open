//! The route the person turned on for an agent (agents `access::route`), and
//! what Settings shows of it. The choice is saved through `set_agent_route`
//! alone, which the host calls only for its Settings window: `set_setting`
//! refuses its key, and so do the agents' tools and imported preferences.
use super::*;
use agent_hud_agents::access::{route, Why};

impl crate::AgentHudCore {
    /// The routes the saved choices turn on.
    pub fn agent_routes(&self) -> Vec<&'static route::Route> {
        route::confirmed(&self.settings[route::SETTING])
    }

    /// Puts `agent` on `route`, whose notice the person read and agreed to
    /// at version `notice`, or turns its route off without one.
    pub fn set_agent_route(
        &mut self,
        agent: &str,
        route: Option<&str>,
        notice: Option<u64>,
    ) -> Result<(), String> {
        self.reload_preferences()?;
        let next = route::choose(&self.settings[route::SETTING], agent, route, notice)?;
        let previous = std::mem::replace(&mut self.settings[route::SETTING], next);
        if let Err(error) = self.save() {
            self.settings[route::SETTING] = previous;
            return Err(error);
        }
        Ok(())
    }

    /// What Settings shows of `agent`'s routes; none where it has no choice.
    pub(crate) fn route_row(&self, agent: &str) -> Option<Value> {
        let setting = &self.settings[route::SETTING];
        let language = agent_hud_l10n::current();
        let choices = route::offered(agent)
            .map(|route| {
                json!({
                    "id": route.id,
                    "name": (route.name)(language),
                    "recommended": route.recommended,
                    "summary": (route.summary)(),
                })
            })
            .collect::<Vec<_>>();
        let on = self.agent_routes();
        let on = on.iter().find(|route| route.agent == agent);
        (!choices.is_empty()).then(|| {
            json!({
                "choices": choices,
                "on": on.map(|route| route.id),
                // Off since its notice changed, until the new one is agreed to.
                "outdated": route::outdated(setting, agent).map(|route| route.id),
            })
        })
    }

    /// Why each feature `client` could have is closed, as its switch says
    /// when it is clicked.
    pub(crate) fn closed_feature_reasons(&self, client: &str) -> Value {
        let language = agent_hud_l10n::current();
        let reason = |why: &Why| {
            match why {
            Why::Off => {
                tr!("Off. To use this, choose a route under Route on this page. Agent HUD tells you its risks before you turn it on.")
            }
            Why::NotOn(route) => tr!(
                "Not available through {{route}}. You can change the route under Route on this page.",
                route = (route.name)(language)
            ),
            Why::Rule(_) => tr!("Agent HUD has closed this for now."),
        }
        };
        self.closed_features
            .get(client)
            .into_iter()
            .flatten()
            .map(|(feature, why)| ((*feature).to_owned(), json!(reason(why))))
            .collect::<serde_json::Map<_, _>>()
            .into()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use agent_hud_agents::antigravity::routes::{AGY, LANGUAGE_SERVER};

    fn core(home: &std::path::Path) -> AgentHudCore {
        AgentHudCore::new(vec![], home.to_owned())
    }
    /// Antigravity's routes turned on, apart from Kimi Code's on by default.
    fn antigravity(core: &AgentHudCore) -> Vec<&'static route::Route> {
        let on = core.agent_routes().into_iter();
        on.filter(|route| route.agent == "antigravity").collect()
    }
    fn row(core: &AgentHudCore) -> Value {
        core.route_row("antigravity").unwrap()
    }

    #[test]
    fn every_route_is_off_until_its_notice_is_agreed_to() {
        let home = tempfile::tempdir().unwrap();
        let mut open = core(home.path());
        assert_eq!(open.settings["agentRoutes"], json!({}));
        assert!(antigravity(&open).is_empty());
        assert!(open.route_row("claude").is_none());
        let choices = row(&open)["choices"].clone();
        assert_eq!(
            (&choices[0]["id"], &choices[0]["recommended"]),
            (&json!("agy"), &json!(true))
        );
        assert_eq!(choices[1]["recommended"], false);

        for notice in [None, Some(AGY.version + 1)] {
            let agreed = open.set_agent_route("antigravity", Some("agy"), notice);
            assert!(agreed.is_err());
        }
        assert!(antigravity(&open).is_empty());
        open.set_agent_route("antigravity", Some("agy"), Some(AGY.version))
            .unwrap();
        let mut reopened = core(home.path());
        assert_eq!(antigravity(&reopened), [&AGY]);
        assert_eq!(row(&reopened)["on"], "agy");
        let server = LANGUAGE_SERVER.id;
        reopened
            .set_agent_route("antigravity", Some(server), Some(LANGUAGE_SERVER.version))
            .unwrap();
        assert_eq!(antigravity(&core(home.path())), [&LANGUAGE_SERVER]);
        reopened.set_agent_route("antigravity", None, None).unwrap();
        assert!(antigravity(&core(home.path())).is_empty());
    }

    #[test]
    fn a_choice_of_an_older_notice_is_off_and_says_so() {
        let home = tempfile::tempdir().unwrap();
        let older = json!({"antigravity": {"route": "agy", "notice": AGY.version - 1}});
        let saved = json!({"settings": {"agentRoutes": older}, "providers": {}});
        fs::write(home.path().join("settings.json"), saved.to_string()).unwrap();
        let core = core(home.path());
        assert!(antigravity(&core).is_empty());
        assert_eq!(row(&core)["on"], Value::Null);
        assert_eq!(row(&core)["outdated"], "agy");
    }

    /// Every other way to write a setting refuses the choice: a request
    /// (Settings' own and the engine's), the agents' tool
    /// (`hud_set_preference` ends in `set_presentation`), and preferences
    /// imported at the first launch.
    #[test]
    fn no_general_way_to_write_a_setting_turns_a_route_on() {
        let home = tempfile::tempdir().unwrap();
        let mut core = core(home.path());
        let on = json!({"antigravity": {"route": "agy", "notice": AGY.version}});
        let imported = core.seed_initial_preferences(&json!({"agentRoutes": on}));
        assert_eq!(imported, Ok(false));
        assert!(core.set_presentation("agentRoutes", &on).is_err());
        let values = json!({"animations": false, "agentRoutes": on});
        assert!(core.set_presentation_values(&values).is_err());
        assert!(core.apply_setting("agentRoutes", &on).is_err());
        for (method, params) in [
            ("set_setting", json!({"key": "agentRoutes", "value": on})),
            (
                "set_agent_route",
                json!({"agent": "antigravity", "route": "agy", "notice": AGY.version}),
            ),
        ] {
            assert!(core.request(method, params).is_err(), "{method}");
        }
        assert!(antigravity(&core).is_empty());
    }

    /// Kimi Code's KAP route is on with nothing saved, and turned off it
    /// stays off.
    #[test]
    fn kimis_route_is_on_until_turned_off() {
        use agent_hud_agents::kimi::kap::KAP;
        let home = tempfile::tempdir().unwrap();
        let mut open = core(home.path());
        assert_eq!(open.agent_routes(), [&KAP]);
        assert_eq!(open.route_row("kimi").unwrap()["on"], "kap");
        open.set_agent_route("kimi", None, None).unwrap();
        let reopened = core(home.path());
        assert!(reopened.agent_routes().is_empty());
        assert_eq!(reopened.route_row("kimi").unwrap()["on"], Value::Null);
        assert_eq!(reopened.route_row("kimi").unwrap()["outdated"], Value::Null);
    }
}
