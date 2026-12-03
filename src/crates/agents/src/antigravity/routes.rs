//! The two ways Agent HUD can work with Antigravity beyond reading its own
//! files, both off until the person turns one on (`access::Route`).
//!
//! When a notice changes in substance, raise its version: the person is
//! asked again. `access::route`'s tests hold each version's English text.
//! What a notice says of Google was last read on 2026-12-01, and its answer
//! in issue 2053 (2026-11-30, so before the terms of 2026-12-01) on
//! 2026-12-02. That answer is not the terms, and is never put as them.
use crate::access::{Part, Point, Route};
use crate::l10n::{tr, tr_in};

const TERMS: &str = "https://antigravity.google/terms";
const HEADLESS: &str = "https://antigravity.google/docs/cli/headless";
const TAKEOVER: &str = "https://github.com/google-antigravity/antigravity-cli/issues/1884";
const ANSWER: &str =
    "https://github.com/google-antigravity/antigravity-cli/issues/2053#issuecomment-7276575602";

/// Its own command line, `agy`, run for each thing asked of it.
pub static AGY: Route = Route {
    agent: super::AGENT.id,
    id: "agy",
    name: |_| "agy".to_owned(),
    recommended: true,
    on_by_default: false,
    version: 2,
    summary: || tr!("New sessions, the model list, and the quota when you refresh."),
    notice: agy,
};

/// The language server its apps run on this computer.
pub static LANGUAGE_SERVER: Route = Route {
    agent: super::AGENT.id,
    id: "languageServer",
    name: |language| tr_in(language, "Antigravity's local language server"),
    recommended: false,
    on_by_default: false,
    version: 2,
    summary: || {
        tr!("Messages, new sessions, the model list, permission requests and the quota, in the desktop app too.")
    },
    notice: language_server,
};

/// Point 4 of Google's answer, which allows a network or a VPN only for
/// `agy acp`. Neither route uses it, and each notice says so itself.
fn phone() -> Point {
    Point::from(
        tr!("On November 30, 2026, before its terms were last revised, Google's support said that sending prompts to Antigravity from a phone through paid iCloud sync or a paid relay requires a Gemini API key or Google Cloud credentials, not a personal sign-in. It said your own network or a private VPN is fine if one person uses it interactively, agy acp runs only on their own computer, and nothing is exposed publicly."),
        tr!("Google's answer in antigravity-cli issue 2053"),
        ANSWER,
    )
}

fn agy() -> Vec<Part> {
    vec![
        Part {
            heading: tr!("What Google says"),
            points: vec![
                Point::from(
                    tr!("Google's terms allow other apps to run its unmodified command line, agy, as this route does."),
                    tr!("Antigravity's terms"),
                    TERMS,
                ),
                phone(),
            ],
        },
        Part {
            heading: tr!("A known bug in agy"),
            points: vec![
                Point::from(
                    tr!("Since agy 1.5.17, a newly started agy can take over a conversation that another agy is running. This can disturb work in progress and use quota, sometimes a lot. Users reported it to Google, and the report is still open."),
                    tr!("antigravity-cli issue 1884"),
                    TAKEOVER,
                ),
                Point::ours(tr!("Agent HUD reproduced it on 1.5.18 and 1.5.21, and found no way to prevent it. It does not check whether another agy is running.")),
            ],
        },
        Part {
            heading: tr!("What Agent HUD advises"),
            points: vec![Point::ours(tr!("Agent HUD recommends this route. Use it only when no other Antigravity CLI session is at work, and turn it off while one is."))],
        },
        Part {
            heading: tr!("What this route does"),
            points: vec![
                Point::ours(tr!("It starts agy for each new session, to list the models, and to read your quota when you refresh and the CLI's status line has reported none. When “Let agents message each other” is on, agents can start sessions and list the models without asking you.")),
                Point::from(
                    tr!("A new session runs one turn in the background and can't ask you anything. Your Antigravity settings decide what it may do, which can include changing files. A step that needs your approval is turned down."),
                    tr!("Antigravity's headless mode"),
                    HEADLESS,
                ),
                Point::ours(tr!("It can't send messages to existing sessions, stop a turn or answer permission requests yet.")),
                Point::ours(tr!("Where your version of Agent HUD supports it, you can start a new session from your phone, but not send messages to existing ones. Google's answer about your own network and a private VPN is for agy acp. This route runs agy in headless mode instead.")),
            ],
        },
    ]
}

fn language_server() -> Vec<Part> {
    vec![
        Part {
            heading: tr!("What Google says"),
            points: vec![
                Point::from(
                    tr!("Google's support has said that other apps should never call the local language server, an internal interface. This route calls it."),
                    tr!("Google's answer in antigravity-cli issue 2053"),
                    ANSWER,
                ),
                Point::from(
                    tr!("Google's terms allow other apps to use Antigravity only through its supported interfaces. If you break them, Google may suspend your Antigravity access. You can appeal, and the rest of your Google account is not affected."),
                    tr!("Antigravity's terms"),
                    TERMS,
                ),
                phone(),
            ],
        },
        Part {
            heading: tr!("What Agent HUD advises"),
            points: vec![Point::ours(tr!("Agent HUD recommends the agy route instead. Turn this one on only if you accept the risk to your Antigravity access."))],
        },
        Part {
            heading: tr!("What this route does"),
            points: vec![
                Point::ours(tr!("It finds the Antigravity running on this computer and uses its language server, with the key that server keeps here, to read your account and quota, list the models, start sessions, send messages, stop a turn and answer permission requests. Desktop app conversations are included.")),
                Point::ours(tr!("You can use it here, and from your phone where your version of Agent HUD supports that. When “Let agents message each other” is on, agents can use it without asking you. It never starts agy.")),
                Point::ours(tr!("Google's answer about your own network and a private VPN is for agy acp, which this route does not use.")),
            ],
        },
    ]
}
