//! What a check of the running app saw the app do that stackvet.toml says it does not (backlog 0963; ADR-015,
//! Later, 27 December 2026).
//!
//! Which requirements apply is decided from stackvet.toml and the code before the app is started. A run can show
//! an answer there to be wrong, and the one list here says which finding shows which answer wrong, so that the
//! report can decide again (`sv_manifest::resolve_after_run`) and the requirements the answer set aside apply
//! again. It only ever adds requirements: nothing here bears a requirement out, and nothing takes one away.
//!
//! A finding belongs here only when the check behind it saw the app do the thing, having first shown its own
//! setup worked. One that only could not tell is no entry.

use crate::Finding;
use sv_frameworks::Condition;

/// Each finding of the run that shows an answer wrong, by its rule, with the answer.
///
/// - A cookie the app set opened a private page with no header from the proxy: the app keeps a session of its
///   own, which an app that names a proxy's header says it does not (ADR-171, point 6).
pub const SHOWN: &[(&str, Condition)] =
    &[(crate::signed_in::KEEPS_A_SESSION_RULE, Condition::Sessions)];

/// What `findings` show the app to do, each with the finding that shows it: the first, where several do.
pub fn shown(findings: &[Finding]) -> Vec<(Condition, &Finding)> {
    let mut shown: Vec<(Condition, &Finding)> = Vec::new();
    for finding in findings {
        for (rule, condition) in SHOWN {
            if finding.rule_id == *rule && shown.iter().all(|(seen, _)| seen != condition) {
                shown.push((*condition, finding));
            }
        }
    }
    shown
}
