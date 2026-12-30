//! Subscription plans with a published monthly list price, by provider: what
//! each tier is called, what it costs a month (US dollars, monthly billing,
//! before tax), how many times its lineup's base paid tier's usage it allows
//! where the vendor states it, and the spellings the provider's reader
//! reports for it. Each provider keeps its catalog in its own folder
//! (`<agent>/plans.rs`).
//!
//! A tier sold per seat is priced for one seat, since one signed-in account
//! holds one seat (ChatGPT Business's Standard and Premium seats); tiers
//! priced by quote, and reported names that could be more than one tier, are
//! left out, so an account on them stays unpriced. A provider's free tier is
//! listed apart (`Catalog::free`): it has no price, so no multiple either.
//!
//! A provider may sell more than one lineup at once (Cursor's legacy plans
//! beside The X Subscription, ChatGPT's personal plans beside Business
//! seats). An account moves between the tiers of its own lineup only, and
//! each lineup states its multiples against its own base tier, so advice
//! never leaves the lineup (`Plan::lineup`).
//!
//! A list price is what the vendor's page lists, not what one account pays:
//! yearly billing, regional prices and taxes all differ.

/// When the prices were last checked against the vendors' pricing pages.
pub const CHECKED: &str = "2026-11-29";

/// One tier with a published monthly price.
pub struct Plan {
    /// Kept with quota readings, so it never changes once shipped.
    pub id: &'static str,
    /// The vendor's current name for the tier.
    pub name: &'static str,
    /// US dollars a month, billed monthly, before tax.
    pub monthly_usd: f64,
    /// The usage the tier allows as a multiple of its lineup's base paid
    /// tier, as the vendor states it, for its longest (weekly or monthly)
    /// window; None where it states none.
    pub multiple: Option<f64>,
    /// The multiple for windows shorter than a day (Claude's five hours),
    /// where the vendor states a different one; None means `multiple`.
    pub short_multiple: Option<f64>,
    /// The plan as the provider's reader reports it, lower case with `+` as
    /// `plus` and only ASCII letters and digits (`max_20x` is `max20x`).
    pub spellings: &'static [&'static str],
    /// The tiers an account can move between, whose multiples share one base
    /// tier; empty where the provider sells one lineup. A tier is only ever
    /// advised to an account of its own lineup, so one the account cannot
    /// buy (Cursor's legacy plans, for an account on The X Subscription)
    /// never is.
    pub lineup: &'static str,
}

impl Plan {
    /// The tier's multiple for a window this many seconds long.
    pub fn multiple_for(&self, window_seconds: f64) -> Option<f64> {
        if window_seconds < 86_400.0 {
            self.short_multiple.or(self.multiple)
        } else {
            self.multiple
        }
    }
}

/// A provider's tiers, cheapest first.
pub struct Catalog {
    /// The provider's id in readings (`agents::account::Provider::id`).
    pub provider: &'static str,
    /// The one vendor whose models the plans sell, as the price catalog names
    /// it; None where they sell several vendors' (Cursor, Copilot,
    /// Antigravity).
    pub vendor: Option<&'static str>,
    pub plans: &'static [Plan],
    /// The spellings, as in `Plan::spellings`, of the provider's free tier.
    /// It is kept out of `plans`, which phones read and which price every
    /// tier above nothing.
    pub free: &'static [&'static str],
}

static CATALOGS: &[&Catalog] = &[
    &crate::antigravity::plans::CATALOG,
    &crate::claude::plans::CATALOG,
    &crate::codex::plans::CATALOG,
    &crate::cursor::plans::CATALOG,
    &crate::copilot::plans::CATALOG,
    &crate::grok::plans::CATALOG,
];

/// Every provider's catalog, in a fixed order, for what the Mac shares with
/// phones (each phone keeps a copy and refreshes it from a connected Mac).
pub fn catalogs() -> impl Iterator<Item = &'static Catalog> {
    CATALOGS.iter().copied()
}

/// The plan catalog of the provider with this id, if it has one.
pub fn catalog(provider: &str) -> Option<&'static Catalog> {
    CATALOGS
        .iter()
        .copied()
        .find(|catalog| catalog.provider == provider)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_tier_may_allow_another_multiple_in_short_windows() {
        let ultra = crate::claude::plans::CATALOG
            .plans
            .iter()
            .find(|plan| plan.id == "claude.max20x")
            .unwrap();
        assert_eq!(ultra.multiple_for(7.0 * 86_400.0), Some(10.0), "weekly");
        assert_eq!(ultra.multiple_for(5.0 * 3600.0), Some(20.0), "five hours");
        let pro = &crate::claude::plans::CATALOG.plans[0];
        assert_eq!(pro.multiple_for(5.0 * 3600.0), Some(1.0), "falls back");
    }

    #[test]
    fn every_catalog_belongs_to_an_account_reader_and_lists_its_tiers_cheapest_first() {
        let mut ids = std::collections::HashSet::new();
        for catalog in CATALOGS {
            assert!(
                crate::account_provider(catalog.provider).is_some(),
                "{}",
                catalog.provider
            );
            assert!(catalog
                .plans
                .windows(2)
                .all(|pair| pair[0].monthly_usd <= pair[1].monthly_usd));
            for plan in catalog.plans {
                assert!(ids.insert(plan.id), "{} is listed twice", plan.id);
                // Phones refuse a catalog with a tier priced at nothing.
                assert!(plan.monthly_usd > 0.0 && plan.multiple.is_none_or(|n| n > 0.0));
            }
            let spellings = catalog
                .plans
                .iter()
                .flat_map(|plan| plan.spellings)
                .chain(catalog.free)
                .collect::<Vec<_>>();
            for spelling in &spellings {
                assert!(
                    !spelling.is_empty()
                        && spelling
                            .chars()
                            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit()),
                    "{spelling} is not written as a reported plan is matched"
                );
            }
            assert_eq!(
                spellings.len(),
                spellings
                    .iter()
                    .collect::<std::collections::HashSet<_>>()
                    .len(),
                "a spelling names one tier of {}",
                catalog.provider
            );
        }
        assert!(catalog("deepseek").is_none());
    }

    #[test]
    fn each_lineup_states_its_multiples_against_its_own_base_tier() {
        for catalog in CATALOGS {
            let lineups = catalog
                .plans
                .iter()
                .map(|plan| plan.lineup)
                .collect::<std::collections::BTreeSet<_>>();
            for lineup in lineups {
                let multiples = catalog
                    .plans
                    .iter()
                    .filter(|plan| plan.lineup == lineup)
                    .filter_map(|plan| plan.multiple)
                    .collect::<Vec<_>>();
                assert!(
                    multiples.is_empty()
                        || multiples.iter().copied().fold(f64::MAX, f64::min) == 1.0,
                    "{} {lineup:?} has no base tier",
                    catalog.provider
                );
            }
        }
    }
}
