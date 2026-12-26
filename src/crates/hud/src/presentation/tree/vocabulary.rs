//! What a panel tree may hold: the controls, the data they read, the formats,
//! the actions and the edit steps, and the catalog get_hud lists them in.
use super::*;

/// The node types of the panel's own parts. They are in every panel.
pub(super) const OWN: &[&str] = &[
    "panel",
    "blocks",
    "tokens",
    "sessions",
    "quotaHistory",
    "planValue",
    "quota",
    "balance",
];
pub(super) const CONTROLS: &[&str] = &[
    "row", "column", "grid", "repeat", "text", "logo", "image", "bar", "rings", "segments",
    "chart", "divider", "picker",
];
pub(super) const PARENTS: &[&str] = &["row", "column", "grid", "repeat"];
/// The controls that can hold the panel's own sections: a repeat cannot.
pub(super) const HOLDERS: &[&str] = &["row", "column", "grid"];
pub(super) const VALIGNS: &[&str] = &["top", "center", "bottom"];
pub(super) const GAPS: &[&str] = &["none", "small", "medium", "large"];
pub(super) const ALIGNS: &[&str] = &["start", "center", "end", "spread"];
pub(super) const TEXT_ALIGNS: &[&str] = &["start", "center", "end"];
pub(super) const TEXT_STYLES: &[&str] = &["title", "body", "caption", "figure"];
pub(super) const COLORS: &[&str] = &[
    "primary",
    "secondary",
    "tertiary",
    "level",
    "agent",
    "ok",
    "warning",
    "critical",
];
pub(super) const SIZES: &[&str] = &["small", "medium", "large"];
/// An image's sizes: `fill` spans its parent width.
pub(super) const IMAGE_SIZES: &[&str] = &["small", "medium", "large", "fill"];
pub(crate) const IMAGE_FITS: &[&str] = &["contain", "cover", "fill"];
pub(crate) const IMAGE_EXTENSIONS: &[&str] = &["png", "jpg", "jpeg", "webp", "gif", "svg"];
pub(super) const IMAGE_PATH_LIMIT: usize = 1024;
pub(super) const IMAGE_DATA_URI_LIMIT: usize = 256_000;
/// A ring's sizes: `fill` is as wide as its place, up to 200 points (CustomControl.tsx).
pub(super) const RING_SIZES: &[&str] = &["small", "medium", "large", "fill"];
/// What a ring without a legend shows inside it.
pub(super) const CENTERS: &[&str] = &["percent", "none"];
/// How many columns and rows a control inside a grid covers at most.
pub(super) const SPANS_IN_GRID: (i64, i64) = (6, 4);
pub(super) const SPANS: &[&str] = &["full", "half", "third", "quarter", "fifth", "sixth"];
pub(super) const LEVELS: &[&str] = &["normal", "warning", "critical", "stale"];
pub(super) const FORMATS: &[&str] = &[
    "percent",
    "number",
    "money",
    "tokens",
    "countdown",
    "relative",
    "clock",
    "date",
    "weekday",
];
pub(super) const PERIODS: &[&str] = &["day", "week", "month"];
pub(super) const STATISTICS_TABS: &[&str] = &["tokens", "sessions"];
pub(super) const SETTINGS_PAGES: &[&str] = &[
    "general",
    "display",
    "agents",
    // Gone: its rows are on each agent's page. Kept so a saved HUD that
    // names it still opens, on Agents.
    "agent-plugins",
    "prices",
    "relays",
    "local-network",
    "updates",
];
pub(super) const OPENS: &[&str] = &["statistics", "session", "settings"];
pub(super) const VERBS: &[&str] = &["open", "set", "next", "copy"];
pub(super) const CONDITIONS: &[&str] = &["is", "in", "not", "above", "below", "present"];
pub(super) const EDITS: &[&str] = &["update", "insert", "move", "remove", "replace"];
/// At most this many controls of an agent's own in one panel, this deep.
pub(super) const NODE_LIMIT: usize = 300;
pub(super) const DEPTH_LIMIT: usize = 8;
pub(super) const REPEAT_LIMIT: i64 = 20;
pub(super) const RING_ITEMS: i64 = 4;
pub(super) const TEXT_LIMIT: usize = 200;

/// What a control may read: each item of a collection, by the item's name inside a
/// `repeat` over it, with its fields.
pub(super) struct Collection {
    pub(super) name: &'static str,
    pub(super) item: &'static str,
    pub(super) fields: &'static [(&'static str, &'static str)],
}

