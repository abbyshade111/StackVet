//! The most of a task file that is read (backlog 0962; ADR-159).

use super::*;

#[test]
fn a_task_file_of_exactly_the_most_is_read_and_one_byte_more_is_not() {
    assert_eq!(MAX_BYTES, 262_144, "256 KB");
    let dir =
        sv_frameworks::scratch::Scratch::new(format!("av-envelope-most-{}", std::process::id()));
    let most = " ".repeat(262_144);
    std::fs::write(dir.join(FILE), &most).unwrap();
    assert_eq!(text(&dir), Ok(Some(most.clone())));
    std::fs::write(dir.join(FILE), format!("{most} ")).unwrap();
    let why = text(&dir).expect_err("a larger file is not read");
    assert!(why.contains("is larger than 256 KB"), "{why}");
}
