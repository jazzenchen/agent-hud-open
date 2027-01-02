//! What a person may choose for a new session beyond its folder and words:
//! where it runs (the command line or the desktop app, where a client has
//! both), its model and thinking level, and its permission level. Each is
//! offered only where the start route really applies it; a permission level
//! is one the client itself offers, never one that skips every request.
use super::*;
use crate::delivery::models;
use agent_hud_agents::brand::{by_id, Asks, Can, Kind, Means, OptionKind, Way};

fn start_way(provider: Provider, desktop: bool) -> Option<&'static Way> {
    by_id(provider.as_str())?.start_way(if desktop { Kind::Desktop } else { Kind::Cli })
}

impl Provider {
    /// The owner of a managed CLI start. A start through an app's queue
    /// may have a different writer once Agent HUD takes over.
    pub fn managed_cli_channel(self) -> Option<Means> {
        let way = start_way(self, false).filter(|way| way.starts_managed())?;
        Some(way.managed.unwrap_or(way).means)
    }
}

/// One permission level a client offers a new session, by the client's own
/// name for it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PermissionLevel {
    pub id: String,
    /// What the client's own picker calls it.
    pub name: String,
    /// A level that asks for nothing: listed last, never preselected, and
    /// shown with a line saying so.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub never_asks: bool,
    /// Refused until the person accepts the client's warning once
    /// (`OfferedLevel::needs_consent`).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub needs_consent: bool,
}

/// What one way of starting a client (`StartApp`) takes.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppChoices {
    pub app: StartApp,
    pub model_at_start: bool,
    pub reasoning_effort_at_start: bool,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub permissions: Vec<PermissionLevel>,
    /// The level the client itself starts a session in, one of
    /// `permissions`: preselected, and the one a start that names none gets.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub default_permission: Option<String>,
}

/// What a person may choose for one client: for each way it starts, and for
/// a message into a session it runs.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ClientChoices {
    pub client: Provider,
    /// The CLI can start a session that Agent HUD itself continues.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub managed_start: bool,
    /// The model a session gets when none is named.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub default: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub default_reasoning_effort: Option<String>,
    /// Empty where no way takes a model.
    pub models: Vec<models::Model>,
    /// A separate CLI catalog only when the two routes use different ids.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cli_models: Option<models::Models>,
    /// The ways a new session may start, the default first. Empty where the
    /// client starts none here.
    pub apps: Vec<AppChoices>,
    /// A message into a session it runs can name a model.
    pub per_message: bool,
}