pub(super) const COLLECTIONS: &[Collection] = &[
    Collection {
        name: "windows",
        item: "window",
        fields: &[
            ("id", "the window's id"),
            ("agent", "the agent's id, such as claude or codex"),
            ("account", "the account's id"),
            ("accountName", "the account's name"),
            (
                "kind",
                "the same on every computer, such as claude-session or claude-weekly",
            ),
            ("name", "its full name, such as Current session"),
            ("short", "its short name, such as 5h or Weekly"),
            ("used", "the share used, 0 to 1; shown as a percentage"),
            (
                "remaining",
                "the share left, 0 to 1 (1 minus used); shown as a percentage",
            ),
            ("level", "normal, warning, critical or stale"),
            (
                "resetsAt",
                "when it resets; shown as the panel's rows show it: the time left within a day, else the weekday and time",
            ),
            ("burn", "the share used per hour"),
            (
                "runsOutAt",
                "when it would run out at this pace, if before the reset",
            ),
        ],
    },
    Collection {
        name: "balances",
        item: "balance",
        fields: &[
            ("id", "the balance's id"),
            ("agent", "the agent's id, such as deepseek"),
            ("account", "the account's id"),
            ("name", "its name"),
            ("amount", "what is left; shown as money"),
            ("currency", "such as USD or CNY"),
            ("level", "normal, warning or critical"),
            ("cost", "the estimated cost today; shown as money"),
            ("runsOutAt", "when it would run out at this pace"),
        ],
    },
    Collection {
        name: "accounts",
        item: "account",
        fields: &[
            ("id", "the account's id"),
            ("agent", "the agent's id"),
            ("name", "the account's name"),
            ("plan", "its plan, such as Pro or Ultra"),
        ],
    },
    Collection {
        name: "agents",
        item: "agent",
        fields: &[
            ("id", "such as claude or codex; a logo's agent"),
            ("name", "such as Claude Code"),
            ("sessions", "how many sessions it has in the list"),
            ("running", "how many of them are running now"),
            (
                "tokens",
                "its tokens in the last 24 hours, cache reads included; shown short, such as 9.6M",
            ),
        ],
    },
    Collection {
        name: "sessions",
        item: "session",
        fields: &[
            (
                "id",
                "the session's id; open it with {\"open\": \"session\"}",
            ),
            ("agent", "the agent's id"),
            ("title", "its title"),
            ("project", "its project folder"),
            ("state", "running, waiting or idle"),
            ("updatedAt", "its last message; shown as a relative time"),
            ("tokens", "its tokens; shown short, such as 1.2M"),
            ("cost", "its estimated cost; shown as money"),
            ("currency", "what its cost is in, such as USD or CNY"),
            ("model", "its model's name"),
        ],
    },
];
pub(super) const NOW_FIELDS: &[(&str, &str)] = &[(
    "time",
    "the current time; shown as a clock, or with |date or |weekday",
)];
pub(super) const TOKENS_FIELDS: &[(&str, &str)] = &[
    ("total", "total recorded tokens; shown short, such as 1.2B"),
    ("day", "tokens in the last 24 hours; shown short"),
    ("input", "total input tokens; shown short"),
    ("output", "total output tokens; shown short"),
    ("cache", "total cache tokens; shown short"),
    ("reasoning", "total reasoning tokens; shown short"),
    ("usd", "estimated total cost in USD; shown as money"),
    ("cny", "estimated total cost in CNY; shown as money"),
];

pub(crate) fn is_hex_color(s: &str) -> bool {
    let Some(hex) = s.strip_prefix('#') else {
        return false;
    };
    matches!(hex.len(), 3 | 4 | 6 | 8) && hex.bytes().all(|b| b.is_ascii_hexdigit())
}

pub(crate) fn is_image_src(s: &str) -> bool {
    if s.is_empty() {
        return false;
    }
    if let Some(rest) = s.strip_prefix("data:image/") {
        if s.len() > IMAGE_DATA_URI_LIMIT {
            return false;
        }
        return [
            "png;base64,",
            "jpeg;base64,",
            "jpg;base64,",
            "webp;base64,",
            "gif;base64,",
            "svg+xml;base64,",
        ]
        .iter()
        .any(|prefix| rest.starts_with(prefix) && rest.len() > prefix.len());
    }
    if s.len() > IMAGE_PATH_LIMIT || s.contains('\0') {
        return false;
    }
    let path = std::path::Path::new(s);
    if path
        .components()
        .any(|c| matches!(c, std::path::Component::ParentDir))
    {
        return false;
    }
    if !(s.starts_with('/') || s.starts_with("~/") || (s.len() > 2 && s.as_bytes()[1] == b':')) {
        return false;
    }
    path.extension()
        .and_then(|e| e.to_str())
        .is_some_and(|ext| IMAGE_EXTENSIONS.contains(&ext.to_ascii_lowercase().as_str()))
}

