//! Cursor's individual tiers (cursor.com/help/account-and-billing/pricing,
//! checked as of `plans::CHECKED`). The reader reports the account's
//! `membershipType`.
//!
//! Since Cursor joined The X Subscription it sells Plus, Premium, Super and
//! Ultra, which share one weekly pool with Grok and state their usage as
//! multiples of Plus. Their `membershipType` is `plus`, `premium`, `super`
//! and `unified_ultra`: an account on The X Subscription reported `super`
//! and then `premium` after it moved to Premium (2026-11), and other
//! readers of Cursor's API capture `unified_ultra` for Ultra.
//!
//! The legacy plans, Pro, Pro+ and Ultra (`pro`, `pro_plus`, `ultra`),
//! keep two monthly pools and state their usage as multiples of Pro. They
//! are no longer sold, but their subscribers can still move between them,
//! so they stay a lineup of their own. Free is `free`; a Teams seat is not
//! priced here.
use crate::plans::{Catalog, Plan};

/// The X Subscription's tiers.
const X: &str = "x";
/// The plans Cursor sold before The X Subscription.
const LEGACY: &str = "legacy";

pub static CATALOG: Catalog = Catalog {
    provider: "cursor",
    vendor: None,
    plans: &[
        Plan {
            id: "cursor.plus",
            name: "Plus",
            monthly_usd: 8.0,
            multiple: Some(1.0),
            short_multiple: None,
            spellings: &["plus"],
            lineup: X,
        },
        Plan {
            id: "cursor.pro",
            name: "Pro",
            monthly_usd: 20.0,
            multiple: Some(1.0),
            short_multiple: None,
            spellings: &["pro"],
            lineup: LEGACY,
        },
        Plan {
            id: "cursor.premium",
            name: "Premium",
            monthly_usd: 30.0,
            multiple: Some(4.0),
            short_multiple: None,
            spellings: &["premium"],
            lineup: X,
        },
        Plan {
            id: "cursor.proplus",
            name: "Pro+",
            monthly_usd: 60.0,
            multiple: Some(3.0),
            short_multiple: None,
            spellings: &["proplus"],
            lineup: LEGACY,
        },
        Plan {
            id: "cursor.super",
            name: "Super",
            monthly_usd: 100.0,
            multiple: Some(15.0),
            short_multiple: None,
            spellings: &["super"],
            lineup: X,
        },
        Plan {
            id: "cursor.ultra",
            name: "Ultra",
            monthly_usd: 200.0,
            multiple: Some(20.0),
            short_multiple: None,
            spellings: &["ultra"],
            lineup: LEGACY,
        },
        Plan {
            id: "cursor.xultra",
            name: "Ultra",
            monthly_usd: 200.0,
            multiple: Some(50.0),
            short_multiple: None,
            spellings: &["unifiedultra"],
            lineup: X,
        },
    ],
    free: &["free"],
};
