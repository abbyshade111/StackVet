//! Tests for lines of `seal.rs` that could be wrong without a test going red (ADR-170, backlog 0979).

use super::*;

/// A folder of the test's own, with a report's three files as they would be written.
fn scratch(name: &str) -> sv_frameworks::scratch::Scratch {
    let dir = sv_frameworks::scratch::Scratch::unmade(format!(
        "av-seal-lines-{name}-{}",
        std::process::id()
    ));
    std::fs::remove_dir_all(&dir).ok();
    std::fs::create_dir_all(dir.join("report")).unwrap();
    dir
}

const WRITTEN: [(&str, &[u8]); 3] = [
    ("report.json", b"{}"),
    ("report.sarif", b"{}"),
    ("report.md", b"words"),
];

#[test]
fn the_report_key_is_kept_in_this_computers_folder_for_keys() {
    assert_eq!(keys().ok(), sv_check::seal::Key::folder());
}

#[test]
fn a_report_sealed_again_replaces_its_own_marker() {
    let dir = scratch("again");
    let (keys, out) = (dir.join("keys"), dir.join("report"));
    seal_with(&keys, &out, &WRITTEN).unwrap();
    assert!(out.join(MARKER).is_file());
    seal_with(&keys, &out, &WRITTEN).unwrap();
}

#[test]
fn a_folder_where_the_marker_goes_is_refused_and_said() {
    let dir = scratch("folder");
    let out = dir.join("report");
    std::fs::create_dir(out.join(MARKER)).unwrap();
    let why = seal_with(&dir.join("keys"), &out, &WRITTEN).unwrap_err();
    assert!(why.contains("is a link or a folder"), "{why}");
}

#[cfg(unix)]
#[test]
fn a_link_where_the_marker_goes_is_refused_and_what_it_names_is_left_alone() {
    let dir = scratch("link");
    let (out, theirs) = (dir.join("report"), dir.join("theirs"));
    std::fs::write(&theirs, "a person's own file").unwrap();
    std::os::unix::fs::symlink(&theirs, out.join(MARKER)).unwrap();
    let why = seal_with(&dir.join("keys"), &out, &WRITTEN).unwrap_err();
    assert!(why.contains("is a link or a folder"), "{why}");
    assert_eq!(
        std::fs::read_to_string(&theirs).unwrap(),
        "a person's own file"
    );
}
