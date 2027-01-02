//! The seal on `cv`'s report folders (backlog 0735), with a report key of the test's own.

use super::*;

struct Scratch {
    base: sv_frameworks::scratch::Scratch,
}

impl Scratch {
    fn new(test: &str) -> Scratch {
        let base = sv_frameworks::scratch::Scratch::unmade(format!(
            "cv-seal-{test}-{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(base.join("keys")).unwrap();
        Scratch { base }
    }
    fn keys(&self) -> PathBuf {
        self.base.join("keys")
    }
    /// A report folder holding `files`, each written with its own text, and sealed as `report`.
    fn sealed(&self, name: &str, report: Report, files: &[&str]) -> PathBuf {
        let dir = self.base.join(name);
        std::fs::create_dir_all(&dir).unwrap();
        let written: Vec<(&str, Vec<u8>)> = files
            .iter()
            .map(|f| (*f, format!("cv wrote {f}\n").into_bytes()))
            .collect();
        for (f, bytes) in &written {
            std::fs::write(dir.join(f), bytes).unwrap();
        }
        let refs: Vec<(&str, &[u8])> = written.iter().map(|(f, b)| (*f, b.as_slice())).collect();
        seal_with(&self.keys(), report, &dir, &refs).expect("sealed");
        dir
    }
}

#[test]
fn a_report_cv_sealed_holds_in_its_own_folder() {
    let s = Scratch::new("holds");
    let check = s.sealed("check", Report::Check, &CHECK_FILES);
    assert_eq!(
        verify_with(&s.keys(), &check),
        Ok((Report::Check, Place::Here))
    );
    let live = s.sealed("live", Report::Live, &LIVE_FILES);
    assert_eq!(
        verify_with(&s.keys(), &live),
        Ok((Report::Live, Place::Here))
    );
    let marker = std::fs::read_to_string(check.join(MARKER)).unwrap();
    assert!(
        marker.starts_with("This folder is a report cv (ConfigVet) wrote."),
        "{marker}"
    );
    assert!(marker.contains("\nseal: v1:"), "{marker}");
}

#[test]
fn a_file_changed_after_sealing_is_refused() {
    let s = Scratch::new("changed");
    for file in CHECK_FILES {
        let dir = s.sealed(file, Report::Check, &CHECK_FILES);
        std::fs::write(dir.join(file), "changed since\n").unwrap();
        let why = verify_with(&s.keys(), &dir).expect_err(file).to_string();
        assert!(!why.is_empty(), "{file}");
    }
}

#[test]
fn a_seal_is_made_from_the_bytes_written_not_the_files_read_back() {
    let s = Scratch::new("bytes");
    let dir = s.base.join("r");
    std::fs::create_dir_all(&dir).unwrap();
    for f in CHECK_FILES {
        std::fs::write(dir.join(f), "changed before sealing\n").unwrap();
    }
    let written: Vec<(&str, &[u8])> = CHECK_FILES
        .iter()
        .map(|f| (*f, &b"cv wrote this"[..]))
        .collect();
    seal_with(&s.keys(), Report::Check, &dir, &written).unwrap();
    assert!(
        verify_with(&s.keys(), &dir).is_err(),
        "files changed before sealing were sealed as cv's"
    );
}

#[test]
fn a_folder_holding_anything_else_is_refused() {
    let s = Scratch::new("other");
    let dir = s.sealed("check", Report::Check, &CHECK_FILES);
    std::fs::write(dir.join("notes.txt"), "mine\n").unwrap();
    let why = verify_with(&s.keys(), &dir).unwrap_err().to_string();
    assert!(why.contains("notes.txt"), "{why}");
}

#[test]
fn one_kind_of_report_s_seal_never_holds_for_the_other() {
    let s = Scratch::new("kinds");
    // A check report with its SARIF taken away reads as a live report, under the live label, and fails.
    let check = s.sealed("check", Report::Check, &CHECK_FILES);
    std::fs::remove_file(check.join("report.sarif")).unwrap();
    assert!(verify_with(&s.keys(), &check).is_err());
    // A live report given a SARIF file reads as a check report, and fails.
    let live = s.sealed("live", Report::Live, &LIVE_FILES);
    std::fs::write(live.join("report.sarif"), "{}\n").unwrap();
    assert!(verify_with(&s.keys(), &live).is_err());
}

#[test]
fn a_copy_in_another_folder_still_holds_and_says_it_was_moved() {
    let s = Scratch::new("moved");
    let dir = s.sealed("check", Report::Check, &CHECK_FILES);
    let copy = s.base.join("copy");
    std::fs::create_dir_all(&copy).unwrap();
    for f in CHECK_FILES.iter().chain([MARKER].iter()) {
        std::fs::copy(dir.join(f), copy.join(f)).unwrap();
    }
    assert_eq!(
        verify_with(&s.keys(), &copy),
        Ok((Report::Check, Place::Elsewhere))
    );
}

#[test]
fn without_this_computer_s_key_nothing_is_shown() {
    let s = Scratch::new("nokey");
    let dir = s.sealed("check", Report::Check, &CHECK_FILES);
    let elsewhere = s.base.join("other-keys");
    std::fs::create_dir_all(&elsewhere).unwrap();
    let why = verify_with(&elsewhere, &dir).unwrap_err().to_string();
    assert!(why.contains("no report key"), "{why}");
    let unmarked = s.base.join("unmarked");
    std::fs::create_dir_all(&unmarked).unwrap();
    assert!(
        verify_with(&s.keys(), &unmarked)
            .unwrap_err()
            .to_string()
            .contains(MARKER)
    );
}
