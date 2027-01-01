//! What the helper says: each reply goes to its order, which sessions have
//! a turn running is kept, and its questions are put to the person.
use super::*;
use crate::acp::{
    wire::{Event, Outcome},
    PermissionAsk, Withdrawn,
};
use std::{
    io::{BufRead, BufReader, Read},
    sync::atomic::{AtomicBool, Ordering},
};

impl Client {
    /// Follows the helper's events until it ends.
    pub(super) fn read(&self, launch: u64, events: Box<dyn Read + Send>, orders: &Orders) {
        let mut lines = BufReader::new(events).lines().map_while(Result::ok);
        // The questions asked, each with its client and session and the
        // mark that nobody waits for its answer any more.
        let mut asked: HashMap<u64, (String, String, Arc<AtomicBool>)> = HashMap::new();
        let (off, error) = match lines.next().map(|line| serde_json::from_str(&line)) {
            // Its hello comes before it reads an order: it read none.
            None => (None, stopped()),
            Some(Ok(Event::Hello { protocol })) if protocol == PROTOCOL => {
                for line in lines {
                    match serde_json::from_str(&line) {
                        Ok(Event::Ask { ask, question }) => {
                            // Only those still asked are kept.
                            asked.retain(|_, (_, _, gone)| Arc::strong_count(gone) > 1);
                            let gone = Arc::new(AtomicBool::new(false));
                            let whose = (question.client.clone(), question.session.clone());
                            asked.insert(ask, (whose.0, whose.1, gone.clone()));
                            self.ask(ask, question, gone, orders.clone());
                        }
                        Ok(Event::Withdrawn { ask }) => {
                            if let Some((_, _, gone)) = asked.remove(&ask) {
                                gone.store(true, Ordering::SeqCst);
                            }
                        }
                        // A turn that ended takes its questions with it: an
                        // agent stopped while it waited on one need not say
                        // that it withdrew it (agy acp, Windows, 12-06).
                        Ok(Event::Ended {
                            client,
                            session,
                            end,
                        }) => {
                            asked.retain(|_, (of, at, gone)| {
                                let theirs = *of == client && *at == session;
                                if theirs {
                                    gone.store(true, Ordering::SeqCst);
                                }
                                !theirs
                            });
                            self.hear(
                                launch,
                                Event::Ended {
                                    client,
                                    session,
                                    end,
                                },
                            );
                        }
                        Ok(event) => self.hear(launch, event),
                        Err(_) => {}
                    }
                }
                (None, unanswered())
            }
            first => {
                let off = tr!("This copy of Agent HUD has another version's ACP helper.");
                // One that says another protocol refuses the app's hello too,
                // before it reads an order.
                let error = match first {
                    Some(Ok(Event::Hello { .. })) => AcpError::Unsupported(off.clone()),
                    _ => unanswered(),
                };
                (Some(off), error)
            }
        };
        for (_, _, gone) in asked.values() {
            gone.store(true, Ordering::SeqCst);
        }
        self.ended(launch, off, error);
    }

    /// Notes an event of the helper started `launch`th, unless that one was
    /// ended meanwhile and these are the last lines it wrote.
    fn hear(&self, launch: u64, event: Event) {
        if let Event::Running {
            client,
            session,
            running: false,
            ..
        } = &event
        {
            // After the state below says so: the listener may send at once.
            let (client, session) = (client.clone(), session.clone());
            self.note(launch, event);
            return self.went_idle(client, session);
        }
        self.note(launch, event);
    }

    fn note(&self, launch: u64, event: Event) {
        let mut state = self.lock();
        if state.helper.as_ref().is_none_or(|h| h.launch != launch) {
            return;
        }
        match event {
            Event::Reply { id, outcome } => {
                if let Some(reply) = state.waiting.remove(&id) {
                    let _ = reply.send(match outcome {
                        Outcome::Ok(session) => Ok(session),
                        Outcome::Error(error) => Err(error),
                    });
                }
            }
            Event::Running {
                client,
                session,
                running: true,
                turn_id,
            } => {
                state.turns.insert((client, session), turn_id);
            }
            Event::Running {
                client, session, ..
            } => {
                state.turns.remove(&(client, session));
            }
            Event::Agent { client, about } => {
                state.about.insert(client, about);
            }
            Event::Ended {
                client,
                session,
                end,
            } => {
                let at = std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .map_or(0, |since| since.as_millis() as u64);
                let ends = state.ends.entry((client, session)).or_default();
                ends.push((at, end));
                let over = ends.len().saturating_sub(ENDS);
                ends.drain(..over);
            }
            Event::Hello { .. } | Event::Ask { .. } | Event::Withdrawn { .. } => {}
        }
    }

    /// Puts a question to the person on a thread of its own, since an answer
    /// can take minutes and the events must be read meanwhile.
    fn ask(&self, ask: u64, question: PermissionAsk, gone: Arc<AtomicBool>, orders: Orders) {
        let permissions = self.permissions.clone();
        std::thread::spawn(move || {
            let withdrawn = Withdrawn::new(move || gone.load(Ordering::SeqCst));
            let option = permissions.ask(question, withdrawn);
            if let Ok(line) = line(&Order::Answer { ask, option }) {
                orders.write(line);
            }
        });
    }
}
