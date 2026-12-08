//! Each client's command line as last looked up, kept a few seconds: every
//! session's checks ask whether its server can be driven (`ready`), and a
//! lookup reads the disk, which for many sessions on each pass of a
//! product's worker held its starts and sends up for minutes (12-07).
use super::*;
use std::time::{Duration, Instant};

/// By client: when it was looked up, and what was found.
pub(super) type Found = std::collections::HashMap<Provider, (Instant, Option<PathBuf>)>;

/// How long a lookup is taken as it stands: one installed or removed meanwhile
/// is seen a moment later.
const KEPT: Duration = Duration::from_secs(5);

impl AcpDriver {
    /// `provider`'s command line, as `look` finds it, or as it found it less
    /// than `KEPT` ago.
    pub(super) fn found(
        &self,
        provider: Provider,
        look: impl FnOnce() -> Option<PathBuf>,
    ) -> Option<PathBuf> {
        let mut kept = self
            .found
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if let Some((at, path)) = kept.get(&provider) {
            if at.elapsed() < KEPT {
                return path.clone();
            }
        }
        let path = look();
        kept.insert(provider, (Instant::now(), path.clone()));
        path
    }
}
