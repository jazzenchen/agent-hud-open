//! The quota windows' readings over a stretch of up to a year, for the
//! Statistics window's quota chart: each window's used share in runs drawn
//! without a break, thinned to a point or two a bin, and the resets between
//! its cycles. One window is read at a time by its key, never the whole
//! table, and only when a page asks. Each window also names the recorded
//! models whose calls in the stretch spend it, for the page's model filter,
//! and its cycles with what each used (`cycles`).
use super::*;
use crate::database::quota_link::QuotaLink;
use crate::l10n::tr;
use crate::naming::model_names::{consumer_name, vendor_name};
use crate::statistics::model_id;
use rusqlite::params;
use std::collections::BTreeSet;

pub(crate) mod cycles;

/// The furthest a history reaches back: what `quota_sample` keeps.
pub(crate) const KEPT_MS: i64 = 372 * 86_400_000;
/// About how many bins a history is thinned to, unless that makes a bin
/// longer than `MAX_BIN_MS`.
const BINS: i64 = 200;
/// The shortest bin.
const MIN_BIN_MS: i64 = 60_000;
/// The longest bin: a few readings a day stay, so each day's use can be told.
const MAX_BIN_MS: i64 = 3 * 3_600_000;
/// Readings further apart than this are a gap, unless the share stayed put
/// within one window length: nobody read the window in between, so no line
/// is drawn across it. A clock that reads less often (`pace`) gets twice its
/// longest wait instead (`gap_for`).
const GAP_MS: i64 = 20 * 60_000;

/// The gap for a window its clock reads at `pace`: `GAP_MS`, or twice the
/// longest wait between two of its readings where that is longer.
fn gap_for(pace: agent_hud_agents::account::Pace) -> i64 {
    pace.interval().map_or(GAP_MS, |every| {
        GAP_MS.max(2 * (every + pace.spread_most()).as_millis() as i64)
    })
}
/// A fall in the used share of this many points is a reset, as
/// `View::metrics` splits a cycle's readings.
const RESET_FALL: f64 = 5.0;

