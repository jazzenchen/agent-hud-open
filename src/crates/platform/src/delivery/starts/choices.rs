//! What a person may choose for a new session beyond its folder and words:
//! where it runs (the command line or the desktop app, where a client has
//! both), its model and thinking level, and its permission level. Each is
//! offered only where the start route really applies it; a permission level
//! is one the client itself offers, never one that skips every request.
use super::*;
use crate::delivery::models;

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
    /// The model a session gets when none is named.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub default: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub default_reasoning_effort: Option<String>,
    /// Empty where no way takes a model.
    pub models: Vec<models::Model>,
    /// The ways a new session may start, the default first. Empty where the
    /// client starts none here.
    pub apps: Vec<AppChoices>,
    /// A message into a session it runs can name a model.
    pub per_message: bool,
}

impl SessionStarts {
    /// The ways a new session of `provider` may start when the client has
    /// both here. Claude Code's background job runs either as it is (the
    /// command line) or until its first turn ends and then in the desktop
    /// app; Codex's first message goes to the shared command-line daemon or
    /// to the desktop app's queue. Empty where there is only one way.
    pub fn start_apps(&self, provider: Provider) -> Vec<StartApp> {
        let both = match provider {
            Provider::Claude => self.desktop(provider) && self.config.claude().is_some(),
            Provider::Codex => {
                codex::MODEL_AT_START
                    && self.desktop(provider)
                    && self
                        .config
                        .codex_data
                        .join("app-server-control/app-server-control.sock")
                        .exists()
            }
            _ => false,
        };
        if both {
            vec![StartApp::Cli, StartApp::Desktop]
        } else {
            Vec::new()
        }
    }
    /// Whether a start runs in the client's desktop app: the one it names,
    /// where the client has it, else the client's usual way.
    pub(super) fn runs_in_desktop(&self, request: &StartRequest) -> Result<bool> {
        let usual = self.desktop(request.provider);
        // Codex with one engine chosen alone: the choice decides, before
        // the usual app does (`codex_chosen`).
        if request.provider == Provider::Codex {
            let pinned = super::super::codex_chosen::pinned();
            if let Some(decided) =
                super::super::codex_chosen::start_in_desktop(pinned, request.app, usual)
            {
                return decided;
            }
        }
        match request.app {
            None => Ok(usual),
            Some(app) if (app == StartApp::Desktop) == usual => Ok(usual),
            Some(app) if self.start_apps(request.provider).contains(&app) => {
                Ok(app == StartApp::Desktop)
            }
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
        match provider {
            Provider::Codex => codex::MODEL_AT_START && !desktop,
            Provider::Claude => !desktop,
            Provider::Antigravity => true,
            Provider::DeepSeek => !crate::delivery::deepseek::no_session_selector(),
            // Its ACP server takes a model before the first prompt; over KAP
            // it starts in its own.
            Provider::Kimi => self.kap_drives(provider).is_none() && provider.over_acp(),
            _ => false,
        }
    }
    /// Whether a new session of `provider` started this way takes an
    /// independent thinking level.
    pub fn effort_at_start_in(&self, provider: Provider, desktop: bool) -> bool {
        match provider {
            Provider::Codex | Provider::Kimi | Provider::DeepSeek => {
                self.model_at_start_in(provider, desktop)
            }
            _ => false,
        }
    }
    /// The permission levels a new session of `provider` started this way
    /// may name, by the client's own names. Claude Code's `--permission-mode`
    /// holds for its background job and after the desktop app takes the
    /// session in: the app keeps the mode the session recorded (tried with
    /// Claude Code 2.1.335 and the app on 2026-12-06: a job started in
    /// `default` ran its turn in the app in `default`, one started with no
    /// mode ran there in `auto`, Claude Code's own default). Codex's shared
    /// daemon takes an approval policy and sandbox with `thread/start`; its
    /// desktop app runs the first message in the app's own. Kimi Code's ACP
    /// server takes a mode before the first prompt, and so does `agy acp`
    /// (`default`, `accept-edits`, `plan`; it turns down any other, YOLO
    /// too). Each client's levels that ask for nothing come last, marked
    /// (Claude's auto and bypass, Codex's full access, Kimi's YOLO): the
    /// person's to choose, never preselected (owner, 2026-12-07).
    pub fn permission_levels(&self, provider: Provider, desktop: bool) -> Vec<PermissionLevel> {
        let level = |id: &str, name: &str| PermissionLevel {
            id: id.into(),
            name: name.into(),
            never_asks: false,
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
                unasked("bypassPermissions", "Bypass permissions"),
            ],
            Provider::Codex if !desktop && codex::MODEL_AT_START => vec![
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
            Provider::Antigravity
                if self.agy_starts() && self.starts_over_acp(Provider::Antigravity) =>
            {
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
    pub fn default_level(&self, provider: Provider, desktop: bool) -> Option<String> {
        let own = match provider {
            // Codex's own: on request, in the workspace.
            Provider::Codex => "auto",
            _ => "default",
        };
        self.permission_levels(provider, desktop)
            .into_iter()
            .find(|level| level.id == own)
            .map(|level| level.id)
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
        let apps: Vec<StartApp> = match offer {
            None => Vec::new(),
            Some(offer) if offer.apps.is_empty() => {
                vec![if offer.app == "desktop" {
                    StartApp::Desktop
                } else {
                    StartApp::Cli
                }]
            }
            // The command line first: the one a start from the page takes
            // unless the person picks the app.
            Some(_) => vec![StartApp::Cli, StartApp::Desktop],
        };
        let apps: Vec<AppChoices> = apps
            .into_iter()
            .map(|app| {
                let desktop = app == StartApp::Desktop;
                AppChoices {
                    app,
                    model_at_start: self.model_at_start_in(provider, desktop),
                    reasoning_effort_at_start: self.effort_at_start_in(provider, desktop),
                    permissions: self.permission_levels(provider, desktop),
                    default_permission: self.default_level(provider, desktop),
                }
            })
            .collect();
        let models_wanted = per_message || apps.iter().any(|app| app.model_at_start);
        let listed = models_wanted
            .then(|| self.models(provider).ok())
            .flatten()
            .filter(|listed| !listed.models.is_empty());
        let per_message = per_message && listed.is_some();
        let apps: Vec<AppChoices> = apps
            .into_iter()
            .map(|mut app| {
                if listed.is_none() {
                    app.model_at_start = false;
                    app.reasoning_effort_at_start = false;
                }
                app
            })
            .collect();
        let anything = per_message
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
            default,
            default_reasoning_effort,
            models,
            apps,
            per_message,
        })
    }
}
