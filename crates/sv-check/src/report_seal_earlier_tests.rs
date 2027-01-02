//! An earlier report put back over a newer one is told from the newest (the review of 23 December 2026). A seal says a
//! report is the tool's and unchanged, and said the same of last week's report copied back over today's.

use super::*;

const KIND: Kind = Kind {
    tool: "tv",
    a_tool: "a tv",
    label: "tv-report-v1",
    files: &["report.json"],
};

const MARKER: &str = ".tv-report";

/// Writes a report of `bytes` in `dir` and seals it, as a tool does: the file, then the marker.
fn sealed(keys: &Path, dir: &Path, bytes: &[u8]) -> String {
    std::fs::write(dir.join("report.json"), bytes).unwrap();
    let (marker, _) =
        marker_for(&KIND, keys, dir, "A report.\n", &[("report.json", bytes)]).unwrap();
    std::fs::write(dir.join(MARKER), &marker).unwrap();
    marker
}

fn place(keys: &Path, dir: &Path) -> Result<Place, NotShown> {
    check(&KIND, keys, dir, &dir.join(MARKER), &|name| {
        format!("{name} is missing")
    })
    .map(|(_, place, _)| place)
}

fn folders(name: &str) -> (crate::test_support::Scratch, PathBuf, PathBuf) {
    let base = crate::test_support::scratch(name);
    let (keys, dir) = (base.join("keys"), base.join("report"));
    std::fs::create_dir_all(&keys).unwrap();
    std::fs::create_dir_all(&dir).unwrap();
    (base, keys, dir)
}

#[test]
fn an_earlier_report_put_back_over_a_newer_one_is_said_to_be_earlier() {
    let (_base, keys, dir) = folders("earlier");
    let first = sealed(&keys, &dir, b"{\"findings\":0}\n");
    assert_eq!(place(&keys, &dir), Ok(Place::Here));
    let second = sealed(&keys, &dir, b"{\"findings\":3}\n");
    assert_ne!(
        first, second,
        "the setup: the two reports are sealed differently"
    );
    assert_eq!(
        place(&keys, &dir),
        Ok(Place::Here),
        "the newest is the folder's"
    );

    // The first report, file and marker, put back as they were.
    std::fs::write(dir.join("report.json"), b"{\"findings\":0}\n").unwrap();
    std::fs::write(dir.join(MARKER), &first).unwrap();
    assert_eq!(place(&keys, &dir), Ok(Place::Earlier));

    // The same report written again is the newest again.
    sealed(&keys, &dir, b"{\"findings\":0}\n");
    assert_eq!(place(&keys, &dir), Ok(Place::Here));
}

#[test]
fn each_folder_and_each_tool_has_a_newest_of_its_own() {
    let (base, keys, dir) = folders("own");
    let other = base.join("other");
    std::fs::create_dir_all(&other).unwrap();
    sealed(&keys, &dir, b"one\n");
    sealed(&keys, &other, b"two\n");
    assert_eq!(place(&keys, &dir), Ok(Place::Here));
    assert_eq!(place(&keys, &other), Ok(Place::Here));

    // Another tool's report sealed in the same folder is not this tool's newer one.
    let theirs = Kind {
        label: "uv-report-v1",
        ..KIND
    };
    marker_for(
        &theirs,
        &keys,
        &dir,
        "A report.",
        &[("report.json", b"three\n")],
    )
    .unwrap();
    assert_eq!(place(&keys, &dir), Ok(Place::Here));
}

#[test]
fn a_report_sealed_before_the_newest_was_kept_reads_as_it_did_and_a_changed_one_still_fails() {
    let (_base, keys, dir) = folders("before");
    sealed(&keys, &dir, b"one\n");
    // As a report sealed before 23 December 2026 has it: nothing kept beside the key.
    std::fs::remove_dir_all(keys.join(NEWEST_FOLDER)).unwrap();
    assert_eq!(place(&keys, &dir), Ok(Place::Here));

    // A changed file fails as it did, whatever is kept.
    sealed(&keys, &dir, b"two\n");
    std::fs::write(dir.join("report.json"), b"changed\n").unwrap();
    assert!(place(&keys, &dir).is_err());
}

#[cfg(unix)]
#[test]
fn what_is_kept_beside_the_key_is_the_owners_alone() {
    use std::os::unix::fs::PermissionsExt;
    let (_base, keys, dir) = folders("private");
    sealed(&keys, &dir, b"one\n");
    let kept = keys.join(NEWEST_FOLDER);
    assert_eq!(
        std::fs::metadata(&kept).unwrap().permissions().mode() & 0o777,
        0o700
    );
    let files: Vec<_> = std::fs::read_dir(&kept).unwrap().flatten().collect();
    assert_eq!(files.len(), 1, "one folder, one tool: one file");
    assert_eq!(
        files[0].metadata().unwrap().permissions().mode() & 0o777,
        0o600
    );
}

#[test]
fn only_this_computer_s_own_key_makes_it_could_not_look() {
    // Backlog 0923. The report holds throughout; only what is where the key belongs changes.
    let base = sv_frameworks::scratch::Scratch::new("sv-seal-could-not-look");
    let (keys, dir) = (base.join("keys"), base.join("report"));
    std::fs::create_dir_all(&dir).unwrap();
    sealed(&keys, &dir, b"{}");
    assert_eq!(place(&keys, &dir), Ok(Place::Here), "the setup");
    let key = keys.join(REPORT_KEY_FILE);
    let kept = std::fs::read(&key).unwrap();

    std::fs::write(&key, "not a key\n").unwrap();
    assert!(matches!(place(&keys, &dir), Err(NotShown::CouldNotLook(_))));
    std::fs::remove_file(&key).unwrap();
    std::fs::create_dir(&key).unwrap();
    assert!(matches!(place(&keys, &dir), Err(NotShown::CouldNotLook(_))));
    std::fs::remove_dir(&key).unwrap();

    // No key at all: this computer has sealed nothing, so it did not write this. Looked at, and not shown.
    assert!(matches!(place(&keys, &dir), Err(NotShown::Looked(_))));
    // And with the key back, a changed file, a marker with no seal, and no marker are the report's own.
    std::fs::write(&key, kept).unwrap();
    assert_eq!(
        place(&keys, &dir),
        Ok(Place::Here),
        "the setup: the key is back"
    );
    std::fs::write(dir.join("report.json"), b"{ }").unwrap();
    assert!(matches!(place(&keys, &dir), Err(NotShown::Looked(_))));
    std::fs::write(dir.join(MARKER), "A report.\n").unwrap();
    assert!(matches!(place(&keys, &dir), Err(NotShown::Looked(_))));
    std::fs::remove_file(dir.join(MARKER)).unwrap();
    assert!(matches!(place(&keys, &dir), Err(NotShown::Looked(_))));
}
