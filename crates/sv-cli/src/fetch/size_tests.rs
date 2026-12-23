//! `sv` counts a download's bytes itself (the review of 23 December 2026): curl's own limit stops a download whose
//! size is not said beforehand only from curl 8.4 on. And an archive's entry is written as it is read.
#![cfg(unix)]

use super::*;

/// A stand-in for curl: writes `bytes` to the file named after `--output`, then does `then`.
fn stand_in(dir: &Path, bytes: usize, then: &str) -> PathBuf {
    let program = dir.join("curl-stand-in");
    sv_check::test_support::executable(
        &program,
        &format!(
            "#!/bin/sh\nout=\nwhile [ $# -gt 0 ]; do\n  if [ \"$1\" = --output ]; then out=$2; fi\n  shift\ndone\n\
             head -c {bytes} /dev/zero > \"$out\"\n{then}\n"
        ),
    );
    program
}

#[test]
fn a_download_past_the_limit_is_stopped_by_sv_and_nothing_is_left() {
    let dir = scratch("fetch-size");
    // It would go on for twenty seconds: only being stopped ends it sooner. `exec`, so it is one program, as curl is.
    let program = stand_in(&dir, 5000, "exec sleep 20");
    let to = dir.join("download.zip");
    let began = std::time::Instant::now();

    let refused = Curl::get_with(program.as_os_str(), 4096, "https://github.com/x", &to)
        .expect_err("a download past the limit was kept");

    assert!(
        format!("{refused:#}").contains("larger than"),
        "{refused:#}"
    );
    assert!(!to.exists(), "what had arrived was left behind");
    assert!(
        began.elapsed() < std::time::Duration::from_secs(10),
        "sv waited for curl to end by itself"
    );
}

#[test]
fn a_download_within_the_limit_is_kept() {
    let dir = scratch("fetch-size-ok");
    let program = stand_in(&dir, 4096, "printf '200 '");
    let to = dir.join("download.zip");
    let answer = Curl::get_with(program.as_os_str(), 4096, "https://github.com/x", &to).unwrap();
    assert_eq!(answer, Answer::Saved);
    // The setup: the stand-in wrote what it was told to.
    assert_eq!(std::fs::metadata(&to).unwrap().len(), 4096);
}

#[test]
fn an_archive_past_the_limit_is_stopped_at_the_entry_that_passes_it() {
    let big = "x".repeat(3000);
    let bytes = archive(
        &[("project-main/a.txt", &big), ("project-main/b.txt", &big)],
        SHA,
    );
    let (_dir, result) = unpacked(
        &bytes,
        Limits {
            files: 10,
            bytes: 4000,
        },
    );
    let refused = result.expect_err("unpacked past the limit");
    assert!(
        format!("{refused:#}").contains("unpacks to more than"),
        "{refused:#}"
    );
    // The control: the same archive within the limit unpacks whole.
    let (dir, result) = unpacked(
        &bytes,
        Limits {
            files: 10,
            bytes: 6000,
        },
    );
    assert_eq!(result.unwrap().files, 2);
    assert_eq!(std::fs::read_to_string(dir.join("b.txt")).unwrap(), big);
}