pub(super) fn collection(name: &str) -> Option<&'static Collection> {
    COLLECTIONS.iter().find(|c| c.name == name)
}

pub(super) fn item(name: &str) -> Option<&'static Collection> {
    COLLECTIONS.iter().find(|c| c.item == name)
}

pub(super) fn field_names(fields: &'static [(&'static str, &'static str)]) -> Vec<&'static str> {
    fields.iter().map(|(name, _)| *name).collect()
}

// MARK: The catalog

/// Everything a tree may hold, as get_hud lists it: the spec an agent builds from.
pub(in crate::presentation) fn catalog() -> Value {
    let described = |fields: &[(&str, &str)]| -> Value {
        Value::Object(
            fields
                .iter()
                .map(|(name, what)| ((*name).to_owned(), json!(what)))
                .collect(),
        )
    };
    let mut data = Map::new();
    for c in COLLECTIONS {
        data.insert(
            c.name.into(),
            json!({"item": c.item, "fields": described(c.fields)}),
        );
    }
    data.insert("now".into(), json!({"fields": described(NOW_FIELDS)}));
    data.insert("tokens".into(), json!({"fields": described(TOKENS_FIELDS)}));
    json!({
        "howItWorks": [
            "get_hud's panel is the hover panel as a tree. Each node has an id, a type and its fields; parents have children.",
            "The panel's own parts are the sections blocks, tokens, sessions, quotaHistory and planValue, and one quota or balance block per agent inside blocks. They cannot be deleted; hide one with hidden: true. quotaHistory and planValue start hidden: show one with hidden: false.",
            "Add your own controls from controls below: as a section of the panel (inside panel), or as a block among the agents' blocks (inside blocks).",
            "To put sections side by side, insert a row into panel and move blocks, tokens, sessions, quotaHistory or planValue into it, or into a column or grid inside it. Each section still appears once, and no repeat holds one. Two columns want a panel width of 720 or more.",
            "Change the panel with edit, a list of steps that each name a node by its id. Or send the whole tree back as panel.",
            "Text shows data with placeholders such as {window.used}, {window.remaining} or {tokens.day}. Inside a repeat over windows, each item is window; now, tokens and state can be read anywhere.",
            "Panel surface (panel.surface or top-level panelSurface) and Simple HUD surface (hud.surface) are separate: each has its own appearance (inherit/dark/light), transparency (0 solid to 1 clear), clearGlass, background colour/image and blur. Both default to inheriting screen \"all\" and can be overridden per screen.",
            "Pass presetName when drafting to save the panel layout, panel surface and inheritable HUD style/surface (without screen-specific notch/edge/position) as a named preset once the user clicks Save, and from \"preset:<name>\" to load any saved preset from get_hud's presets list.",
            "Nothing is saved until the person presses Save in the panel."
        ],
        "own": {
            "panel": {"fields": {"spacing": "compact, regular or roomy", "separators": "true or false: each block and section a card of its own, or none", "width": "points (540 by default); drawn at most as wide as the screen", "countdown": "true or false: the reset countdowns", "surface": super::super::surface::panel_surface_catalog()}, "children": "the sections blocks, tokens, sessions, quotaHistory and planValue, and your own controls; a row, column or grid of yours placed here may hold sections"},
            "blocks": {"fields": {"hidden": "true or false", "width": "points, for the section inside a row, column or grid of yours"}, "children": "one quota or balance block per agent, and your own controls; span half to sixth puts two to six on a line when there is room"},
            "quota": {"fields": {"widget": "bar, rings, segments, number or chart", "rows": "the order of its row ids", "hiddenRows": "row ids to hide", "accounts": "show only these account ids", "hiddenAccounts": "account ids to hide", "countdown": "true or false", "columns": "2 to 6, for number", "ringSize": "small, medium or large, for rings and segments with their legend", "legend": "false makes a compact block, about square: the logo and name with the account's plan at the right, then the picker, then one larger ring with the most used window's figure inside, then when that window resets", "span": "full, half, third, quarter, fifth or sixth of a line (not for bar); blocks next to each other asking the same share it where each keeps about 200 points, a compact block about 130, else fewer to a line", "period": "day, week or month, for chart", "hidden": "true or false"}},
            "balance": {"fields": {"widget": "number or chart", "period": "day, week or month", "span": "full, half, third, quarter, fifth or sixth", "hidden": "true or false"}},
            "tokens": {"fields": {"period": "day, week or month", "agents": "agent names from get_hud's tokens.offeredAgents", "models": "model ids from tokens.offeredModels", "hiddenModels": "model ids to hide", "modelOrder": "model ids in order", "title": "optional custom heading instead of Tokens (up to 60 characters)", "header": "true (default) or false to hide the heading and period bar", "unit": "optional custom unit label instead of tok (up to 16 characters)", "hidden": "true or false", "width": "points, for the section inside a row, column or grid of yours"}},
            "quotaHistory": {"shows": "each quota window's used share over the period, one line per window on a 0 to 100% axis, with its reading now", "fields": {"period": "day, week or month", "agents": "only these agents' windows, by agent name such as claude or codex", "hiddenModels": "model ids from tokens.offeredModels; a window is hidden once every model whose calls spend it is", "hidden": "true or false (hidden at first)", "width": "points, for the section inside a row, column or grid of yours"}},
            "planValue": {"shows": "each signed-in plan beside what its last 30 days of calls on this computer would cost at API list prices, as a multiple of the plan's monthly price", "fields": {"agents": "only these agents' plans", "hiddenModels": "model ids from tokens.offeredModels, left out of the value", "hidden": "true or false (hidden at first)", "width": "points, for the section inside a row, column or grid of yours"}},
            "sessions": {"fields": {"limit": "1 to 10", "period": "day or week", "agents": "agent names from sessions.offeredAgents", "projects": "project ids from sessions.offeredProjects", "hidden": "true or false", "width": "points, for the section inside a row, column or grid of yours"}}
        },
        "controls": {
            "row": {"fields": {"gap": "none, small, medium or large", "align": "where the children sit along it: start (the default), center, end, or spread to both ends", "valign": "top, center or bottom: where they sit top to bottom; left out, centred, or at the top when it holds a section, column or grid"}, "children": "side by side; bars, columns, grids and sections share the room left equally, and a control with a width keeps it"},
            "column": {"fields": {"gap": "none, small, medium or large", "align": "start, center or end; left out, the children take its whole width"}, "children": "one under another"},
            "grid": {"fields": {"columns": "2 to 6", "gap": "none, small, medium or large"}, "children": "in cells, left to right, filling gaps; a child's colSpan and rowSpan make it cover more cells, for a big ring among small ones"},
            "repeat": {"fields": {"over": "windows, balances, accounts, agents or sessions", "where": "only items whose fields have these values, such as {\"agent\": \"claude\"}; a list allows several", "sort": "a field to sort by; -used sorts largest first", "limit": "1 to 20"}, "children": "drawn once for each item, in the repeat's parent"},
            "text": {"fields": {"text": "words and placeholders, up to 200 characters", "style": "title, body, caption or figure (a large number)", "color": "primary, secondary, tertiary, level, agent, ok, warning, critical, or a hex colour (#rrggbb / #rrggbbaa)", "align": "start, center or end"}},
            "logo": {"fields": {"agent": "an agent's id, or {window.agent}", "size": "small, medium or large"}},
            "image": {"fields": {"src": "local image path (png, jpg, webp, gif, svg) or data:image/... URI", "size": "small (16px), medium (24px), large (36px) or fill", "height": "optional height in points", "radius": "optional corner radius in points, 0 to 240", "fit": "contain (default), cover or fill", "opacity": "0 to 1"}},
            "bar": {"fields": {"value": "0 to 1, or a placeholder such as {window.used} or {window.remaining}", "level": "normal, warning, critical, or {window.level}; sets the colour", "color": "optional override colour: semantic name or hex (#rrggbb / #rrggbbaa)", "track": "optional hex colour for the bar's background track"}},
            "rings": {"fields": {"items": "which windows: {\"over\": \"windows\", \"where\": {...}, \"sort\": ..., \"limit\": up to 4}; one ring each, the first outermost", "size": "small, medium, large, or fill: as wide as its place, up to 200 points", "legend": "true or false: the windows' names and percentages beside it; without them, pointing at the ring shows them", "center": "with legend false: percent (the most used window's share) or none (the default)", "color": "optional override colour: semantic name or hex (#rrggbb / #rrggbbaa)"}},
            "segments": {"fields": {"items": "as for rings; one segment each, the first on top", "size": "as for rings", "legend": "as for rings", "center": "as for rings", "color": "as for rings"}},
            "chart": {"fields": {"period": "day, week or month", "agent": "an agent's id, or all agents when left out", "title": "optional custom heading instead of Tokens (supports placeholders)", "header": "true (default) or false to hide the heading and period bar", "unit": "optional custom unit label instead of tok"}, "draws": "the tokens over the period, by model"},
            "divider": {"fields": {"color": "optional hex colour (#rrggbb / #rrggbbaa)"}},
            "picker": {"fields": {"state": "the name of a state its block declares", "options": "2 to 6 of {\"value\": ..., \"text\": ...}; the value shown is the state's"}}
        },
        "everyControl": {
            "id": "letters, digits, - and _; required on a control placed in panel or blocks, given for the others when left out",
            "when": "show it only when a condition holds: {\"value\": \"{window.level}\", \"in\": [\"warning\", \"critical\"]}; one of is, in, not, above, below or present",
            "onClick": "what a click does; see actions",
            "hidden": "true or false",
            "span": "full, half, third, quarter, fifth or sixth of a line; for a control placed in blocks",
            "width": "points: a fixed width, so controls in different rows line up; left out, it takes what it needs",
            "colSpan": "1 to 6: how many columns it covers, inside a grid",
            "rowSpan": "1 to 4: how many rows it covers, inside a grid",
            "state": "for a control placed in panel or blocks: {\"name\": {\"options\": [...], \"default\": ...}}, read as {state.name} by everything inside it"
        },
        "data": data,
        "placeholders": "Write {item.field} in text, or {item.field|format} to pick a format: percent, number, money, tokens, countdown, relative, clock, date or weekday. A field has a format of its own when none is picked.",
        "actions": {
            "open": "{\"open\": \"statistics\", \"tab\": \"tokens\" or \"sessions\", \"agent\": optional, \"session\": optional}, {\"open\": \"session\", \"session\": \"{session.id}\"}, {\"open\": \"settings\", \"page\": general, display, agents, prices, relays, local-network or updates}",
            "set": "{\"set\": \"tab\", \"to\": \"week\"}: sets a state",
            "next": "{\"next\": \"tab\"}: the state's next option",
            "copy": "{\"copy\": \"{session.title}\"}: copies the text"
        },
        "edits": {
            "update": "{\"update\": \"claude\", \"widget\": \"rings\"}: sets fields of a node; null clears one",
            "insert": "{\"insert\": {node}, \"after\": \"claude\"}; or \"before\": id, or \"into\": id with an optional \"at\": index",
            "move": "{\"move\": \"codex\", \"before\": \"claude\"}; or \"after\" or \"into\"",
            "remove": "{\"remove\": \"clock\"}; the panel's own parts are hidden instead",
            "replace": "{\"replace\": \"clock\", \"with\": {node}}: one of your own controls"
        },
        "examples": [
            {"ask": "Show Claude's windows as rings", "edit": [{"update": "claude", "widget": "rings"}]},
            {"ask": "Put a clock above the agents", "edit": [{"insert": {"id": "clock", "type": "text", "text": "{now.time|clock} · {now.time|weekday}", "style": "title"}, "into": "blocks", "at": 0}]},
            {"ask": "List the windows over 80%", "edit": [{"insert": {"id": "tight", "type": "column", "gap": "small", "children": [{"type": "repeat", "over": "windows", "where": {"level": ["warning", "critical"]}, "sort": "-used", "limit": 5, "children": [{"type": "row", "align": "spread", "children": [{"type": "text", "text": "{window.agent} {window.short}"}, {"type": "text", "text": "{window.used}", "color": "level"}]}]}]}, "before": "tokens"}]}
        ],
        "hudSurface": super::super::surface::hud_surface_catalog(),
        "simpleStyles": super::super::simple_style::described(),
        "limits": {"controls": NODE_LIMIT, "depth": DEPTH_LIMIT, "repeat": REPEAT_LIMIT, "text": TEXT_LIMIT}
    })
}
