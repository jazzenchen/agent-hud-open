//! Observe durable submissions and receipt updates from every desktop sender.
//! A replay of a saved receipt never submits anything. No message text or
//! second copy of the delivery state is retained by this observer.
use super::*;
use agent_hud_core::{MessagePhase, SessionAction, StandardEvent};
use std::{
    path::Path,
    sync::{PoisonError, Weak},
    time::Instant,
};

// The desktop runtime owns the dispatcher. Its senders (including the product
// worker and deferred ACP queue) outlive individual requests, never the owner.
static DESKTOP: Mutex<Weak<Observer>> = Mutex::new(Weak::new());

pub(crate) struct Observer {
    dispatch: Box<dyn Fn(StandardEvent) + Send + Sync>,
    pending: Mutex<HashMap<PathBuf, Correlation>>,
}

struct Correlation {
    source: String,
    by: By,
    message_id: String,
    submitted: Instant,
}

impl Observer {
    pub(crate) fn install(dispatch: impl Fn(StandardEvent) + Send + Sync + 'static) -> Arc<Self> {
        let observer = Arc::new(Self {
            dispatch: Box::new(dispatch),
            pending: Mutex::default(),
        });
        *DESKTOP.lock().unwrap_or_else(PoisonError::into_inner) = Arc::downgrade(&observer);
        observer
    }
    pub(crate) fn publish(&self, event: StandardEvent) {
        (self.dispatch)(event);
    }
}

fn desktop() -> Option<Arc<Observer>> {
    DESKTOP
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .upgrade()
}

pub(super) fn session_action(action: SessionAction, provider: Provider, session: &str) {
    if let Some(observer) = desktop() {
        observer.publish(StandardEvent::session_action(
            action,
            provider.as_str(),
            session,
        ));
    }
}

pub(super) fn submitted(
    path: &Path,
    request: &SendRequest,
    asked: Asked<'_>,
    message_id: Option<&str>,
) {
    if request.operation == Operation::Interrupt {
        return;
    }
    let Some(observer) = desktop() else { return };
    let source = asked
        .agent
        .filter(|s| Provider::parse(s) == Some(request.provider))
        .unwrap_or(request.provider.as_str());
    let id = message_id.unwrap_or(&request.request_id);
    let mut pending = observer
        .pending
        .lock()
        .unwrap_or_else(PoisonError::into_inner);
    // Match the receipt journal's retention window for unresolved attempts.
    pending.retain(|_, p| p.submitted.elapsed() < journal::RECEIPT_WINDOW);
    pending.insert(
        path.to_owned(),
        Correlation {
            source: source.to_owned(),
            by: asked.by,
            message_id: id.to_owned(),
            submitted: Instant::now(),
        },
    );

    observer.publish(StandardEvent::message(
        source,
        Some(&request.session_id),
        id,
        &request.request_id,
        asked.by,
        MessagePhase::Sending {
            text: &request.text,
        },
    ));
}

/// Called only after the updated receipt has been saved. A later turn failure
/// cannot undo a confirmed delivery. Taking the correlation also deduplicates
/// concurrent refreshes and ignores records from a prior run.
pub(super) fn recorded(path: &Path, receipt: &Receipt) {
    use DeliveryState::*;
    let Some(observer) = desktop() else { return };
    let channel = receipt.channel;
    let phase = match receipt.state {
        Started | Steered => MessagePhase::Delivered {
            turn: receipt.turn_id.as_deref(),
            channel,
        },
        Failed | Cancelled | Refused | Expired => {
            let Some(code) = undelivered::code(receipt) else {
                return;
            };
            if matches!(code, undelivered::TIMED_OUT | undelivered::MAY_HAVE_RUN) {
                return;
            }
            MessagePhase::Failed { code, channel }
        }
        Waiting | Queued | Taken | Uncertain | CancelRequested | Interrupted => return,
    };
    let Some(link) = observer
        .pending
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .remove(path)
    else {
        return;
    };
    observer.publish(StandardEvent::message(
        &link.source,
        Some(&receipt.session_id),
        &link.message_id,
        &receipt.request_id,
        link.by,
        phase,
    ));
}

pub(super) fn starting(
    request: &StartRequest,
    by: By,
    message_id: Option<&str>,
) -> Option<impl FnOnce(&StartReceipt)> {
    let observer = desktop()?;
    let source = request.provider.as_str();
    let id = message_id.unwrap_or(&request.request_id).to_owned();
    observer.publish(StandardEvent::message(
        source,
        None,
        &id,
        &request.request_id,
        by,
        MessagePhase::Sending {
            text: &request.text,
        },
    ));
    Some(move |receipt: &StartReceipt| {
        let channel = receipt.channel;
        let phase = match receipt.state.as_str() {
            // A Codex thread can exist while its initial prompt is only queued.
            "started" if channel != Some(agent_hud_agents::brand::Means::Queue) => {
                MessagePhase::Delivered {
                    turn: None,
                    channel,
                }
            }
            "rejected" | "failed" => MessagePhase::Failed {
                code: receipt.code.as_deref().unwrap_or(undelivered::REFUSED),
                channel,
            },
            _ => return,
        };
        observer.publish(StandardEvent::message(
            source,
            receipt.session_id.as_deref(),
            &id,
            &receipt.request_id,
            by,
            phase,
        ));
    })
}
