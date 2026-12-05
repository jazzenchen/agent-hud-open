//! How long a quota window is, as the HUD groups them.
use serde::{Deserialize, Serialize};
use serde_json::Value;

/// How long a window is, as the HUD groups them.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum WindowKind {
    FiveHours,
    Week,
    Month,
    /// Any other length, one that is not known, and a value this build does
    /// not know.
    #[serde(other)]
    Other,
}

impl WindowKind {
    /// The kind of the window a reader's row describes; `Other` where it
    /// states no length.
    pub fn of_row(row: &Value) -> Self {
        row["windowDurationSeconds"]
            .as_f64()
            .filter(|seconds| *seconds > 0.0)
            .map_or(Self::Other, |seconds| {
                Self::of_seconds(seconds.round() as u64)
            })
    }
    /// The kind as rows name it (`windowKind`).
    pub fn as_str(self) -> &'static str {
        match self {
            Self::FiveHours => "fiveHours",
            Self::Week => "week",
            Self::Month => "month",
            Self::Other => "other",
        }
    }
    pub fn of_seconds(seconds: u64) -> Self {
        const HOUR: u64 = 3600;
        const DAY: u64 = 24 * HOUR;
        match seconds {
            s if s == 5 * HOUR => Self::FiveHours,
            s if s == 7 * DAY => Self::Week,
            s if (28 * DAY..=31 * DAY).contains(&s) => Self::Month,
            _ => Self::Other,
        }
    }
}
