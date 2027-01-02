//! What a report folder holds that `sv` does not write there is named, whatever it is (backlog 0842, part 2), by the
//! same reading that decides whether the folder is `sv`'s own.

use std::path::{Path, PathBuf};
use sv_scan::ecosystems::{REPORT_MARKER, ReadAsTheApp, is_sv_output, marker_refused, refused_for};

fn report(name: &str) -> (sv_frameworks::scratch::Scratch, PathBuf) {
    let root = sv_frameworks::scratch::Scratch::unmade(format!(
        "sv-named-entries-{name}-{}",
        std::process::id()
    ));
    std::fs::remove_dir_all(&root).ok();
    let report = root.join("out");
    std::fs::create_dir_all(&report).unwrap();
    std::fs::write(report.join(REPORT_MARKER), "sv\n").unwrap();
    std::fs::write(report.join("Report.HTML"), "<html>\n").unwrap();
    assert_eq!(refused_for(&report), None, "the setup: sv's own");
    (root, report)
}

fn write(path: &Path) {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, "x\n").unwrap();
}

#[test]
fn each_thing_sv_does_not_write_is_named_in_order_and_nothing_else_is() {
    let (root, report) = report("order");
    write(&report.join("zebra.py"));
    write(&report.join("admin.py"));
    std::fs::create_dir_all(report.join("empty/inside")).unwrap();
    // A folder is named by the first file in it, past the empty ones beside it.
    std::fs::create_dir_all(report.join("kept/a-empty")).unwrap();
    write(&report.join("kept/notes/later.md"));
    write(&report.join("kept/notes/first.md"));
    // A folder under a name sv writes is not the file sv writes.
    write(&report.join("report.json/code.py"));
    let found = refused_for(&report).expect("read as the app's");
    assert_eq!(
        found,
        [
            "`admin.py`",
            "`kept/notes/first.md`",
            "`report.json/code.py`",
            "`zebra.py`"
        ]
    );
    assert!(marker_refused(&report) && !is_sv_output(&report));
    std::fs::remove_dir_all(&root).ok();
}

#[cfg(unix)]
#[test]
fn a_link_is_named_as_one_even_under_a_name_sv_writes() {
    let (root, report) = report("link");
    std::os::unix::fs::symlink("/etc/hosts", report.join("report.md")).unwrap();
    std::fs::create_dir_all(report.join("sub")).unwrap();
    std::os::unix::fs::symlink("/etc", report.join("sub/etc")).unwrap();
    assert_eq!(
        refused_for(&report).unwrap(),
        ["`report.md` (a link)", "`sub/etc` (a link)"]
    );
    std::fs::remove_dir_all(&root).ok();
}

#[test]
fn a_folder_nested_past_what_sv_looks_through_is_named_and_not_taken_for_empty() {
    let (root, report) = report("deep");
    let mut deep = report.clone();
    for _ in 0..20 {
        deep = deep.join("d");
    }
    std::fs::create_dir_all(&deep).unwrap();
    let found = refused_for(&report).expect("not taken for empty");
    assert_eq!(found.len(), 1, "{found:?}");
    assert!(
        found[0].starts_with("`d/d/")
            && found[0].ends_with("/` (a folder sv could not look through)"),
        "{found:?}"
    );
    std::fs::remove_dir_all(&root).ok();
}

#[test]
fn a_folder_that_never_claimed_to_be_a_report_is_not_one() {
    let (root, _) = report("plain");
    write(&root.join("code/app.py"));
    assert_eq!(refused_for(&root.join("code")), None);
    std::fs::remove_dir_all(&root).ok();
}

#[test]
fn three_are_said_and_then_how_many_more() {
    let said = |names: &[&str]| {
        ReadAsTheApp {
            folder: "out".to_owned(),
            holds: names.iter().map(|n| (*n).to_owned()).collect(),
        }
        .said()
    };
    assert_eq!(said(&["a"]), "a");
    assert_eq!(said(&["a", "b"]), "a and b");
    assert_eq!(said(&["a", "b", "c"]), "a, b, and c");
    assert_eq!(said(&["a", "b", "c", "d", "e"]), "a, b, c, and 2 more");
    assert_eq!(said(&[]), "what sv could not look through");
}