impl SessionStarts {
    /// Pick the declaration for the actual launch, including desktop handoff
    /// and a headless CLI when its ACP server is unavailable.
    pub(super) fn launch_way(
        &self,
        provider: Provider,
        desktop: bool,
        by: By,
    ) -> Option<&'static Way> {
        let brand = by_id(provider.as_str())?;
        let chosen = crate::brand::chosen(brand).kind();
        let kind = match (desktop, chosen) {
            (true, _) if provider == Provider::Grok => Kind::Ide,
            (true, Some(Kind::Ide)) => Kind::Ide,
            (true, _) => Kind::Desktop,
            (false, _) => Kind::Cli,
        };
        let handoff = desktop
            && start_way(provider, false)
                .is_some_and(|w| w.options.contains(&OptionKind::DesktopHandoff));
        let launch = if handoff { Kind::Cli } else { kind };
        if chosen.is_some_and(|only| only != launch) {
            return None;
        }
        brand.engine_of(launch)?.ways(Can::Start).find(|way| {
            way.runs_on(crate::brand::OS)
                && way.switch.is_none_or(|s| way::switched_on(self.access, s))
                && way::permitted(self.access, brand.id, by, Use::Starts, way)
                && match way.means {
                    Means::Kap => self.kap_drives(provider).is_some(),
                    Means::Acp => {
                        self.kap_drives(provider).is_none() && self.starts_over_acp(provider)
                    }
                    Means::LanguageServer => desktop,
                    Means::AgentHost => desktop && grok::build::available(&self.config),
                    Means::Run if provider == Provider::Antigravity => {
                        !desktop && self.access.closed(brand.id, Use::CommandLine, by).is_none()
                    }
                    _ => true,
                }
        })
    }

    pub(super) fn with_folder(&self, provider: Provider) -> bool {
        by_id(provider.as_str()).is_some_and(|b| {
            b.engines
                .iter()
                .flat_map(|e| e.ways(Can::Start))
                .any(|way| !way.options.contains(&OptionKind::WithoutFolderOnly))
        })
    }

    pub(super) fn managed_start_available(&self, provider: Provider) -> bool {
        if provider.managed_cli_channel().is_none() {
            return false;
        }
        match provider {
            Provider::Codex => self.config.codex().is_some(),
            Provider::Claude => self.config.claude().is_some_and(|path| {
                self.managed_claude_pool(&path, None)
                    .ok()
                    .flatten()
                    .is_some()
            }),
            Provider::Grok => self.starts_over_acp(provider) && !self.default_desktop(provider),
            Provider::Antigravity => self.agy().is_ok() && self.starts_over_acp(provider),
            _ => false,
        }
    }
    /// The ways a new session of `provider` may start when the client has
    /// both here. Claude Code's background job runs either as it is (the
    /// command line) or until its first turn ends and then in the desktop
    /// app. Codex can also keep its own writer for CLI turns.
    pub fn start_apps(&self, provider: Provider) -> Vec<StartApp> {
        self.start_routes(provider).1
    }
    pub(super) fn start_routes(&self, provider: Provider) -> (StartApp, Vec<StartApp>) {
        if provider == Provider::Antigravity {
            return self.antigravity_apps();
        }
        if provider == Provider::Grok {
            use StartApp::{Cli, Desktop};
            let pinned = crate::brand::chosen(&agent_hud_agents::grok::brand::BRAND).kind();
            return match pinned {
                Some(Kind::Cli) => (Cli, vec![]),
                Some(_) => (Desktop, vec![]),
                None if !grok::build::available(&self.config) => (Cli, vec![]),
                None if self.starts_over_acp(provider) => (Cli, vec![Cli, Desktop]),
                None => (Desktop, vec![]),
            };
        }
        let both = match provider {
            Provider::Codex => {
                codex_pinned().is_none() && self.config.codex().is_some() && self.desktop(provider)
            }
            Provider::Claude => self.desktop(provider) && self.config.claude().is_some(),
            _ => false,
        };
        if both {
            return (StartApp::Cli, vec![StartApp::Cli, StartApp::Desktop]);
        }
        let desktop = match provider {
            Provider::Gemini => true,
            Provider::Claude => self.config.claude().is_none() && self.desktop(provider),
            Provider::Codex => {
                self.desktop(provider)
                    && match codex_pinned() {
                        Some(kind) => kind != agent_hud_agents::brand::Kind::Cli,
                        None => self.config.codex().is_none(),
                    }
            }
            _ => self.desktop(provider),
        };
        (
            if desktop {
                StartApp::Desktop
            } else {
                StartApp::Cli
            },
            vec![],
        )
    }
    pub(super) fn default_desktop(&self, provider: Provider) -> bool {
        self.start_routes(provider).0 == StartApp::Desktop
    }
    /// Whether a start runs in the client's desktop app: the one it names,
    /// where the client has it, else the client's usual way.
    pub(super) fn runs_in_desktop(&self, request: &StartRequest) -> Result<bool> {
        let (usual, apps) = self.start_routes(request.provider);
        match request.app {
            None => Ok(usual == StartApp::Desktop),
            Some(app) if app == usual || apps.contains(&app) => Ok(app == StartApp::Desktop),
            Some(app) => Err(Failure::Unsupported(format!(
                "A new {} session cannot start in its {} here",
                request.provider.as_str(),
                if app == StartApp::Desktop {
                    "desktop app"
                } else {
                    "command line"
                }
            ))),
        }
    }
    /// Whether a new session of `provider` started this way runs in a named
    /// model (`model_at_start`, for one way).
    pub fn model_at_start_in(&self, provider: Provider, desktop: bool) -> bool {
        self.launch_way(provider, desktop, By::Here)
            .is_some_and(|way| self.model_for(provider, desktop, way, By::Here))
    }

    pub(super) fn model_for(&self, provider: Provider, desktop: bool, way: &Way, by: By) -> bool {
        self.access
            .closed(provider.as_str(), Use::Models, by)
            .is_none()
            && way.can(Can::StartModel)
            && (provider != Provider::Codex
                || !desktop
                || codex::shared::enabled(&self.config.codex_data))
            && !(desktop && way.options.contains(&OptionKind::DesktopHandoff))
            && (provider != Provider::DeepSeek || !crate::delivery::deepseek::no_session_selector())
    }

    pub fn effort_at_start_in(&self, provider: Provider, desktop: bool) -> bool {
        self.model_at_start_in(provider, desktop)
            && self
                .launch_way(provider, desktop, By::Here)
                .is_some_and(|way| way.options.contains(&OptionKind::StartEffort))
    }

    /// The permission levels a new session of `provider` started this way
    /// may name, by the client's own names. Claude Code's `--permission-mode`
    /// holds for its background job and after the desktop app takes the
    /// session in: the app keeps the mode the session recorded (tried with
    /// Claude Code 2.1.335 and the app on 2026-12-06: a job started in
    /// `default` ran its turn in the app in `default`, one started with no
    /// mode ran there in `auto`, Claude Code's own default). Codex's
    /// `thread/start` takes an approval policy and sandbox, kept with the
    /// thread for whichever Codex runs its turns. Kimi Code's ACP
    /// server takes a mode before the first prompt, and so does `agy acp`
    /// (`default`, `accept-edits`, `plan`; it turns down any other, YOLO
    /// too). Each client's levels that ask for nothing come last, marked
    /// (Claude's auto and bypass, Codex's full access, Kimi's YOLO): the
    /// person's to choose, never preselected (owner, 2026-12-07).
    pub fn permission_levels_in(&self, provider: Provider, desktop: bool) -> Vec<PermissionLevel> {
        self.launch_way(provider, desktop, By::Here)
            .map(|w| self.permissions_for(provider, w))
            .unwrap_or_default()
    }

    pub(super) fn permissions_for(&self, provider: Provider, way: &Way) -> Vec<PermissionLevel> {
        if way.asks != Asks::Told && !way.options.contains(&OptionKind::Permission) {
            return vec![];
        }
        self.permission_levels(provider)
    }
    pub fn permission_levels(&self, provider: Provider) -> Vec<PermissionLevel> {
        let level = |id: &str, name: &str| PermissionLevel {
            id: id.into(),
            name: name.into(),
            never_asks: false,
            needs_consent: false,
        };
        let unasked = |id: &str, name: &str| PermissionLevel {
            never_asks: true,
            ..level(id, name)
        };
        match provider {
            Provider::Claude => vec![
                level("default", "Ask before edits"),
                level("acceptEdits", "Accept edits"),
                level("plan", "Plan mode"),
                unasked("auto", "Auto mode"),
                PermissionLevel {
                    needs_consent: !self.bypass_consented(),
                    ..unasked("bypassPermissions", "Bypass permissions")
                },
            ],
            Provider::Codex => vec![
                level("read-only", "Read Only"),
                level("auto", "Auto"),
                unasked("full-access", "Full Access"),
            ],
            // Kimi Code's modes over ACP; YOLO approves everything.
            Provider::Kimi if self.kap_drives(provider).is_none() && provider.over_acp() => vec![
                level("default", "Default"),
                level("plan", "Plan"),
                level("auto", "Auto"),
                unasked("yolo", "YOLO"),
            ],
            Provider::Grok if self.starts_over_acp(provider) => {
                vec![level("default", "Default"), level("plan", "Plan")]
            }
            Provider::Antigravity if self.starts_over_acp(Provider::Antigravity) => {
                vec![
                    level("default", "Default"),
                    level("accept-edits", "Accept edits"),
                    level("plan", "Plan"),
                ]
            }
            _ => Vec::new(),
        }
    }
    /// The level a new session of `provider` started this way runs in when
    /// the client is left to itself: its own default, one of
    /// `permission_levels`. A start that names none gets it, so the session
    /// runs as the person would see it preselected. None where no level is
    /// offered; the client's own settings hold then.
    pub fn default_level(&self, provider: Provider) -> Option<String> {
        Self::default_for(
            provider,
            &self.permission_levels_in(provider, self.default_desktop(provider)),
        )
    }
    pub(super) fn default_for(provider: Provider, levels: &[PermissionLevel]) -> Option<String> {
        let own = match provider {
            // Codex's own: on request, in the workspace.
            Provider::Codex => "auto",
            _ => "default",
        };
        levels
            .iter()
            .find(|level| level.id == own)
            .map(|level| level.id.clone())
    }
    /// What a person may choose for `provider`: `offer` is what it offers
    /// them now (none where they may start none), `per_message` whether
    /// their message into a session it runs may name a model (the host's
    /// switches decide part of that). None where there is nothing to choose.
    pub fn choices(
        &self,
        offer: Option<&StartOffer>,
        provider: Provider,
        per_message: bool,
    ) -> Option<ClientChoices> {
        let routes: Vec<_> = offer
            .into_iter()
            .flat_map(|offer| {
                if offer.apps.is_empty() {
                    std::slice::from_ref(&offer.app)
                } else {
                    &offer.apps
                }
            })
            .map(|app| {
                if app == "desktop" {
                    StartApp::Desktop
                } else {
                    StartApp::Cli
                }
            })
            .collect();
        let models_wanted = per_message
            || routes
                .iter()
                .any(|&app| self.model_at_start_in(provider, app == StartApp::Desktop));
        let list = |app| {
            self.models_in(provider, app)
                .ok()
                .filter(|listed| !listed.models.is_empty())
        };
        // With two catalogs, the top-level list is always the desktop's,
        // even if the first choice in the picker is the CLI (Grok).
        let separate_cli =
            matches!(provider, Provider::Antigravity | Provider::Grok) && routes.len() > 1;
        let primary = if separate_cli {
            Some(StartApp::Desktop)
        } else {
            routes.first().copied()
        };
        let listed = models_wanted.then(|| list(primary)).flatten();
        let cli_models = (models_wanted && separate_cli)
            .then(|| list(Some(StartApp::Cli)))
            .flatten();
        let per_message = per_message
            && if separate_cli && provider == Provider::Grok {
                cli_models.is_some()
            } else {
                listed.is_some()
            };
        let apps: Vec<AppChoices> = routes
            .into_iter()
            .map(|app| {
                let desktop = app == StartApp::Desktop;
                let has_models = if separate_cli && !desktop {
                    cli_models.is_some()
                } else {
                    listed.is_some()
                };
                let permissions = self.permission_levels_in(provider, desktop);
                AppChoices {
                    app,
                    model_at_start: has_models && self.model_at_start_in(provider, desktop),
                    reasoning_effort_at_start: has_models
                        && self.effort_at_start_in(provider, desktop),
                    default_permission: Self::default_for(provider, &permissions),
                    permissions,
                }
            })
            .collect();
        let managed_start = apps.iter().any(|way| way.app == StartApp::Cli)
            && self.managed_start_available(provider);
        let anything = managed_start
            || per_message
            || apps.len() > 1
            || apps
                .iter()
                .any(|app| app.model_at_start || !app.permissions.is_empty());
        if !anything {
            return None;
        }
        let (default, default_reasoning_effort, models) = match listed {
            Some(listed) => (
                listed.default,
                listed.default_reasoning_effort,
                listed.models,
            ),
            None => (None, None, Vec::new()),
        };
        Some(ClientChoices {
            client: provider,
            managed_start,
            cli_models,
            default,
            default_reasoning_effort,
            models,
            apps,
            per_message,
        })
    }
}
