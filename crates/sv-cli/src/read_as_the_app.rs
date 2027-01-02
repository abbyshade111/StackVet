//! What the report says when a folder that looks like a report of `sv`'s was read as the app's own code (backlog 0842).
//! It is right to read it, since a marker put beside code must not hide the code. But a report's own pages are then
//! read as the app's, one of them in a language no rule reads, and the rules can no longer say what they checked. In
//! the build this was found in, four requirements lost their credit that way, and nothing in the report said why.

use sv_frameworks::names::OLD_REPORT_MARKER;
use sv_scan::ecosystems::{REPORT_MARKER, ReadAsTheApp};

/// The gap that names each such folder and what is in it; `None` when there is none.
pub(crate) fn gap(refused: &[ReadAsTheApp]) -> Option<sv_report::Gap> {
    if refused.is_empty() {
        return None;
    }
    let one = refused.len() == 1;
    let mut shown: Vec<String> = refused
        .iter()
        .take(5)
        .map(|r| format!("`{}/` holds {}", r.folder, r.said()))
        .collect();
    if refused.len() > 5 {
        shown.push(format!("and {} more", refused.len() - 5));
    }
    Some(sv_report::Gap {
        what: format!(
            "{} that {} like a report of sv's, read as the app's own code",
            if one {
                "a folder".to_owned()
            } else {
                format!("{} folders", refused.len())
            },
            if one { "looks" } else { "look" }
        ),
        why: format!(
            "sv leaves its own report out of what it reads only while the folder holds nothing else, so that code \
             cannot be hidden behind a report's name. {}, which this sv does not write in a report. So everything \
             there was read as the app's: a report's own pages can hold back what the rules could say they checked, \
             and make findings that are not about the app. If it is a report, move what sv did not write out of it \
             and check again. If it is the app's own code, rename the folder if it is named as sv's report is, and \
             take sv's marker (`{REPORT_MARKER}`, or `{OLD_REPORT_MARKER}` from before its name changed) out of it if it \
             holds one.",
            shown.join("; ")
        ),
        reason: sv_report::GapReason::Partial,
        requirements: Vec::new(),
        kind: None,
        paths: refused.iter().map(|r| r.folder.clone()).collect(),
    })
}
