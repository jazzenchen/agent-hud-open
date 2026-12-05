//! The route the person turned on for an agent (agents `access::route`), and
//! what Settings shows of it. The choice is saved through `set_agent_route`
//! alone, which the host calls only for its Settings window: `set_setting`
//! refuses its key, and so do the agents' tools and imported preferences.
use super::*;
use agent_hud_agents::access::{route, Why};

/// The setting that holds the program paths the person wrote.
pub const PROGRAM_PATHS: &str = "programPaths";
pub const APPLICATION_PATHS: &str = "applicationPaths";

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

    /// Turns one of `agent`'s routes on, at the notice the person read and
    /// agreed to (`notice`), or off, its other routes staying as they are.
    pub fn turn_agent_route(
        &mut self,
        agent: &str,
        route: &str,
        on: bool,
        notice: Option<u64>,
    ) -> Result<(), String> {
        self.reload_preferences()?;
        let next = route::turn(&self.settings[route::SETTING], agent, route, on, notice)?;
        let previous = std::mem::replace(&mut self.settings[route::SETTING], next);
        if let Err(error) = self.save() {
            self.settings[route::SETTING] = previous;
            return Err(error);
        }
        Ok(())
    }

    /// The switches the person turned on (agents `brand::SWITCHES`): an
    /// object from a switch's id to `true`.
    pub fn agent_switches(&self) -> &Value {
        &self.settings[agent_hud_agents::brand::SWITCHES]
    }

    /// The earlier switch for messages between agents, as it stood
    /// (agents `brand::agents::EARLIER`).
    pub fn agents_earlier(&self) -> &Value {
        &self.settings[agent_hud_agents::brand::agents::EARLIER]
    }

    /// Turns the switch `id` on or off, and keeps which. Like a route, it
    /// is saved through this alone, which the host calls only for its
    /// Settings window. `agents::OPEN` turned on opens the brands with no
    /// switch of their own, where the earlier switch for every agent had
    /// kept them closed.
    pub fn set_agent_switch(&mut self, id: &str, on: bool) -> Result<(), String> {
        use agent_hud_agents::brand::{self, agents};
        if id == agents::OPEN {
            if !on {
                return Err("This only opens what the earlier switch kept closed".into());
            }
            self.reload_preferences()?;
            let previous = std::mem::replace(&mut self.settings[agents::EARLIER], Value::Null);
            if let Err(error) = self.save() {
                self.settings[agents::EARLIER] = previous;
                return Err(error);
            }
            return Ok(());
        }
        if brand::switch(id).is_none() {
            return Err("No agent has such a switch".into());
        }
        self.reload_preferences()?;
        let key = brand::SWITCHES;
        let mut next = match &self.settings[key] {
            Value::Object(saved) => saved.clone(),
            _ => serde_json::Map::new(),
        };
        // Only the switches there are, each on or off.
        next.retain(|id, value| value.is_boolean() && brand::switch(id).is_some());
        next.insert(id.to_owned(), Value::Bool(on));
        let previous = std::mem::replace(&mut self.settings[key], Value::Object(next));
        if let Err(error) = self.save() {
            self.settings[key] = previous;
            return Err(error);
        }
        Ok(())
    }

    /// The program paths the person wrote (`programPaths`: client id to
    /// path), which a lookup of that client's command line takes first.
    pub fn program_paths(&self) -> &Value {
        &self.settings[PROGRAM_PATHS]
    }

    /// Saves where `client`'s command line is, as the person wrote it, or
    /// forgets it (`path` None or empty). Like a route, it is saved through
    /// here alone, which the host calls only for its Settings window: what
    /// it names is run, so `set_setting`, the agents' tools, a phone and a
    /// web page never write it. What the person wrote is saved as it is:
    /// no check of the file is made here, and none refuses it. The install
    /// record says what a check found, as a reminder.
    pub fn set_program_path(&mut self, client: &str, path: Option<&str>) -> Result<(), String> {
        if agent_hud_agents::split::commands(client).is_empty() {
            return Err("This client has no command line".into());
        }
        self.set_install_path(PROGRAM_PATHS, client, path)
    }

    /// The places the person set for clients' desktop apps and IDEs
    /// (`applicationPaths`: client id to path).
    pub fn application_paths(&self) -> &Value {
        &self.settings[APPLICATION_PATHS]
    }

    /// Saves where `client`'s desktop app or IDE is, as the person wrote
    /// it, or forgets it; saved as [`Self::set_program_path`] saves.
    pub fn set_application_path(&mut self, client: &str, path: Option<&str>) -> Result<(), String> {
        if !agent_hud_agents::split::has_application(client) {
            return Err("This client has no application".into());
        }
        self.set_install_path(APPLICATION_PATHS, client, path)
    }

    fn set_install_path(
        &mut self,
        setting: &str,
        client: &str,
        path: Option<&str>,
    ) -> Result<(), String> {
        let path = path.map(str::trim).filter(|path| !path.is_empty());
        if path.is_some_and(|path| path.contains('\0') || path.len() > 4096) {
            return Err("The path is not valid".into());
        }
        self.reload_preferences()?;
        let mut next = match &self.settings[setting] {
            Value::Object(saved) => saved.clone(),
            _ => serde_json::Map::new(),
        };
        match path {
            Some(path) => next.insert(client.to_owned(), json!(path)),
            None => next.remove(client),
        };
        let previous = std::mem::replace(&mut self.settings[setting], Value::Object(next));
        if let Err(error) = self.save() {
            self.settings[setting] = previous;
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
        let on = on.iter().filter(|route| route.agent == agent);
        let on: Vec<_> = on.map(|route| route.id).collect();
        let outdated = route::outdated(setting, agent);
        let outdated: Vec<_> = outdated.iter().map(|route| route.id).collect();
        (!choices.is_empty()).then(|| {
            json!({
                "choices": choices,
                // The first one on, and every one: several can be.
                "on": on.first(),
                "onAll": on,
                // Off since its notice changed, until the new one is agreed to.
                "outdated": outdated.first(),
                "outdatedAll": outdated,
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
                tr!("Off. To use this, turn it on under Which one to use on this page. Agent HUD tells you its risks before you turn it on.")
            }
            Why::NotOn(route) => tr!(
                "Not available through {{route}}. You can turn on another way under Which one to use on this page.",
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

    /// Antigravity's two routes can be on together, each agreed to by its
    /// own notice, and what an earlier build saved for one keeps it on.
    #[test]
    fn two_routes_are_on_together_and_an_earlier_choice_holds() {
        let home = tempfile::tempdir().unwrap();
        let earlier =
            json!({"antigravity": {"route": "languageServer", "notice": LANGUAGE_SERVER.version}});
        let saved = json!({"settings": {"agentRoutes": earlier}, "providers": {}});
        fs::write(home.path().join("settings.json"), saved.to_string()).unwrap();
        let mut open = core(home.path());
        assert_eq!(antigravity(&open), [&LANGUAGE_SERVER]);
        assert!(open
            .turn_agent_route("antigravity", "agy", true, None)
            .is_err());
        open.turn_agent_route("antigravity", "agy", true, Some(AGY.version))
            .unwrap();
        let reopened = core(home.path());
        assert_eq!(antigravity(&reopened), [&AGY, &LANGUAGE_SERVER]);
        assert_eq!(row(&reopened)["onAll"], json!(["agy", "languageServer"]));
        assert_eq!(row(&reopened)["on"], "agy");
        open.turn_agent_route("antigravity", "languageServer", false, None)
            .unwrap();
        assert_eq!(antigravity(&core(home.path())), [&AGY]);
        // No general way to write a setting turns one on, as before.
        let on = json!({"antigravity": {"routes": {"agy": AGY.version}}});
        let mut fresh = core(tempfile::tempdir().unwrap().path());
        assert!(fresh.apply_setting("agentRoutes", &on).is_err());
        assert!(antigravity(&fresh).is_empty());
    }

    /// Where a client's command line is, as the person wrote it: saved and
    /// forgotten through its own action, for a client that has a command
    /// line, and through nothing else. Whether the file is there is the
    /// install record's to say.
    #[test]
    fn a_program_path_is_saved_only_through_its_own_action() {
        let home = tempfile::tempdir().unwrap();
        let mut core = core(home.path());
        assert_eq!(core.program_paths(), &json!({}));
        let path = home.path().join("tools").join("agy");
        let path = path.to_string_lossy().into_owned();
        core.set_program_path("antigravity-cli", Some(&format!(" {path} ")))
            .unwrap();
        let saved = json!({"antigravity-cli": path});
        assert_eq!(self::core(home.path()).program_paths(), &saved);

        for client in ["claude-desktop", "no-such-client"] {
            assert!(core.set_program_path(client, Some(&path)).is_err());
        }
        // An application's place is saved the same way, for a client that
        // has an application.
        assert!(core
            .set_application_path("antigravity-cli", Some(&path))
            .is_err());
        core.set_application_path("claude-desktop", Some(&path))
            .unwrap();
        assert_eq!(core.application_paths(), &json!({"claude-desktop": path}));
        assert!(core.apply_setting("applicationPaths", &saved).is_err());
        core.set_application_path("claude-desktop", None).unwrap();
        assert_eq!(core.application_paths(), &json!({}));
        // What the person wrote is saved whatever a check would say of it.
        core.set_program_path("antigravity-cli", Some("bin/agy"))
            .unwrap();
        assert_eq!(core.program_paths(), &json!({"antigravity-cli": "bin/agy"}));
        core.set_program_path("antigravity-cli", Some(&path))
            .unwrap();
        assert!(core.apply_setting("programPaths", &saved).is_err());
        assert!(core.set_presentation("programPaths", &saved).is_err());
        let setting = json!({"key": "programPaths", "value": {"claude": path}});
        assert!(core.request("set_setting", setting).is_err());
        assert_eq!(core.program_paths(), &saved);

        core.set_program_path("claude", Some(&path)).unwrap();
        core.set_program_path("antigravity-cli", Some("")).unwrap();
        assert_eq!(core.program_paths(), &json!({"claude": path}));
        core.set_program_path("claude", None).unwrap();
        assert_eq!(self::core(home.path()).program_paths(), &json!({}));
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
