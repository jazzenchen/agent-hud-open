//! The service while its route is on (`agents::access`): the way in to it,
//! and what it keeps until it closes.
use super::{Service, State};
use reqwest::blocking::Client;
use std::{
    sync::{Arc, Mutex, PoisonError},
    time::Duration,
};

/// The one service, with its connections and the servers it found, from its
/// first use until it is closed (`follow_routes`).
static SERVICE: Mutex<Option<Arc<Service>>> = Mutex::new(None);

/// Stops while the local service is closed (`agents::access`). Asked at every
/// way in (`service`), before each request (`Service::send`), as one may be
/// under way when it closes, and before the search for a running service
/// reads its credentials (`running::servers`), so every caller is covered.
pub(super) fn check_open() -> Result<(), String> {
    use agent_hud_agents::access::{Access, Use};
    match Access::BUILT_IN
        .closed_for_all(agent_hud_agents::antigravity::AGENT.id, Use::LocalService)
    {
        Some(_) => Err("Agent HUD does not use Antigravity's local service".into()),
        None => Ok(()),
    }
}
pub(super) fn service() -> Result<Arc<Service>, String> {
    check_open()?;
    kept()
}
fn kept() -> Result<Arc<Service>, String> {
    let mut kept = SERVICE.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some(service) = &*kept {
        return Ok(Arc::clone(service));
    }
    let http = Client::builder()
        .no_proxy()
        .redirect(reqwest::redirect::Policy::none())
        .danger_accept_invalid_certs(true)
        .connect_timeout(Duration::from_secs(1))
        .timeout(Duration::from_secs(2))
        .build()
        .map_err(|_| "Antigravity loopback client could not start".to_owned())?;
    let service = Arc::new(Service {
        http,
        state: Mutex::new(State {
            endpoints: Vec::new(),
            complete: false,
            failed_at: None,
        }),
        resolve: Mutex::new(()),
    });
    *kept = Some(Arc::clone(&service));
    Ok(service)
}
/// Once the local service is closed, drops the connections kept to it, with
/// the servers found and their credentials. A request already under way ends
/// by its own two-second limit, and no other follows it.
pub fn follow_routes() {
    if check_open().is_err() {
        forget();
    }
}
fn forget() {
    SERVICE
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .take();
}
#[cfg(test)]
mod tests {
    /// Both ways in stop before anything is looked for, so no caller finds a
    /// running service or reads its credentials.
    #[test]
    fn the_closed_service_is_neither_looked_for_nor_called() {
        let closed = super::check_open().unwrap_err();
        assert_eq!(super::service().err(), Some(closed.clone()));
        assert_eq!(super::super::running::servers().err(), Some(closed));
    }

    /// The connections and the servers found go with the route.
    #[test]
    fn closing_drops_what_was_kept() {
        let kept = std::sync::Arc::downgrade(&super::kept().unwrap());
        assert!(kept.upgrade().is_some());
        super::follow_routes();
        assert!(kept.upgrade().is_none());
    }
}
