//! MiniMax Code's plan windows: the 5-hour and weekly use its own usage panel
//! shows, read from `GET /backend/account/token_plan/remains_percent` on
//! MiniMax's API host for the sign-in's region (Open #217). The answer is the
//! `model_remains` list the API-key reader parses, with percentages; a window
//! MiniMax does not limit (status 3) gets no row, as there.
use crate::account::{Host, HttpFailure, HttpRequest, Unread};
use crate::l10n::tr;
use crate::minimax::remains::{parse, Answer, Parsed};
use std::time::Duration;

const API_CN: &str = "https://api.minimaxi.com";
const API_EN: &str = "https://api.minimax.io";
const PATH: &str = "/backend/account/token_plan/remains_percent";

/// MiniMax's status for an account with no plan.
const NO_PLAN: i64 = 2062;

/// The plan's windows, or None when the account has no plan to read.
pub(super) fn windows(
    host: &dyn Host,
    global: bool,
    bearer: &str,
) -> Result<Option<Parsed>, Unread> {
    let url = format!("{}{PATH}", if global { API_EN } else { API_CN });
    let body = host
        .http_json(&HttpRequest {
            url: &url,
            secrets: &[("Authorization", bearer)],
            headers: &[("Accept", "application/json")],
            body: None,
            timeout: Duration::from_secs(15),
        })
        .map_err(|failure| match failure {
            HttpFailure::Status(401 | 403) => super::signed_out(),
            other => other.unread(),
        })?;
    match parse(&body, chrono::Utc::now().timestamp_millis()) {
        Ok(parsed) => Ok(Some(parsed)),
        Err(Answer::Refused) => Err(super::signed_out()),
        Err(Answer::Status(NO_PLAN)) => Ok(None),
        Err(Answer::Unrecognized) => {
            Err(tr!("MiniMax did not return a verifiable plan quota").into())
        }
        Err(Answer::Status(code)) => {
            Err(tr!("MiniMax plan quota returned status {{code}}", code = code).into())
        }
    }
}
