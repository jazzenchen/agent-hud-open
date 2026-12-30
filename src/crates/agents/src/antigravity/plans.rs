//! Google AI subscription tiers that Antigravity spends, at US monthly prices
//! (antigravity.google / one.google.com, checked 2026-11-19). Google states how
//! the Pro and Ultra tiers compare (Ultra 5x / 20x of Pro) but gives Plus no
//! multiple for Antigravity, so Plus has a price and no multiple, and no
//! downgrade advice points at it.
//! The desktop/IDE language server reports `Google AI Pro` (and Ultra tiers);
//! the CLI status line reports short names such as `Pro`. Bare `Google AI Ultra`
//! or `Ultra` could be 5x or 20x and stays unpriced; free / starter tiers have
//! no monthly list price.
use crate::plans::{Catalog, Plan};

pub(super) const ULTRA_5X: &str = "Google AI Ultra 5x";
pub(super) const ULTRA_20X: &str = "Google AI Ultra 20x";

pub static CATALOG: Catalog = Catalog {
    provider: "antigravity",
    vendor: None,
    plans: &[
        Plan {
            id: "antigravity.plus",
            name: "Google AI Plus",
            monthly_usd: 4.99,
            multiple: None,
            short_multiple: None,
            spellings: &["googleaiplus", "plus"],
            lineup: "",
        },
        Plan {
            id: "antigravity.pro",
            name: "Google AI Pro",
            monthly_usd: 19.99,
            multiple: Some(1.0),
            short_multiple: None,
            spellings: &["googleaipro", "pro"],
            lineup: "",
        },
        Plan {
            id: "antigravity.ultra5x",
            name: ULTRA_5X,
            monthly_usd: 99.99,
            multiple: Some(5.0),
            short_multiple: None,
            spellings: &["googleaiultra5x", "ultra5x"],
            lineup: "",
        },
        Plan {
            id: "antigravity.ultra20x",
            name: ULTRA_20X,
            monthly_usd: 199.99,
            multiple: Some(20.0),
            short_multiple: None,
            spellings: &["googleaiultra20x", "ultra20x"],
            lineup: "",
        },
    ],
    free: &[],
};
