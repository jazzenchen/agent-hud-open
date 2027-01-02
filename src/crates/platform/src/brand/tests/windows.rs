//! A scenario that exists only where MiniMax Code's send way does: away
//! from Windows the row offers no ability at all, so only Windows can say
//! what the row shows beside the idle way.
use super::*;

/// MiniMax Code's row shows the idle way alone: its send takes no queueing
/// (a busy session refuses one at its driver), so no turn-end ability is
/// offered beside it.
#[test]
fn minimax_codes_row_shows_the_idle_way_alone() {
    let record = [found("minimax-code", Kind::Desktop)];
    let here = Here {
        os: Os::Windows,
        record: &record,
        on: &|_| false,
        known: &|_| false,
        chosen: &|_| brand::Choice::Smart,
    };
    let rows = rows::rows(&here, &|_, _| true);
    let row = rows.iter().find(|row| row.id == "minimax-code").unwrap();
    assert!(row.here);
    let cans: Vec<_> = row.abilities.iter().map(|one| one.can).collect();
    assert_eq!(cans, [Can::Idle]);
    assert_eq!(row.abilities[0].receipt.means, Some(Means::Acp));
}
