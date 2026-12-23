//! A lock or holder file that is another file's second name is refused, and the other file is left as it was (the
//! review of 23 December 2026): `sv` empties its lock file and writes it again in place, so a hard link in a report
//! folder, to a file of the owner's, had that file emptied.
#![cfg(unix)]

use super::*;

fn folder(tag: &str) -> sv_frameworks::scratch::Scratch {
    let dir = sv_frameworks::scratch::Scratch::unmade(format!(
        "sv-lock-hard-link-{tag}-{}",
        std::process::id()
    ));
    std::fs::remove_dir_all(&dir).ok();
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn a_lock_file_that_is_a_second_name_for_another_file_is_refused_and_that_file_is_kept() {
    for name in [LOCK_NAME, HOLDER_NAME] {
        let dir = folder(if name == LOCK_NAME { "lock" } else { "holder" });
        let out = dir.join("report");
        std::fs::create_dir_all(&out).unwrap();
        let precious = dir.join("precious.txt");
        std::fs::write(&precious, "keep me\n").unwrap();
        std::fs::hard_link(&precious, out.join(name)).unwrap();

        let refused = take(&out, "sv report", "give --out");
        assert_eq!(
            std::fs::read_to_string(&precious).unwrap(),
            "keep me\n",
            "{name}: the other file was written into"
        );
        let why = format!(
            "{:#}",
            refused.err().unwrap_or_else(|| panic!("{name}: taken"))
        );
        assert!(why.contains("hard link"), "{name}: {why}");
        std::fs::remove_dir_all(&dir).ok();
    }
}

#[test]
fn a_lock_file_left_by_an_earlier_run_is_still_used() {
    let dir = folder("left");
    std::fs::write(dir.join(LOCK_NAME), "").unwrap();
    let held = take(&dir, "sv report", "give --out").expect("an ordinary file is used");
    drop(held);
    std::fs::remove_dir_all(&dir).ok();
}
