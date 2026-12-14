//! A queued message to an idle session Agent HUD may open over its client's
//! own server, Kimi Code's KAP server or an ACP server
//! (`LocalClients::may_wake`): rather than wait for the session's
//! next turn to end, it goes in at once (`LocalClients::wake`). Who asked for
//! it, as its own file says, is part of that: where Agent HUD has closed
//! waking to them, it waits for its stop hook, as if there were no wakes. The
//! session's stop hook takes any message that still waits when a turn ends,
//! whatever is kept here: the claim in the hook channel lets only one of the
//! two have it. One the server turned down waits again, and says why. A busy
//! session, as for a moment after each turn, is tried again until the
//! message expires; after any other answer it is not.
use super::*;
use agent_hud_core::naming::surfaces::{Category, Surface};
use agent_hud_platform::delivery::acp;
use agent_hud_platform::delivery::acp::standing::Prompted;
use deliver::{Delivered, Pending, Work};
use std::collections::HashMap;

/// What is remembered of the wakes, for this run only.
#[derive(Default)]
pub(crate) struct Wakes {
    /// Those under way, by message.
    under_way: HashMap<String, UnderWay>,
    /// The messages tried before, with when each may be tried again (never,
    /// without one) and how often its session was in use.
    tried: HashMap<String, (Option<i64>, u32)>,
}

struct UnderWay {
    client: String,
    session: String,
    began: i64,
}

impl Wakes {
    /// Whether a wake is under way in `session`.
    fn busy(&self, client: &str, session: &str) -> bool {
        let same =
            |wake: &UnderWay| same_identity((&wake.client, &wake.session), (client, session));
        self.under_way.values().any(same)
    }

    /// The wake of the message `id` ended; its session was `in_use` or not.
    /// One that left the message as it was is no try.
    fn ended(&mut self, id: &str, tried: bool, in_use: bool) {
        let Some(wake) = self.under_way.remove(id).filter(|_| tried) else {
            return;
        };
        let (again, refused) = self.tried.entry(id.to_owned()).or_default();
        *again = in_use.then(|| {
            *refused += 1;
            wake.began + wait_after(*refused)
        });
    }
}

/// How long a message waits once its session was found busy for the
/// `refused`th time: 10 and 30 seconds, as it is for a moment after each
/// turn, then 1, 2 and 4 minutes, and 8 each time after.
fn wait_after(refused: u32) -> i64 {
    const SECONDS: [i64; 6] = [10, 30, 60, 120, 240, 480];
    SECONDS[(refused as usize - 1).min(SECONDS.len() - 1)] * 1_000
}

/// The folder to open a session in, where its row says it is idle: nothing
/// is woken, or said to be, without it.
pub(crate) fn idle_folder(row: &Value) -> Option<PathBuf> {
    let idle = state(row) == "idle" && row["hooks"]["state"] != "running";
    let folder = row["cwd"].as_str().map(PathBuf::from);
    folder.filter(|folder| idle && folder.is_absolute())
}

/// What a session's row says of its prompts; nothing where it does not.
pub(crate) fn prompted(row: &Value) -> Prompted {
    serde_json::from_value(row["prompted"].clone()).unwrap_or_default()
}

impl Messaging {
    /// The queued messages whose sessions Agent HUD opens over ACP, oldest
    /// first, each with who asked for it, as its own file says; a follow-up,
    /// which waits for no answer, among them. Not those waking is closed to,
    /// by who asked: only their stop hook takes them.
    pub(crate) fn wakeable(&self) -> impl Iterator<Item = (&Message, By)> {
        let queued = |message: &&Message| message.kind == Kind::Send && message.state == "queued";
        self.journal
            .messages()
            .filter(queued)
            .filter_map(|message| {
                let provider = Provider::parse(&message.to.client)
                    .filter(|provider| self.clients.wakes_idle_now(*provider))?;
                let (session, request) = (&message.to.session_id, &message.request_id);
                let by = self.clients.asked_by(provider, session, request);
                (!self.clients.wake_closed(provider, by)).then_some((message, by))
            })
    }

