//! `av report --out` writes a folder and files only their owner may read (23 December 2026). The report says what
//! the records say, and they are kept that way; the folder was readable by everybody on the computer before.
#![cfg(unix)]

use super::*;
use std::os::unix::fs::PermissionsExt;

fn files() -> Vec<(&'static str, Vec<u8>)> {
    seal::FILES
        .iter()
        .map(|name| (*name, b"{}\n".to_vec()))
        .collect()
}

fn mode(path: &Path) -> u32 {
    std::fs::metadata(path).unwrap().permissions().mode() & 0o777
}

#[test]
fn the_report_folder_and_every_file_in_it_are_the_owners_alone() {
    let dir = sv_check::test_support::scratch("private");
    std::fs::create_dir_all(dir.join("keys")).unwrap();
    let out = dir.join("out");

    write_sealed(&out, &files(), Ok(dir.join("keys"))).expect("the report is written");

    assert_eq!(mode(&out), 0o700, "the folder");
    let mut seen = Vec::new();
    for entry in std::fs::read_dir(&out).unwrap() {
        let entry = entry.unwrap();
        assert_eq!(mode(&entry.path()), 0o600, "{:?}", entry.file_name());
        seen.push(entry.file_name().to_string_lossy().into_owned());
    }
    // The setup: the files and the seal's marker are all there, so each was looked at.
    assert!(seen.iter().any(|n| n == seal::MARKER), "{seen:?}");
    assert_eq!(seen.len(), seal::FILES.len() + 1, "{seen:?}");
}

#[test]
fn a_folder_from_an_earlier_run_that_others_could_read_is_closed() {
    let dir = sv_check::test_support::scratch("earlier");
    std::fs::create_dir_all(dir.join("keys")).unwrap();
    let out = dir.join("out");
    std::fs::create_dir_all(&out).unwrap();
    // Open to the owner's group and to everybody else.
    std::fs::set_permissions(&out, std::fs::Permissions::from_mode(0o775)).unwrap();
    let earlier = out.join(seal::FILES[0]);
    std::fs::write(&earlier, "{}\n").unwrap();
    std::fs::set_permissions(&earlier, std::fs::Permissions::from_mode(0o644)).unwrap();

    write_sealed(&out, &files(), Ok(dir.join("keys"))).expect("the report is written");

    assert_eq!(mode(&out), 0o700);
    assert_eq!(mode(&earlier), 0o600);
}
