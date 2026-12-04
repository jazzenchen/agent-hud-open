//! Whole-cycle estimates from the meter view and persisted quota readings.

use super::{date_ms, View, READ_WINDOW_MS};
use crate::database::quota_link::QuotaLink;
use crate::iso;
use serde_json::{json, Value};
use std::collections::BTreeMap;

const BUCKET_MS: i64 = 15 * 60 * 1000;
// Extrapolate at most fivefold; a small change in a rounded reading would
// otherwise make a large change in the result.
const MIN_USED_POINTS: f64 = 20.0;

pub(super) struct CapacityInterval {
    from: i64,
    to: i64,
    used: f64,
}

impl CapacityInterval {
    pub(super) fn from_readings(
        row: &Value,
        current: &[(i64, f64)],
        remaining: f64,
        now: i64,
        usable: impl Fn(i64) -> bool,
    ) -> Option<Self> {
        let &(latest_at, latest_remaining) = current.last()?;
        let observed = row["observedAt"].as_str().and_then(date_ms)?;
        if row["status"] == "stale"
            || latest_at != observed
            || (latest_remaining - remaining).abs() > 0.000_001
        {
            return None;
        }
        // A restoration changes what a point of quota represents. Use only
        // readings since the most recent increase, even a small one.
        let start = current
            .windows(2)
            .rposition(|pair| pair[1].1 > pair[0].1)
            .map_or(0, |index| index + 1);
        // Find the clean endpoints independently of the freshness check.
        let mut clean = current[start..]
            .iter()
            .filter(|(at, _)| *at >= now - READ_WINDOW_MS && usable(*at));
        let &(from, first) = clean.next()?;
        let &(to, last) = clean.next_back()?;
        let used = first - last;
        (from < to && (MIN_USED_POINTS..=100.0).contains(&used)).then_some(Self { from, to, used })
    }
}

impl View {
    pub(super) fn capacity_boundary_is_usable(&self, link: &QuotaLink<'_>, at: i64) -> bool {
        let offset = at.rem_euclid(BUCKET_MS);
        if offset == 0 {
            return true;
        }
        let start = at - offset;
        let first = self.buckets.partition_point(|b| b.at < start);
        !self.buckets[first..]
            .iter()
            .take_while(|b| b.at == start)
            .any(|b| link.matches(&b.source, &b.model))
    }

    pub(super) fn capacity_estimate(
        &self,
        link: &QuotaLink<'_>,
        interval: CapacityInterval,
    ) -> Option<Value> {
        let CapacityInterval { from, to, used } = interval;
        let first = self.buckets.partition_point(|b| b.at < from);
        let mut tokens = 0;
        let mut all_priced = true;
        let mut amounts = BTreeMap::<&str, i128>::new();
        for bucket in self.buckets[first..]
            .iter()
            .take_while(|b| b.at + BUCKET_MS <= to)
        {
            if !link.matches(&bucket.source, &bucket.model) {
                continue;
            }
            tokens += bucket.usage.total();
            if let Some(cost) = &bucket.cost {
                *amounts.entry(&cost.currency).or_default() += cost.amount_pico;
            } else {
                all_priced = false;
            }
        }
        if tokens == 0 {
            return None;
        }
        let scale = 100.0 / used;
        let amounts = all_priced.then(|| {
            amounts
                .into_iter()
                .map(|(currency, amount)| (currency, amount as f64 / 1e12 * scale))
                .collect::<BTreeMap<_, _>>()
        });
        Some(json!({
            "tokens": (tokens as f64 * scale).round(),
            "amounts": amounts,
            "from": iso(from),
            "to": iso(to),
            "usedPercent": used
        }))
    }
}
