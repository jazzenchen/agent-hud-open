//! Why a takeover or a hand-back failed, kept beside the start receipts in
//! `takeover-failures.json`, the newest last: the page and the HUD say only
//! that it did not work, and what an installed app prints is lost.
use super::super::starts::read_json;
use super::*;

const FILE: &str = "takeover-failures.json";
/// How many are kept.
const KEPT: usize = 50;

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Failed {
    at_ms: u64,
    /// `takeOver` or `handBack`.
    what: String,
    client: String,
    session: String,
    why: String,
}

/// Keeps why `what` of `session` failed. It never fails the caller, who tells
/// the person of the takeover, not of this.
pub(super) fn keep(receipts: &Path, what: &str, provider: Provider, session: &str, why: &Failure) {
    let path = receipts.join(FILE);
    let mut kept: Vec<Failed> = serde_json::from_value(read_json(&path)).unwrap_or_default();
    kept.push(Failed {
        at_ms: millis(SystemTime::now()),
        what: what.into(),
        client: provider.as_str().into(),
        session: session.into(),
        why: why.to_string(),
    });
    kept.drain(..kept.len().saturating_sub(KEPT));
    let _ = atomic_json(&path, &kept);
}

#[cfg(test)]
mod tests {
    use super::super::super::fixtures::StartFixture;
    use super::*;

    #[test]
    fn the_last_failures_are_kept_with_why() {
        let fixture = StartFixture::new();
        let receipts = fixture.receipts();
        for count in 0..KEPT + 3 {
            let why = Failure::Rejected(format!("refused {count}"));
            keep(&receipts, "takeOver", Provider::Claude, "s1", &why);
        }
        let kept: Vec<Failed> = serde_json::from_value(read_json(&receipts.join(FILE))).unwrap();
        assert_eq!(kept.len(), KEPT);
        let last = kept.last().unwrap();
        assert_eq!(
            (last.what.as_str(), last.client.as_str()),
            ("takeOver", "claude")
        );
        assert_eq!(last.session, "s1");
        assert!(last.why.contains("refused 52"), "{}", last.why);
    }
}
