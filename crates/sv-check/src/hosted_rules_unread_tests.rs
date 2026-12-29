//! Backlog 0876: a rules file or a migration that is there and could not be read is said, under the check that
//! reads it, and no table is called unprotected while a migration is unread. Until 25 December 2026 the file was
//! passed over, so a table protected in a large migration was reported as open to everyone.

use super::*;
use crate::test_support::{past_the_whole_read, scratch};

const TABLE: &str = "create table public.notes (\n  id uuid primary key,\n  body text\n);\n";
const PROTECTED: &str = "alter table public.notes enable row level security;\n";
const FIRST: &str = "supabase/migrations/1_notes.sql";
const SECOND: &str = "supabase/migrations/2_protect.sql";

pub(super) fn report_of(files: &[(&str, &str)]) -> ConfigReport {
    let dir = scratch("");
    for (name, text) in files {
        let path = dir.join(name);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }
    let mut report = ConfigReport::default();
    check(&Listing::of(&dir), &mut report);
    report
}

pub(super) fn found(report: &ConfigReport) -> Vec<&str> {
    report.findings.iter().map(|f| f.rule_id.as_str()).collect()
}

#[test]
fn a_migration_not_read_is_named_and_no_table_is_called_unprotected() {
    // The setup: read whole, the second file protects the first's table, and the first alone is a finding.
    let whole = report_of(&[(FIRST, TABLE), (SECOND, PROTECTED)]);
    assert!(found(&whole).is_empty(), "{:#?}", whole.findings);
    assert!(whole.not_assessed.is_empty(), "{:?}", whole.not_assessed);
    assert_eq!(found(&report_of(&[(FIRST, TABLE)])), [TABLE_WITHOUT_RLS]);

    let large = past_the_whole_read(PROTECTED, "-- a row of seed data\n");
    let report = report_of(&[(FIRST, TABLE), (SECOND, &large)]);
    assert!(found(&report).is_empty(), "{:#?}", report.findings);
    assert!(report.passed.is_empty(), "these checks never credit");
    let [(id, why)] = report.not_assessed.as_slice() else {
        panic!("one line: {:?}", report.not_assessed);
    };
    assert_eq!(id, TABLE_WITHOUT_RLS);
    assert!(
        why.contains("`supabase/migrations/2_protect.sql` (larger than 2 MB)")
            && why.contains("row-level security"),
        "{why}"
    );
}

#[test]
fn what_a_migration_that_was_read_shows_is_still_reported_beside_one_that_was_not() {
    let open = "create table notes (id int);\nalter table notes enable row level security;\n\
                create policy \"edit\" on notes for update to anon using (true);\n";
    assert_eq!(found(&report_of(&[(FIRST, open)])), [POLICY_ALLOWS_ALL]);

    let large = past_the_whole_read("", "-- a row of seed data\n");
    let report = report_of(&[(FIRST, open), (SECOND, &large)]);
    assert_eq!(found(&report), [POLICY_ALLOWS_ALL]);
    assert_eq!(report.not_assessed.len(), 1, "{:?}", report.not_assessed);
}

#[test]
fn a_rules_file_not_read_is_named_under_the_firebase_check() {
    let large = past_the_whole_read("rules_version = '2';\n", "// a comment\n");
    let report = report_of(&[("firestore.rules", &large)]);
    assert!(found(&report).is_empty());
    let [(id, why)] = report.not_assessed.as_slice() else {
        panic!("one line: {:?}", report.not_assessed);
    };
    assert_eq!(id, FIREBASE_OPEN);
    assert!(
        why.contains("`firestore.rules` (larger than 2 MB)"),
        "{why}"
    );
}

#[test]
fn a_large_file_these_checks_do_not_read_is_not_mentioned() {
    let large = past_the_whole_read("", "-- a row\n");
    let report = report_of(&[
        (FIRST, TABLE),
        ("data/seed.sql", &large),
        ("catalog.json", &large),
    ]);
    assert_eq!(found(&report), [TABLE_WITHOUT_RLS]);
    assert!(report.not_assessed.is_empty(), "{:?}", report.not_assessed);
}