impl AgentHudCore {
    pub(super) fn quota_history(&mut self, params: Value) -> Result<Value, String> {
        let date = |key: &str| -> Result<Option<i64>, String> {
            match params.get(key) {
                None | Some(Value::Null) => Ok(None),
                Some(value) => value
                    .as_i64()
                    .or_else(|| value.as_str().and_then(metering::date_ms))
                    .filter(|at| *at >= 0)
                    .map(Some)
                    .ok_or_else(|| {
                        format!(
                            "quota_history.{key} must be an RFC3339 timestamp or epoch milliseconds"
                        )
                    }),
            }
        };
        let to = date("to")?.unwrap_or_else(|| Utc::now().timestamp_millis());
        let from = date("from")?.unwrap_or(to - 86_400_000);
        if to <= from {
            return Err("quota_history.from must be before quota_history.to".into());
        }
        let from = from.max(to - KEPT_MS);
        let bin = ((to - from) / BINS).clamp(MIN_BIN_MS, MAX_BIN_MS);
        let db = self
            .database
            .as_ref()
            .ok_or("Quota history is unavailable")?;
        // A single ordered range scan from `since` covers both `cycles` and the
        // `[from, to]` plot stretch; only when `span` holds nothing before
        // `from` do we fetch the single leading anchor prior to `since`.
        let read_before = |id: &str, bound: i64| -> rusqlite::Result<Option<(i64, f64)>> {
            let mut before = db.prepare_cached(
                "SELECT observed_at_ms,remaining FROM quota_sample
                 WHERE window_id=?1 AND observed_at_ms<?2
                 ORDER BY observed_at_ms DESC LIMIT 1",
            )?;
            let mut rows = before.query_map(params![id, bound], |r| {
                Ok((
                    r.get::<_, i64>(0)?,
                    (100.0 - r.get::<_, f64>(1)?).clamp(0.0, 100.0),
                ))
            })?;
            rows.next().transpose()
        };
        let read_since = |id: &str, since: i64| -> rusqlite::Result<Vec<cycles::Reading>> {
            let mut statement = db.prepare_cached(
                "SELECT observed_at_ms,remaining,reset_at_ms FROM quota_sample
                 WHERE window_id=?1 AND observed_at_ms>=?2 AND observed_at_ms<=?3
                 ORDER BY observed_at_ms",
            )?;
            let rows = statement.query_map(params![id, since, to], |r| {
                Ok((
                    r.get::<_, i64>(0)?,
                    (100.0 - r.get::<_, f64>(1)?).clamp(0.0, 100.0),
                    r.get::<_, Option<i64>>(2)?,
                ))
            })?;
            rows.collect()
        };
        let now = Utc::now().timestamp_millis();
        // The models the ledger recorded calls of in the stretch, by source
        // and model as recorded.
        let recorded = self
            .meters
            .view
            .as_ref()
            .map(|view| view.models_between(from, to))
            .unwrap_or_default()
            .into_iter()
            .filter(|(_, tokens)| *tokens > 0)
            .map(|(model, _)| model)
            .collect::<Vec<_>>();
        let mut windows = Vec::new();
        let mut agents = Vec::new();
        let mut vendors = BTreeSet::new();
        let mut models = BTreeMap::<String, Value>::new();
        for row in self
            .accounts
            .quotas
            .iter()
            .filter(|row| self.shown(row, "vendor"))
        {
            let Some(id) = row["id"].as_str() else {
                continue;
            };
            let vendor = row["vendor"].as_str().unwrap_or_default();
            if vendors.insert(vendor) {
                agents.push(json!({"id": vendor, "name": vendor_name(vendor)}));
            }
            let spending = QuotaLink::of(row)
                .map(|link| {
                    recorded
                        .iter()
                        .filter(|(source, model)| link.matches(source, model))
                        .map(|(source, model)| model_id(source, model))
                        .collect::<BTreeSet<_>>()
                })
                .unwrap_or_default();
            for model in &spending {
                models
                    .entry(model.clone())
                    .or_insert_with(|| json!({"id": model, "name": consumer_name(model)}));
            }
            let length = row["windowDurationSeconds"]
                .as_f64()
                .filter(|seconds| *seconds > 0.0)
                .map(|seconds| (seconds * 1000.0) as i64);
            let reset = row["resetAt"].as_str().and_then(metering::date_ms);
            let cycle_start = reset.zip(length).map(|(reset, length)| reset - length);
            let since = from - length.unwrap_or(7 * 86_400_000).max(1);
            let span = read_since(id, since)
                .map_err(|_| tr!("Quota history could not be read from SQLite"))?;
            let before_since = if span.first().is_none_or(|first| first.0 >= from) {
                read_before(id, since)
                    .map_err(|_| tr!("Quota history could not be read from SQLite"))?
            } else {
                None
            };
            let samples = history_samples_from_span(before_since, &span, from);
            let clock =
                agent_hud_agents::account::pace::clock_of(vendor, row["readFrom"]["id"].as_str());
            let gap = gap_for(agent_hud_agents::account::pace::pace(
                &self.settings[agent_hud_agents::account::pace::SETTING],
                clock,
            ));
            let (segments, resets) = history(&samples, from, to, bin, cycle_start, length, gap);
            let cycles = cycles::cycles(&span, length, reset)
                .into_iter()
                .filter(|cycle| cycle.end > from)
                .map(|cycle| cycle.json(now))
                .collect::<Vec<_>>();
            windows.push(json!({
                "id": id,
                "vendor": row["vendor"],
                "accountId": row["accountId"],
                "account": row["account"],
                "name": row["name"],
                "shortLabel": row["shortLabel"],
                "windowDurationSeconds": length.map(|length| length / 1000),
                "resetAt": row["resetAt"],
                "segments": segments
                    .iter()
                    .map(|points| points
                        .iter()
                        .map(|(at, used)| json!([at, (used * 100.0).round() / 100.0]))
                        .collect::<Vec<_>>())
                    .collect::<Vec<_>>(),
                "resets": resets,
                "cycles": cycles,
                "models": spending,
            }));
        }
        naming::window_names::settle_short_names(&mut windows);
        Ok(json!({
            "kind": "quota_history",
            "generatedAt": Utc::now().to_rfc3339(),
            "from": DateTime::<Utc>::from_timestamp_millis(from).map(|at| at.to_rfc3339()),
            "to": DateTime::<Utc>::from_timestamp_millis(to).map(|at| at.to_rfc3339()),
            "binSeconds": bin / 1000,
            "windows": windows,
            "agents": agents,
            "models": models.into_values().collect::<Vec<_>>(),
        }))
    }
}

/// Where a new cycle began between two readings of a window, (time, used
/// share) one after the other: the current cycle's start (`cycle_start`)
/// when it passed between them, else the later reading's time when the
/// used share fell by `RESET_FALL` points, the earliest the reset is known
/// to have happened; none within one cycle.
pub(crate) fn reset_between(
    previous: (i64, f64),
    next: (i64, f64),
    cycle_start: Option<i64>,
) -> Option<i64> {
    cycle_start
        .filter(|start| (previous.0 + 1..=next.0).contains(start))
        .or((previous.1 - next.1 >= RESET_FALL).then_some(next.0))
}

