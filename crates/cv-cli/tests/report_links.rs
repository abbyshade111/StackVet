//! `cv check` never writes through a link (23 December 2026). Its default report folder, `cv-report`, is inside the
//! folder it checks, so whoever wrote that folder can ship `cv-report/security.md` as a link to a file of the
//! owner's, or `cv-report` itself as a link to a folder of theirs. Reproduced that day: the file the link named held
//! the report's text afterwards. Each file is now written beside its name and renamed over it, and a report folder
//! that is a link is refused (`sv_check::report_seal`, as `sv` has written its own since ADR-041).
#![cfg(unix)]

use std::path::Path;

fn scratch(test: &str) -> sv_frameworks::scratch::Scratch {
    let root = sv_frameworks::scratch::Scratch::unmade(format!(
        "cv-report-links-{test}-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(root.join("app")).unwrap();
    std::fs::create_dir_all(root.join("home")).unwrap();
    std::fs::write(root.join("app/Dockerfile"), "FROM alpine:3.20\nUSER 1000\n").unwrap();
    root
}

/// `cv check <root>/app`, writing where it writes when nobody says: `<root>/app/cv-report`.
fn check(root: &Path) -> std::process::Output {
    sv_frameworks::test_home::command(env!("CARGO_BIN_EXE_cv"))
        .arg("check")
        .arg(root.join("app"))
        .arg("--no-tools")
        .env("HOME", root.join("home"))
        .env_remove("XDG_CONFIG_HOME")
        .output()
        .unwrap()
}

#[test]
fn a_link_shipped_at_a_report_file_s_name_is_replaced_and_what_it_names_is_left_alone() {
    let root = scratch("file");
    let precious = root.join("precious.txt");
    std::fs::write(&precious, "keep me\n").unwrap();
    let report = root.join("app/cv-report");
    std::fs::create_dir_all(&report).unwrap();
    for name in ["security.md", "report.json", ".configvet-report"] {
        std::os::unix::fs::symlink(&precious, report.join(name)).unwrap();
    }
    // The setup: each name does lead to the file outside.
    assert_eq!(
        std::fs::read_to_string(report.join("security.md")).unwrap(),
        "keep me\n"
    );

    let ran = check(&root);
    assert!(
        ran.status.success(),
        "{}",
        String::from_utf8_lossy(&ran.stderr)
    );
    assert_eq!(
        std::fs::read_to_string(&precious).unwrap(),
        "keep me\n",
        "cv wrote its report through a link to a file outside the folder"
    );
    for name in ["security.md", "report.json", ".configvet-report"] {
        let meta = std::fs::symlink_metadata(report.join(name)).unwrap();
        assert!(
            meta.is_file() && !meta.file_type().is_symlink(),
            "{name} is still a link"
        );
    }
    assert!(
        std::fs::read_to_string(report.join("security.md"))
            .unwrap()
            .contains("what the checks found"),
        "the page was not written"
    );
    // Nothing part-written is left, and the report still verifies.
    let left: Vec<String> = std::fs::read_dir(&report)
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .filter(|n| n.contains(".sv-"))
        .collect();
    assert!(left.is_empty(), "{left:?}");
    let verified = sv_frameworks::test_home::command(env!("CARGO_BIN_EXE_cv"))
        .arg("verify")
        .arg(&report)
        .env("HOME", root.join("home"))
        .env_remove("XDG_CONFIG_HOME")
        .output()
        .unwrap();
    assert!(
        verified.status.success(),
        "{}",
        String::from_utf8_lossy(&verified.stdout)
    );
}

#[test]
fn a_report_folder_that_is_a_link_is_refused_and_nothing_is_written_through_it() {
    let root = scratch("folder");
    let theirs = root.join("theirs");
    std::fs::create_dir_all(&theirs).unwrap();
    std::os::unix::fs::symlink(&theirs, root.join("app/cv-report")).unwrap();

    let ran = check(&root);
    let said = format!(
        "{}{}",
        String::from_utf8_lossy(&ran.stdout),
        String::from_utf8_lossy(&ran.stderr)
    );
    assert!(!ran.status.success(), "{said}");
    assert!(said.contains("is a link"), "{said}");
    let written: Vec<_> = std::fs::read_dir(&theirs).unwrap().collect();
    assert!(
        written.is_empty(),
        "files were written through the link: {written:?}"
    );
}

#[test]
fn a_file_left_part_written_by_a_stopped_run_does_not_make_the_folder_somebody_else_s() {
    let root = scratch("staging");
    let report = root.join("app/cv-report");
    assert!(check(&root).status.success());
    std::fs::write(report.join(".report.json.sv-4321"), "{").unwrap();

    let ran = check(&root);
    assert!(
        ran.status.success(),
        "{}",
        String::from_utf8_lossy(&ran.stderr)
    );
    assert!(!report.join(".report.json.sv-4321").exists());
    // And a file that is not cv's still is somebody else's.
    std::fs::write(report.join("notes.txt"), "mine\n").unwrap();
    let ran = check(&root);
    assert!(!ran.status.success());
    assert_eq!(
        std::fs::read_to_string(report.join("notes.txt")).unwrap(),
        "mine\n"
    );
}
