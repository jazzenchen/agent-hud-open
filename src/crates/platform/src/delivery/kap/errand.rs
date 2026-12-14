//! A server started for one request where no Kimi Code runs (`kimi web --port
//! 0 --json`), as Kimi's guide has other agents do, and ended with it.
//!
//! Tried on 2026-12-13 (2.8.1, in a home of its own): a server started so
//! listens after 3-5 s and ends 1.5 s after it is told to; it registers
//! nothing, so nobody else finds it, and leaves no project.
use super::super::{
    process::{Errand, Silent},
    starts::{plan, StartConfig},
};
use super::TIMEOUT;
use crate::kap::Server;
use std::{path::Path, time::Duration};

/// How long a server started for this has to be ready.
const READY_WITHIN: Duration = Duration::from_secs(30);

/// The server, which ends as the errand is let go; else why it did not get
/// so far, none where `program` could not be started at all.
pub(super) fn start(
    config: &StartConfig,
    program: &Path,
) -> Result<(Server, Errand), Option<Silent>> {
    let arguments = ["web", "--port", "0", "--json"].map(str::to_owned);
    let home = Some(config.home.as_path());
    let mut plan = plan(config, program, arguments.to_vec(), home, 0);
    // One request is no reason to install a newer Kimi.
    plan.environment
        .insert("KIMI_CODE_NO_AUTO_UPDATE".into(), "1".into());
    let errand = Errand::start(&plan).map_err(|_| None)?;
    let server = errand
        .says(READY_WITHIN, |line| Server::started(line, TIMEOUT))
        .map_err(Some)?;
    Ok((server, errand))
}