    /// The wakes this look hands over with the lock let go: the oldest
    /// queued message of each idle session that no turn of Agent HUD's runs
    /// in, nor a delivery is under way to.
    pub(crate) fn plan_wakes(&mut self, host: &Host<'_>, now: i64, planned: &mut Vec<Pending>) {
        let language = language(host.snapshot);
        let waiting = self.wakeable();
        let waiting = waiting.map(|(message, by)| (message.clone(), by));
        let waiting = waiting.collect::<Vec<_>>();
        let Wakes { under_way, tried } = &mut self.wakes;
        // One under way reads taken, and may be queued again after it.
        tried.retain(|id, _| {
            under_way.contains_key(id) || waiting.iter().any(|(message, _)| &message.id == id)
        });
        // The sessions with a message still to be tried again: newer ones
        // wait behind it, so they go in in order.
        let mut behind: Vec<(&str, &str)> = Vec::new();
        for (message, by) in &waiting {
            let (client, session) = (&message.to.client, &message.to.session_id);
            let to = (client.as_str(), session.as_str());
            match self.wakes.tried.get(&message.id) {
                _ if behind.iter().any(|older| same_identity(*older, to)) => continue,
                Some((None, _)) => continue,
                Some((Some(again), _)) if now < *again => {
                    behind.push(to);
                    continue;
                }
                _ => {}
            }
            let Some(row) = find_in(host.snapshot, client, session) else {
                continue;
            };
            let Some(folder) = idle_folder(row) else {
                continue;
            };
            let provider = provider(client);
            let prompted = prompted(row);
            if !self.clients.may_wake(provider, session, &prompted, *by)
                || self.clients.acp_running(provider, session)
                || self.wakes.busy(client, session)
                || self.delivering_to(client, session)
            {
                continue;
            }
            let under_way = UnderWay {
                client: client.clone(),
                session: session.clone(),
                began: now,
            };
            self.wakes.under_way.insert(message.id.clone(), under_way);
            planned.push(Pending {
                work: Work::Wake {
                    clients: self.clients.clone(),
                    provider,
                    folder,
                    prompted,
                },
                surface: Surface::new(Category::Mcp, &message.from.client),
                message: message.clone(),
                text: String::new(),
                language,
                settles: None,
                plane: None,
                draft: None,
                again: false,
                stopped: false,
            });
        }
    }

    /// What became of a wake, on the message's record: started, uncertain,
    /// or still queued with the reason.
    pub(crate) fn record_wake(
        &mut self,
        woken: &Message,
        language: Language,
        delivered_to: &Delivered,
    ) -> Value {
        let provider = provider(&woken.to.client);
        let over_kap = self.clients.over_kap(provider);
        let name = match over_kap {
            true => agent_hud_platform::delivery::kap::name(provider),
            false => acp::name(provider),
        };
        let failed = |reason: &str| match over_kap {
            true => words::kap_failed(language, &plain(reason)),
            false => words::acp_failed(language, name, &plain(reason)),
        };
        let (mut tried, mut in_use) = (true, false);
        // None: what the channel says of it stands.
        let (state, reason) = match delivered_to {
            Delivered::Sent(Ok(receipt)) => {
                let reason = receipt.reason.as_deref();
                tried = receipt.state != DeliveryState::Waiting || reason.is_some();
                in_use = reason == Some(acp::IN_USE);
                let reason = reason.map(|reason| match receipt.state {
                    DeliveryState::Waiting if in_use => words::acp_in_use(language, name),
                    DeliveryState::Waiting => failed(reason),
                    _ => plain(reason),
                });
                (Some(delivered(receipt.state)), reason)
            }
            Delivered::Sent(Err(error)) => (None, Some(plain(error))),
            Delivered::Queued(..) | Delivered::Started(_) => (None, None),
        };
        self.wakes.ended(&woken.id, tried, in_use);
        let message = self.journal.messages_mut().find(|m| m.id == woken.id);
        let Some(message) = message else {
            return Value::Null;
        };
        if let Some(state) = state {
            message.state = state.into();
            message.code = outcome_code(delivered_to, state);
        }
        // One left as it was keeps why it waits.
        if tried {
            message.reason = reason;
        }
        let answer = json!({"state": message.state, "reason": message.reason});
        if message.state == "started" {
            self.held.remove(&woken.id);
        }
        self.journal.save();
        answer
    }
}

/// Hands over what a look planned, with `deliver`, and gives each result to
/// `finished`. A wake can take a minute, so each is on a thread of its own
/// and holds up neither the others nor the next look; the rest go one after
/// another, here.
pub fn hand_over(
    planned: Vec<Pending>,
    now: i64,
    deliver: fn(&Pending, i64) -> Delivered,
    finished: impl Fn(Pending, Delivered) + Clone + Send + 'static,
) {
    for pending in planned {
        if matches!(pending.work, Work::Wake { .. }) {
            let finished = finished.clone();
            std::thread::spawn(move || {
                let delivered = deliver(&pending, now);
                finished(pending, delivered);
            });
        } else {
            let delivered = deliver(&pending, now);
            finished(pending, delivered);
        }
    }
}