/// A window's readings, oldest first, as (time, used share), drawn from
/// `from` to `to`: the runs a line joins, each thinned to its first reading
/// and the last of every `bin`, and the resets that start a new cycle in
/// the stretch. Two readings are joined unless a reset falls between them,
/// the used share falling by `RESET_FALL` points or the current cycle's
/// start (`cycle_start`) passing, or they are more than `gap` apart
/// with the share moved or a whole window length (`length`, unknown counts
/// as none) between them. Within one cycle the share only grows, so the
/// same share at both ends of a gap shorter than a window is what it was
/// throughout. A reset found only by the fall is placed at the first
/// reading of the new cycle, the earliest it is known to have happened.
fn history(
    samples: &[(i64, f64)],
    from: i64,
    to: i64,
    bin: i64,
    cycle_start: Option<i64>,
    length: Option<i64>,
    gap: i64,
) -> (Vec<Vec<(i64, f64)>>, Vec<i64>) {
    let mut runs = Vec::<Vec<(i64, f64)>>::new();
    let mut resets = Vec::new();
    let mut run = Vec::new();
    for (index, sample) in samples.iter().copied().enumerate() {
        if let Some(previous) = index.checked_sub(1).map(|index| samples[index]) {
            let reset = reset_between(previous, sample, cycle_start);
            let apart = sample.0 - previous.0;
            let gap = apart > gap
                && ((sample.1 - previous.1).abs() >= 0.01
                    || length.is_none_or(|length| apart >= length));
            if let Some(at) = reset {
                if (from..=to).contains(&at) {
                    resets.push(at);
                }
            }
            if reset.is_some() || gap {
                runs.push(std::mem::take(&mut run));
            }
        }
        run.push(sample);
    }
    runs.push(run);
    // A reset the current cycle started at, read before or after the
    // stretch's first reading, is still a boundary in it.
    if let Some(start) = cycle_start.filter(|start| (from..=to).contains(start)) {
        if !resets.contains(&start) {
            resets.push(start);
            resets.sort_unstable();
        }
    }
    let segments = runs
        .into_iter()
        // A run wholly before the stretch, the reading that leads into it
        // alone, has nothing to draw.
        .filter(|run| run.last().is_some_and(|last| last.0 >= from))
        .map(|run| {
            let mut points = vec![run[0]];
            for (index, point) in run.iter().enumerate().skip(1) {
                let last_of_bin = run
                    .get(index + 1)
                    .is_none_or(|next| next.0.div_euclid(bin) != point.0.div_euclid(bin));
                if last_of_bin {
                    points.push(*point);
                }
            }
            points
        })
        .collect();
    (segments, resets)
}

