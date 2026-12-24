//! The `email-code` entry is found in a manifest that still has its older name (the review of 23 December 2026). Only
//! `stackvet.toml` was looked for, so an app set up before the rename lost the finding without a word.

use super::*;
use sv_frameworks::names::{MANIFEST, OLD_MANIFEST};

/// A manifest with an `email-code` entry, as the test beside this one writes it.
fn with_email_code() -> String {
    format!(
        "{USERS}email-code = {{ request = {{ path = \"/login/code\", form = {{ email = \"{{user}}\" }} }}, use = {{ path = \"/login/verify\", form = {{ code = \"{{code}}\" }} }} }}\n"
    )
}

fn found(dir: &std::path::Path) -> Vec<(String, usize)> {
    crate::config::check_dir(dir)
        .findings
        .iter()
        .filter(|f| f.rule_id == EMAIL_CODE_DECLARED)
        .map(|f| (f.location.file.clone(), f.location.line))
        .collect()
}

#[test]
fn an_entry_in_a_manifest_with_the_older_name_is_reported_at_that_file() {
    let base = crate::test_support::scratch("old-name");
    let (new, old) = (base.join("new"), base.join("old"));
    for (dir, name) in [(&new, MANIFEST), (&old, OLD_MANIFEST)] {
        std::fs::create_dir_all(dir).unwrap();
        std::fs::write(dir.join(name), with_email_code()).unwrap();
    }
    // The setup: the same text under the newer name is found, so the entry is one the reader takes.
    let under_new = found(&new);
    assert_eq!(under_new.len(), 1, "the setup: {under_new:?}");
    assert_eq!(under_new[0].0, MANIFEST);

    let under_old = found(&old);
    assert_eq!(under_old, [(OLD_MANIFEST.to_owned(), under_new[0].1)]);
}

#[test]
fn a_folder_with_both_names_is_two_answers_and_reports_nothing_here() {
    // `sv` refuses such a folder before any check runs; this reader takes neither file's word.
    let base = crate::test_support::scratch("both-names");
    for name in [MANIFEST, OLD_MANIFEST] {
        std::fs::write(base.join(name), with_email_code()).unwrap();
    }
    assert_eq!(email_code_declared(&base), None);
}
