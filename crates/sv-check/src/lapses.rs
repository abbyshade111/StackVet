//! When what a person signed stops counting by the calendar (ADR-180, backlog 0998).
//!
//! Three kinds do: an accepted risk, and a false alarm about something with no line of code (`crate::review`); a check by
//! hand (`crate::hand`); and a confirmation of what the AI coding tool said (`crate::confirm`). Each is judged there by the
//! last day given here, and the report, its OSCAL export, and `sv review` read the same one, so a warning can never name a
//! day other than the day the entry ends.

use crate::advisories::Day;

/// How long before its last day an entry is said to be about to lapse.
pub const SOON_DAYS: u32 = 30;

/// The last day a finding's verdict given on `on` counts, for a finding of `rule_id` at `line`; `None` for one that ends
/// when the flagged line changes, not by the calendar.
///
/// A verdict on one of ConfigVet's rules (`cv.`) always ends by the calendar as well (backlog 0903): such a finding often
/// rests on lines other than the one it names, as a setting a whole service leaves out does, so that line staying as it
/// was does not show that the reason still holds.
pub fn of_a_verdict(verdict: &str, rule_id: &str, line: usize, on: Day) -> Option<Day> {
    (verdict == crate::review::ACCEPTED_RISK
        || is_configvets(rule_id)
        || !crate::finding::on_a_line(rule_id, line))
    .then(|| on.plus(crate::review::CURRENT_FOR_DAYS))
}

/// Whether `rule_id` is one of ConfigVet's own rules, which `cv` reports and `sv` does not.
pub fn is_configvets(rule_id: &str) -> bool {
    rule_id.starts_with("cv.")
}

/// The last day a check made by hand on `on` counts.
pub fn of_a_check(on: Day) -> Day {
    on.plus(crate::hand::CURRENT_FOR_DAYS)
}

/// The last day a confirmation given on `on` counts. One of a check the AI coding tool made, on `checked`, ends with that
/// check when that is sooner: with the check gone there is nothing left to confirm.
pub fn of_a_confirmation(on: Day, checked: Option<Day>) -> Day {
    let own = on.plus(crate::confirm::CURRENT_FOR_DAYS);
    checked.map_or(own, |c| own.min(of_a_check(c)))
}

/// Whether an entry whose last day is `last` has stopped counting. On the last day itself it still counts.
pub fn lapsed(last: Day, today: Day) -> bool {
    last < today
}

/// Whether an entry that counts today has [`SOON_DAYS`] days or fewer left.
pub fn soon(last: Day, today: Day) -> bool {
    !lapsed(last, today) && last <= today.plus(SOON_DAYS)
}

#[cfg(test)]
#[path = "lapses_tests.rs"]
mod tests;