pub(super) fn history_samples_from_span(
    before_since: Option<(i64, f64)>,
    span: &[cycles::Reading],
    from: i64,
) -> Vec<(i64, f64)> {
    let split = span.partition_point(|(at, _, _)| *at < from);
    let anchor = split
        .checked_sub(1)
        .map(|idx| (span[idx].0, span[idx].1))
        .or(before_since);
    let mut out = Vec::with_capacity(usize::from(anchor.is_some()) + (span.len() - split));
    if let Some(point) = anchor {
        out.push(point);
    }
    out.extend(span[split..].iter().map(|&(at, used, _)| (at, used)));
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const HOUR: i64 = 3_600_000;
    const MINUTE: i64 = 60_000;

    #[test]
    fn readings_join_within_a_cycle_and_part_at_resets_and_gaps() {
        let t = 1_800_000_000_000i64;
        let samples = [
            (t, 10.0),
            (t + 5 * MINUTE, 12.0),
            // A reset: the share falls by more than five points.
            (t + 10 * MINUTE, 1.0),
            (t + 15 * MINUTE, 3.0),
            // Agent HUD was not running and the share moved: a gap.
            (t + 3 * HOUR, 20.0),
            (t + 3 * HOUR + 5 * MINUTE, 22.0),
            // Quiet for hours at the same share, within one window: joined.
            (t + 7 * HOUR, 22.0),
        ];
        let (segments, resets) = history(
            &samples,
            t,
            t + 8 * HOUR,
            MINUTE,
            None,
            Some(5 * 24 * HOUR),
            GAP_MS,
        );
        assert_eq!(
            segments,
            vec![
                vec![(t, 10.0), (t + 5 * MINUTE, 12.0)],
                vec![(t + 10 * MINUTE, 1.0), (t + 15 * MINUTE, 3.0)],
                vec![
                    (t + 3 * HOUR, 20.0),
                    (t + 3 * HOUR + 5 * MINUTE, 22.0),
                    (t + 7 * HOUR, 22.0)
                ],
            ]
        );
        assert_eq!(resets, [t + 10 * MINUTE]);
        // Without a known window length, the same quiet hours are a gap.
        let (segments, _) = history(&samples, t, t + 8 * HOUR, MINUTE, None, None, GAP_MS);
        assert_eq!(segments.len(), 4);
    }

    #[test]
    fn the_current_cycles_start_is_a_reset_and_bins_keep_each_cycles_peak() {
        let t = 1_800_000_000_000i64;
        // Every minute for two hours, the share rising a point every quarter
        // hour; the current cycle started an hour in, from 3%: too small a
        // fall to tell a reset by.
        let samples = (0..120)
            .map(|minute| {
                let used = if minute < 60 {
                    (minute / 15) as f64
                } else {
                    ((minute - 60) / 15) as f64
                };
                (t + minute * MINUTE, used)
            })
            .collect::<Vec<_>>();
        let start = t + 60 * MINUTE;
        let (segments, resets) = history(
            &samples,
            t,
            t + 2 * HOUR,
            30 * MINUTE,
            Some(start - 30_000),
            Some(5 * HOUR),
            GAP_MS,
        );
        assert_eq!(resets, [start - 30_000]);
        assert_eq!(
            segments,
            vec![
                // The first reading, then the last of each half hour: the
                // last before the reset is the cycle's peak.
                vec![(t, 0.0), (t + 29 * MINUTE, 1.0), (t + 59 * MINUTE, 3.0)],
                vec![
                    (start, 0.0),
                    (t + 89 * MINUTE, 1.0),
                    (t + 119 * MINUTE, 3.0)
                ],
            ]
        );
    }

    #[test]
    fn the_reading_before_the_stretch_leads_a_line_into_it() {
        let t = 1_800_000_000_000i64;
        let from = t + HOUR;
        let (segments, _) = history(
            &[(t, 30.0), (t + 2 * HOUR, 30.0)],
            from,
            t + 3 * HOUR,
            MINUTE,
            None,
            Some(7 * 24 * HOUR),
            GAP_MS,
        );
        assert_eq!(segments, vec![vec![(t, 30.0), (t + 2 * HOUR, 30.0)]]);
        // Alone, with the share moved by the next reading, it draws nothing.
        let (segments, _) = history(
            &[(t, 30.0), (t + 2 * HOUR, 40.0)],
            from,
            t + 3 * HOUR,
            MINUTE,
            None,
            Some(7 * 24 * HOUR),
            GAP_MS,
        );
        assert_eq!(segments, vec![vec![(t + 2 * HOUR, 40.0)]]);
    }

    #[test]
    fn a_clock_read_less_often_draws_across_its_own_wait() {
        use agent_hud_agents::account::pace::{Every, Pace};
        let pace = |every| Pace {
            every,
            spread: true,
        };
        assert_eq!(gap_for(pace(Every::M3)), GAP_MS);
        assert_eq!(gap_for(pace(Every::Manual)), GAP_MS);
        assert_eq!(gap_for(pace(Every::H1)), 2 * 65 * MINUTE);
        let t = 1_800_000_000_000i64;
        let (segments, _) = history(
            &[(t, 10.0), (t + HOUR, 20.0)],
            t,
            t + 3 * HOUR,
            MINUTE,
            None,
            None,
            gap_for(pace(Every::H1)),
        );
        assert_eq!(segments.len(), 1);
    }

    #[test]
    fn span_binary_slice_reuses_in_span_anchor_and_falls_back_to_older_anchor_only_when_needed() {
        let from = 1_000_000i64;
        let span = vec![
            (from - 500, 12.0, None),
            (from - 100, 18.0, None),
            (from, 20.0, None),
            (from + 300, 25.0, None),
        ];
        // When `span` already has readings before `from`, the latest `< from` becomes the anchor.
        assert_eq!(
            history_samples_from_span(Some((from - 9_000, 3.0)), &span, from),
            vec![(from - 100, 18.0), (from, 20.0), (from + 300, 25.0)]
        );
        // When `span` starts at or after `from`, `before_since` leads into the stretch.
        assert_eq!(
            history_samples_from_span(Some((from - 9_000, 3.0)), &span[2..], from),
            vec![(from - 9_000, 3.0), (from, 20.0), (from + 300, 25.0)]
        );
    }
}
