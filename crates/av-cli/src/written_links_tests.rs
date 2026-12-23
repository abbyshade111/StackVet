//! `av report --out` never writes through a link (23 December 2026): each file goes beside its name and is renamed
//! over it, and a report folder that is itself a link is refused (`sv_check::report_seal`, the writer `sv` and `cv`
//! use too).
#![cfg(unix)]

use super::*;

fn files() -> Vec<(&'static str, Vec<u8>)> {
    seal::FILES
        .iter()
        .map(|name| (*name, b"{}\n".to_vec()))
        .collect()
}

#[test]
fn a_report_folder_that_is_a_link_is_refused_and_nothing_is_written_through_it() {
    let dir = sv_check::test_support::scratch("folder");
    let theirs = dir.join("theirs");
    std::fs::create_dir_all(&theirs).unwrap();
    std::fs::create_dir_all(dir.join("keys")).unwrap();
    let out = dir.join("out");
    std::os::unix::fs::symlink(&theirs, &out).unwrap();

    let refused =
        write_sealed(&out, &files(), Ok(dir.join("keys"))).expect_err("written through a link");
    assert!(refused.contains("is a link"), "{refused}");
    assert_eq!(std::fs::read_dir(&theirs).unwrap().count(), 0);
}

#[test]
fn a_link_at_the_marker_s_name_is_removed_and_what_it_names_is_left_alone() {
    let dir = sv_check::test_support::scratch("marker");
    let precious = dir.join("precious.txt");
    std::fs::write(&precious, "keep me\n").unwrap();
    std::fs::create_dir_all(dir.join("keys")).unwrap();
    let out = dir.join("out");
    std::fs::create_dir_all(&out).unwrap();
    std::os::unix::fs::symlink(&precious, out.join(seal::MARKER)).unwrap();

    write_sealed(&out, &files(), Ok(dir.join("keys"))).expect("the report is written");
    assert_eq!(std::fs::read_to_string(&precious).unwrap(), "keep me\n");
    let meta = std::fs::symlink_metadata(out.join(seal::MARKER)).unwrap();
    assert!(meta.is_file() && !meta.file_type().is_symlink());
}
