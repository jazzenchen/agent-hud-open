//! The switches the person turned on for an agent's ways (agents `brand`),
//! the routes the rules name that follow from them, and the paths the
//! person wrote for a client. Each is saved through its own action alone,
//! which the host calls only for its Settings window: `set_setting` refuses
//! their keys, and so do the agents' tools and imported preferences.
use super::*;
use agent_hud_agents::access::{route, Why};

/// The setting that holds the program paths the person wrote.
pub const PROGRAM_PATHS: &str = "programPaths";
pub const APPLICATION_PATHS: &str = "applicationPaths";

/// The quota choices in `settings` as saved, with a way an earlier build
/// saved turned into the engine it reads for (agents `account::ways::migrate`).
pub(crate) fn engine_settings(settings: &mut Value) {
    let sources = agent_hud_agents::account::ways::SETTING;
    let ways =
        agent_hud_agents::account::ways::migrate(&settings[sources], agent_hud_agents::ACCOUNTS);
    settings[sources] = ways;
}

impl crate::AgentHudCore {
    /// The routes on, by the saved switches (agents `access::route`).
    pub fn agent_routes(&self) -> Vec<&'static route::Route> {
        route::on_with(&self.settings[agent_hud_agents::brand::SWITCHES])
    }

    /// The switches the person turned on (agents `brand::SWITCHES`): an
    /// object from a switch's id to `true`.
    pub fn agent_switches(&self) -> &Value {
        &self.settings[agent_hud_agents::brand::SWITCHES]
    }

    /// The engines the person chose alone for brands (agents
    /// `brand::ENGINES`): an object from a brand's id to "desktop", "ide"
    /// or "cli".
    pub fn agent_engines(&self) -> &Value {
        &self.settings[agent_hud_agents::brand::ENGINES]
    }

    /// Saves the engine the person chose for `brand`: "smart" (its own
    /// order) or one kind of engine alone. Like a switch, it is saved
    /// through this alone, which the host calls only for its Settings
    /// window, and used as given.
    pub fn set_agent_engine(&mut self, brand: &str, choice: &str) -> Result<(), String> {
        use agent_hud_agents::brand::{self, Choice};
        let Some(of) = brand::by_id(brand) else {
            return Err("No such agent".into());
        };
        let choice = Choice::from_id(choice).ok_or("No such choice of engine")?;
        if choice
            .kind()
            .is_some_and(|kind| of.engine_of(kind).is_none())
        {
            return Err("This agent has no such engine".into());
        }
        self.reload_preferences()?;
        let key = brand::ENGINES;
        let mut next = match &self.settings[key] {
            Value::Object(saved) => saved.clone(),
            _ => serde_json::Map::new(),
        };
        // Only brands there are, each with a choice there is.
        next.retain(|id, value| {
            brand::by_id(id).is_some() && value.as_str().and_then(Choice::from_id).is_some()
        });
        match choice {
            Choice::Smart => next.remove(brand),
            one => next.insert(brand.to_owned(), json!(one.id())),
        };
        let previous = std::mem::replace(&mut self.settings[key], Value::Object(next));
        if let Err(error) = self.save() {
            self.settings[key] = previous;
            return Err(error);
        }
        Ok(())
    }

    /// The earlier switch for messages between agents, as it stood
    /// (agents `brand::agents::EARLIER`).
    pub fn agents_earlier(&self) -> &Value {
        &self.settings[agent_hud_agents::brand::agents::EARLIER]
    }

    /// Whether sessions Agent HUD starts ask before they act, as saved
    /// (agents `brand::STARTS_ASK`); on where nothing is saved.
    pub fn starts_ask(&self) -> &Value {
        &self.settings[agent_hud_agents::brand::STARTS_ASK]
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
    use agent_hud_agents::kimi::kap::KAP;

    const SERVICE: &str = "antigravity.languageServer";

    fn core(home: &std::path::Path) -> AgentHudCore {
        AgentHudCore::new(vec![], home.to_owned())
    }

    /// Antigravity's command line and Kimi Code's KAP server are on from
    /// the start; the language server only once its switch is turned on,
    /// and that is kept.
    #[test]
    fn antigravitys_language_server_follows_its_one_switch() {
        let home = tempfile::tempdir().unwrap();
        let mut open = core(home.path());
        assert_eq!(open.agent_routes(), [&AGY, &KAP]);
        open.set_agent_switch(SERVICE, true).unwrap();
        assert_eq!(open.agent_routes(), [&AGY, &LANGUAGE_SERVER, &KAP]);
        let mut reopened = core(home.path());
        assert_eq!(reopened.agent_routes(), [&AGY, &LANGUAGE_SERVER, &KAP]);
        reopened.set_agent_switch(SERVICE, false).unwrap();
        assert_eq!(core(home.path()).agent_routes(), [&AGY, &KAP]);
        assert!(reopened
            .set_agent_switch("antigravity.nothing", true)
            .is_err());
    }

    /// Whoever had the language server's route on in an earlier build keeps
    /// it on, and can turn it off.
    #[test]
    fn an_earlier_choice_of_the_language_server_turns_its_switch_on() {
        let home = tempfile::tempdir().unwrap();
        let saved = json!({"settings": {"agentRoutes": {"antigravity":
            {"route": "languageServer", "notice": 2, "routes": {"languageServer": 2}}}}, "providers": {}});
        std::fs::write(home.path().join("settings.json"), saved.to_string()).unwrap();
        let mut open = core(home.path());
        assert_eq!(open.agent_routes(), [&AGY, &LANGUAGE_SERVER, &KAP]);
        open.set_agent_switch(SERVICE, false).unwrap();
        assert_eq!(core(home.path()).agent_routes(), [&AGY, &KAP]);
    }

    /// A choice of engine is kept, smart forgets it, and only engines a
    /// brand has are taken.
    #[test]
    fn a_choice_of_engine_is_kept_and_smart_forgets_it() {
        let home = tempfile::tempdir().unwrap();
        let mut open = core(home.path());
        assert_eq!(open.agent_engines(), &json!({}));
        open.set_agent_engine("antigravity", "desktop").unwrap();
        open.set_agent_engine("claude", "cli").unwrap();
        let reopened = core(home.path());
        assert_eq!(
            reopened.agent_engines(),
            &json!({"antigravity": "desktop", "claude": "cli"})
        );
        open.set_agent_engine("claude", "smart").unwrap();
        assert_eq!(
            core(home.path()).agent_engines(),
            &json!({"antigravity": "desktop"})
        );
        assert!(open.set_agent_engine("claude", "ide").is_err());
        assert!(open.set_agent_engine("claude", "phone").is_err());
        assert!(open.set_agent_engine("nobody", "cli").is_err());
    }

    /// No general way to write a setting turns a switch on.
    #[test]
    fn no_general_way_to_write_a_setting_turns_a_switch_on() {
        let home = tempfile::tempdir().unwrap();
        let mut open = core(home.path());
        for key in [
            "agentSwitches",
            "agentRoutes",
            "agentMessagesEarlier",
            "agentEngines",
        ] {
            let value = json!({ SERVICE: true });
            assert!(open.apply_setting(key, &value).is_err(), "{key}");
        }
        assert_eq!(open.agent_routes(), [&AGY, &KAP]);
    }
}
