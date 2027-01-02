//! Tests for lines of `report_seal.rs` that could be wrong without a test here going red, found by the weekly run of
//! changed lines (ADR-170, backlog 0978): what writes a report folder, and what checks its seal.

use super::*;
use sv_frameworks::scratch::Scratch;

const KIND: Kind = Kind {
    tool: "sv",
    a_tool: "an sv",
    label: "seal-lines-tests",
    files: &["report.json", "report.md"],
};
const OURS: &[&str] = &["report.json", "report.md", "marker"];

fn scratch(name: &str) -> Scratch {
    let dir = Scratch::unmade(format!(
        "sv-report-seal-lines-{name}-{}",
        std::process::id()
    ));
    std::fs::remove_dir_all(&dir).ok();
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn missing(name: &str) -> String {
    format!("{name} is missing")
}

fn read(path: &Path) -> String {
    std::fs::read_to_string(path).unwrap()
}

#[test]
fn the_largest_file_sealed_is_sixteen_megabytes() {
    assert_eq!(MAX_BYTES, 16_777_216);
}

#[test]
fn the_reports_own_bytes_are_kept_as_they_were_read() {
    let dir = scratch("own-bytes");
    std::fs::write(dir.join("report.json"), "{}").unwrap();
    std::fs::write(dir.join("report.md"), "words").unwrap();
    let (digests, report) = digests_keeping_report(&KIND, &dir, &missing).unwrap();
    assert_eq!(report, b"{}");
    assert_eq!(digests["report.json"], sha256(b"{}"));
    assert_eq!(digests["report.md"], sha256(b"words"));
}

#[test]
fn a_file_of_the_largest_size_is_read_and_one_a_byte_larger_is_not() {
    let dir = scratch("largest");
    std::fs::write(dir.join("report.json"), "{}").unwrap();
    let big = std::fs::File::create(dir.join("report.md")).unwrap();
    big.set_len(MAX_BYTES).unwrap();
    assert!(digests_keeping_report(&KIND, &dir, &missing).is_ok());
    big.set_len(MAX_BYTES + 1).unwrap();
    let why = digests_keeping_report(&KIND, &dir, &missing).unwrap_err();
    assert!(why.contains("report.md is larger than any report"), "{why}");
}

#[test]
fn a_marker_of_the_largest_size_is_read_and_one_a_byte_larger_is_not() {
    let dir = scratch("marker");
    let (keys, out) = (dir.join("keys"), dir.join("out"));
    std::fs::create_dir_all(&out).unwrap();
    let written: &[(&str, &[u8])] = &[("report.json", b"{}"), ("report.md", b"words")];
    for (name, bytes) in written {
        std::fs::write(out.join(name), bytes).unwrap();
    }
    let (mut text, _) = marker_for(&KIND, &keys, &out, "A sentence.\n", written).unwrap();
    let marker = out.join("marker");
    let most = usize::try_from(MAX_MARKER_BYTES).unwrap();
    assert!(text.len() < most);
    text.push_str(&"\n".repeat(most - text.len()));
    std::fs::write(&marker, &text).unwrap();
    let (_, place, _) = check(&KIND, &keys, &out, &marker, &missing).unwrap();
    assert_eq!(place, Place::Here);
    text.push('\n');
    std::fs::write(&marker, &text).unwrap();
    let why = check(&KIND, &keys, &out, &marker, &missing).unwrap_err();
    assert_eq!(
        why,
        NotShown::Looked("its marker is not one sv writes".to_owned())
    );
}

#[test]
fn a_record_of_the_newest_seal_too_large_to_be_one_counts_as_none() {
    let keys = scratch("newest");
    let path = newest_path(&keys, &KIND, "here");
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(&path, "another seal").unwrap();
    assert!(newer_sealed(&keys, &KIND, "here", "this seal"));
    assert!(!newer_sealed(&keys, &KIND, "here", "another seal"));
    let large = "x".repeat(usize::try_from(MAX_MARKER_BYTES).unwrap() + 1);
    std::fs::write(&path, large).unwrap();
    assert!(!newer_sealed(&keys, &KIND, "here", "this seal"));
}

#[test]
fn the_report_key_is_kept_in_this_computers_folder_for_keys() {
    assert_eq!(key_folder(&KIND).ok(), Key::folder());
}

#[test]
fn a_file_not_written_says_which_and_why() {
    let said = NotWritten {
        what: "report.md could not be written".to_owned(),
        why: std::io::Error::other("the disk is full"),
    };
    assert_eq!(
        said.to_string(),
        "report.md could not be written: the disk is full"
    );
}

#[test]
fn a_report_file_is_written_over_the_earlier_one_and_leaves_nothing_else() {
    let dir = scratch("written");
    std::fs::write(dir.join("report.md"), "earlier").unwrap();
    write_without_following(&dir, "report.md", b"words").unwrap();
    assert_eq!(read(&dir.join("report.md")), "words");
    assert_eq!(std::fs::read_dir(&*dir).unwrap().count(), 1);
}

/// A link somebody planted at the report's name is replaced, and the file it points to is as it was.
#[cfg(unix)]
#[test]
fn a_planted_link_is_replaced_and_never_written_through() {
    let dir = scratch("planted");
    let theirs = dir.join("theirs");
    std::fs::write(&theirs, "a person's own file").unwrap();
    let at = dir.join("report.md");
    std::os::unix::fs::symlink(&theirs, &at).unwrap();
    write_without_following(&dir, "report.md", b"words").unwrap();
    assert_eq!(read(&theirs), "a person's own file");
    assert!(std::fs::symlink_metadata(&at).unwrap().is_file());
    assert_eq!(read(&at), "words");
}

#[test]
fn only_a_part_written_file_of_the_tools_own_is_read_as_one() {
    assert!(is_staging(".report.json.sv-4321", OURS));
    for other in [
        ".notes.txt.sv-4321",
        ".report.json.sv-",
        ".report.json.sv-43x1",
        "report.json.sv-4321",
        "report.json",
    ] {
        assert!(!is_staging(other, OURS), "{other}");
    }
}

#[test]
fn a_report_folder_that_is_not_there_is_made() {
    let dir = scratch("made");
    let out = dir.join("a").join("b");
    folder_for_report(&out, "sv", OURS).unwrap();
    assert!(out.is_dir());
}

#[test]
fn a_report_folder_holding_only_the_tools_files_is_used_again() {
    let out = scratch("again");
    std::fs::write(out.join("report.md"), "earlier").unwrap();
    folder_for_report(&out, "sv", OURS).unwrap();
    assert_eq!(read(&out.join("report.md")), "earlier");
}

#[test]
fn a_file_left_part_written_is_removed_from_the_report_folder() {
    let out = scratch("part-written");
    std::fs::write(out.join(".report.md.sv-4321"), "half").unwrap();
    folder_for_report(&out, "sv", OURS).unwrap();
    assert_eq!(std::fs::read_dir(&*out).unwrap().count(), 0);
}

#[test]
fn a_folder_holding_somebody_elses_file_is_refused_and_the_file_kept() {
    let out = scratch("theirs");
    std::fs::write(out.join("notes.txt"), "theirs").unwrap();
    let why = folder_for_report(&out, "sv", OURS).unwrap_err();
    assert!(why.contains("holds files sv did not write"), "{why}");
    assert_eq!(read(&out.join("notes.txt")), "theirs");
}

#[test]
fn a_file_where_the_report_folder_should_be_is_refused() {
    let dir = scratch("a-file");
    let out = dir.join("out");
    std::fs::write(&out, "theirs").unwrap();
    let why = folder_for_report(&out, "sv", OURS).unwrap_err();
    assert!(why.ends_with("is not a folder"), "{why}");
    assert_eq!(read(&out), "theirs");
}

/// Only "nothing there" means the folder is to be made: any other trouble is said as what it is.
#[cfg(unix)]
#[test]
fn a_report_folder_that_cannot_be_looked_at_says_so() {
    let dir = scratch("not-looked-at");
    std::fs::write(dir.join("a-file"), "x").unwrap();
    let why = folder_for_report(&dir.join("a-file").join("out"), "sv", OURS).unwrap_err();
    assert!(why.contains("could not be looked at"), "{why}");
}

#[cfg(unix)]
#[test]
fn a_link_where_the_report_folder_should_be_is_refused() {
    let dir = scratch("linked");
    let (real, out) = (dir.join("real"), dir.join("out"));
    std::fs::create_dir(&real).unwrap();
    std::os::unix::fs::symlink(&real, &out).unwrap();
    let why = folder_for_report(&out, "sv", OURS).unwrap_err();
    assert!(why.contains("is a link"), "{why}");
}

#[test]
fn an_earlier_file_is_removed_and_a_folder_of_its_name_is_not() {
    let dir = scratch("earlier");
    std::fs::write(dir.join("marker"), "earlier").unwrap();
    remove_earlier(&dir, "marker").unwrap();
    assert!(!dir.join("marker").exists());
    remove_earlier(&dir, "marker").unwrap();
    std::fs::create_dir(dir.join("page")).unwrap();
    remove_earlier(&dir, "page").unwrap();
    assert!(dir.join("page").is_dir());
}

#[cfg(unix)]
#[test]
fn an_earlier_link_is_removed_and_not_what_it_points_to() {
    let dir = scratch("earlier-link");
    std::fs::write(dir.join("theirs"), "theirs").unwrap();
    std::os::unix::fs::symlink(dir.join("theirs"), dir.join("marker")).unwrap();
    remove_earlier(&dir, "marker").unwrap();
    assert!(std::fs::symlink_metadata(dir.join("marker")).is_err());
    assert_eq!(read(&dir.join("theirs")), "theirs");
}
