//! GitHub Copilot's individual tiers (docs.github.com/en/copilot/get-started/plans,
//! checked as of `plans::CHECKED`). The reader names the plan from the
//! account's `access_type_sku` (`free`, `pro`, `pro_plus`, `max`,
//! `business`, `enterprise`, else the SKU itself), falling back to
//! `copilot_plan`, which says `individual` for Free and Pro alike and so
//! prices nothing. Business and Enterprise seats are left out.
//!
//! The plans are metered in GitHub AI Credits a month: base credits plus a
//! flex allotment GitHub may change, 1,500 for Pro, 7,000 for Pro+ and
//! 20,000 for Max in all; the multiples are of those totals.
use crate::plans::{Catalog, Plan};

pub static CATALOG: Catalog = Catalog {
    provider: "copilot",
    vendor: None,
    plans: &[
        Plan {
            id: "copilot.pro",
            name: "Pro",
            monthly_usd: 10.0,
            multiple: Some(1.0),
            short_multiple: None,
            spellings: &["pro"],
            lineup: "",
        },
        Plan {
            id: "copilot.proplus",
            name: "Pro+",
            monthly_usd: 39.0,
            multiple: Some(7_000.0 / 1_500.0),
            short_multiple: None,
            spellings: &["proplus"],
            lineup: "",
        },
        Plan {
            id: "copilot.max",
            name: "Max",
            monthly_usd: 100.0,
            multiple: Some(20_000.0 / 1_500.0),
            short_multiple: None,
            spellings: &["max"],
            lineup: "",
        },
    ],
    free: &["free"],
};
