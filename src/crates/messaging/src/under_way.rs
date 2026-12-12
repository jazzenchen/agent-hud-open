//! The deliveries under way: a call that comes again, and a message into a
//! session that is being handed one, wait for them (`deliver`).
use super::*;
use deliver::Pending;

impl Messaging {
    /// Marks `pending` as under way, for calls that must wait for it.
    pub(crate) fn fly_out(&mut self, call: Option<&str>, pending: &Pending) {
        let (client, session) = pending.target();
        self.flying.push((
            call.map(str::to_owned),
            (!session.is_empty()).then(|| (client.to_owned(), session.to_owned())),
        ));
    }

    /// Whether a delivery into this session is under way.
    pub(crate) fn delivering_to(&self, client: &str, session: &str) -> bool {
        self.flying.iter().any(|(_, target)| {
            target
                .as_ref()
                .is_some_and(|(c, s)| same_identity((c, s), (client, session)))
        })
    }
}
