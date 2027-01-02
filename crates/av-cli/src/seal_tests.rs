//! The seal on `av`'s report folders (backlog 0783), with a report key of the test's own.

use super::*;

struct Scratch {
    base: sv_frameworks::scratch::Scratch,
}

impl Scratch {
    fn new(test: &str) -> Scratch {
        let base = sv_frameworks::scratch::Scratch::unmade(format!(
            "av-seal-{test}-{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(base.join("keys")).unwrap();
        Scratch { base }
    }
    fn keys(&self) -> PathBuf {
        self.base.join("keys")
    }
    /// A report folder holding the three files, each with its own text, sealed under the test's key.
    fn sealed(&self, name: &str) -> PathBuf {
        let dir = self.base.join(name);
        std::fs::create_dir_all(&dir).unwrap();
        let written: Vec<(&str, Vec<u8>)> = FILES
            .iter()
            .map(|f| (*f, format!("av wrote {f}\n").into_bytes()))
            .collect();
        for (f, bytes) in &written {
            std::fs::write(dir.join(f), bytes).unwrap();
        }
        let refs: Vec<(&str, &[u8])> = written.iter().map(|(f, b)| (*f, b.as_slice())).collect();
        seal_with(&self.keys(), &dir, &refs).unwrap();
        assert!(
            dir.join(MARKER).is_file(),
            "the setup sealed the folder: its marker is there"
        );
        dir
    }
}

#[test]
fn a_folder_av_sealed_holds_until_one_of_its_files_changes() {
    let s = Scratch::new("holds");
    let dir = s.sealed("report");
    assert_eq!(verify_with(&s.keys(), &dir), Ok(Place::Here));
    for file in FILES {
        let path = dir.join(file);
        let was = std::fs::read(&path).unwrap();
        std::fs::write(&path, b"changed afterwards\n").unwrap();
        let why = verify_with(&s.keys(), &dir).unwrap_err().to_string();
        assert!(
            why.contains("seal") || why.contains("changed"),
            "{file}: {why}"
        );
        std::fs::write(&path, was).unwrap();
        assert_eq!(verify_with(&s.keys(), &dir), Ok(Place::Here), "{file}");
    }
}

#[test]
fn a_missing_file_an_added_file_and_no_marker_are_each_said() {
    let s = Scratch::new("missing");
    let dir = s.sealed("report");
    std::fs::write(dir.join("notes.txt"), b"mine\n").unwrap();
    let why = verify_with(&s.keys(), &dir).unwrap_err().to_string();
    assert!(
        why.contains("notes.txt") && why.contains("does not write"),
        "{why}"
    );
    std::fs::remove_file(dir.join("notes.txt")).unwrap();
    std::fs::remove_file(dir.join("report.md")).unwrap();
    let why = verify_with(&s.keys(), &dir).unwrap_err().to_string();
    assert!(why.contains("report.md is missing"), "{why}");
    let bare = s.base.join("bare");
    std::fs::create_dir_all(&bare).unwrap();
    let why = verify_with(&s.keys(), &bare).unwrap_err().to_string();
    assert!(why.contains(MARKER), "{why}");
}

#[test]
fn a_folder_moved_elsewhere_is_said_to_have_been_sealed_in_another() {
    let s = Scratch::new("moved");
    let dir = s.sealed("report");
    let moved = s.base.join("moved");
    std::fs::rename(&dir, &moved).unwrap();
    assert_eq!(verify_with(&s.keys(), &moved), Ok(Place::Elsewhere));
}

#[test]
fn another_key_and_another_tool_s_seal_do_not_hold_for_av_s_report() {
    let s = Scratch::new("other");
    let dir = s.sealed("report");
    // Another computer's key: one made in another folder.
    let elsewhere = s.base.join("other-keys");
    std::fs::create_dir_all(&elsewhere).unwrap();
    sv_check::seal::Key::load_or_make_named(&elsewhere, sv_check::seal::REPORT_KEY_FILE).unwrap();
    assert!(verify_with(&elsewhere, &dir).is_err());
    // The same files sealed under another tool's label, with av's marker's name, never hold as av's.
    let kind = Kind {
        tool: "cv",
        a_tool: "a cv",
        label: "cv-check-report-folder",
        files: &FILES,
    };
    let written: Vec<(&str, Vec<u8>)> = FILES
        .iter()
        .map(|f| (*f, std::fs::read(dir.join(f)).unwrap()))
        .collect();
    let refs: Vec<(&str, &[u8])> = written.iter().map(|(f, b)| (*f, b.as_slice())).collect();
    let (marker, _) =
        shared::marker_for(&kind, &s.keys(), &dir, "Another tool's report.\n", &refs).unwrap();
    std::fs::write(dir.join(MARKER), marker).unwrap();
    assert!(verify_with(&s.keys(), &dir).is_err());
}

#[test]
fn a_folder_with_no_report_key_here_is_said_to_be_from_another_computer() {
    let s = Scratch::new("nokey");
    let dir = s.sealed("report");
    let empty = s.base.join("empty-keys");
    std::fs::create_dir_all(&empty).unwrap();
    let why = verify_with(&empty, &dir).unwrap_err().to_string();
    assert!(why.contains("another computer"), "{why}");
}
