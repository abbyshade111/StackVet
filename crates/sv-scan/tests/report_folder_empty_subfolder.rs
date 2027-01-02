//! A report folder with an empty folder in it is still `sv`'s own (backlog 0842). Other programs leave empty folders
//! where they run (the Claude Code app left `.claude/.cc-writes/` in one), and with it there the report's own pages were
//! read as the app's code, and what the rules had checked in part was no longer credited. An empty folder holds nothing
//! to hide; a folder holding a file or a link, at any depth and under any name, still makes the report the app's own.

use std::path::{Path, PathBuf};
use sv_scan::ecosystems::{REPORT_MARKER, is_sv_output, marker_refused};
use sv_scan::files::Listing;

fn scratch(name: &str) -> sv_frameworks::scratch::Scratch {
    let dir = sv_frameworks::scratch::Scratch::unmade(format!(
        "sv-empty-sub-{name}-{}",
        std::process::id()
    ));
    std::fs::remove_dir_all(&dir).ok();
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// An app with one file of its own and a marked report folder beside it holding `sv`'s own pages.
fn app_with_report(root: &Path) -> PathBuf {
    std::fs::write(root.join("app.py"), "print(1)\n").unwrap();
    let report = root.join("stackvet-report-mcp-904046d");
    std::fs::create_dir_all(&report).unwrap();
    std::fs::write(report.join(REPORT_MARKER), "sv\n").unwrap();
    std::fs::write(report.join("report.html"), "<html>\n").unwrap();
    std::fs::write(report.join("report.json"), "{}\n").unwrap();
    report
}

fn files(listing: &Listing) -> Vec<String> {
    listing.app_files().map(|e| e.relative.clone()).collect()
}

#[test]
fn an_empty_folder_left_in_a_report_folder_changes_nothing() {
    let root = scratch("empty");
    let report = app_with_report(&root);
    let before = files(&Listing::of(&root));
    assert_eq!(before, ["app.py"], "the setup: the report is sv's own");

    std::fs::create_dir_all(report.join(".claude").join(".cc-writes")).unwrap();
    std::fs::create_dir_all(report.join("empty")).unwrap();
    assert!(is_sv_output(&report));
    assert!(!marker_refused(&report));
    let listing = Listing::of(&root);
    assert_eq!(files(&listing), before);
    assert!(
        listing.refused_markers.is_empty(),
        "{:?}",
        listing.refused_markers
    );
    std::fs::remove_dir_all(&root).ok();
}

#[test]
fn a_file_at_any_depth_in_a_report_folder_makes_it_the_apps_own() {
    let root = scratch("file");
    let report = app_with_report(&root);
    let deep = report.join(".claude").join(".cc-writes");
    std::fs::create_dir_all(&deep).unwrap();
    std::fs::write(deep.join("notes.md"), "a note\n").unwrap();
    assert!(!is_sv_output(&report));
    assert!(marker_refused(&report));
    let listing = Listing::of(&root);
    assert_eq!(listing.refused_markers.len(), 1);
    let refused = &listing.refused_markers[0];
    assert_eq!(refused.folder, "stackvet-report-mcp-904046d");
    assert_eq!(refused.holds, ["`.claude/.cc-writes/notes.md`"]);
    assert!(
        files(&listing).contains(&"stackvet-report-mcp-904046d/report.html".to_owned()),
        "{:?}",
        files(&listing)
    );
    std::fs::remove_dir_all(&root).ok();
}

#[cfg(unix)]
#[test]
fn a_link_in_a_folder_in_a_report_folder_makes_it_the_apps_own() {
    let root = scratch("link");
    let report = app_with_report(&root);
    let sub = report.join("sub");
    std::fs::create_dir_all(&sub).unwrap();
    std::os::unix::fs::symlink(root.join("app.py"), sub.join("to-app")).unwrap();
    assert!(marker_refused(&report));
    // A link to a folder is a link too, never a folder that holds nothing.
    std::fs::remove_file(sub.join("to-app")).unwrap();
    std::os::unix::fs::symlink(&root, sub.join("to-root")).unwrap();
    assert!(marker_refused(&report));
    std::fs::remove_dir_all(&root).ok();
}
