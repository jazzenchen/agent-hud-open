//! Doubao as a brand: shown in Settings and Quota, reading personal subscription
//! and activity gift quotas via `WebSignIn`.
use crate::brand::{Brand, Engine, Kind, Sessions};

pub static BRAND: Brand = Brand {
    id: "doubao",
    name: "豆包",
    engines: &[Engine {
        kind: Kind::Desktop,
        id: "doubao",
        name: "豆包",
        found: &super::DISCOVERY,
        ways: &[],
        fittings: &[],
    }],
    sessions: Sessions::Apart,
    agents: None,
    quota: &["doubao"],
};
