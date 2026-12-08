//! MiniMax as a brand: a plan with a quota and no client Agent HUD works
//! with.
use crate::brand::{Brand, Sessions};

pub static BRAND: Brand = Brand {
    id: "minimax",
    name: "MiniMax",
    engines: &[],
    sessions: Sessions::Apart,
    agents: None,
    quota: &["minimax"],
};
