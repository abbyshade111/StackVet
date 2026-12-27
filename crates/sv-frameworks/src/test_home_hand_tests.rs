//! Handing a started program its input (backlog 0966): a program that ends before it reads any of it is judged by how
//! it ended, not by the write that found it gone.

use crate::test_home::hand;
use std::process::{Command, Stdio};

/// A program that ends at once with status 3 and reads nothing.
fn ends_at_once() -> Command {
    let mut command = if cfg!(windows) {
        let mut command = Command::new("cmd");
        command.args(["/C", "exit 3"]);
        command
    } else {
        let mut command = Command::new("sh");
        command.args(["-c", "exit 3"]);
        command
    };
    command
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    command
}

#[test]
fn a_program_that_ends_before_reading_its_input_is_judged_by_how_it_ended() {
    // More than any pipe holds, so the write cannot finish before the program is gone: without the allowance for
    // a broken pipe this fails every time, not now and then.
    let input = vec![b'x'; 4 * 1024 * 1024];
    for _ in 0..5 {
        let child = ends_at_once().spawn().expect("the setup: a shell is here");
        let out = hand(child, &input);
        assert_eq!(out.status.code(), Some(3), "{out:?}");
    }
}

#[test]
fn the_setup_such_a_write_does_fail_with_a_broken_pipe() {
    // The setup of the test above: written by hand, the same input to the same program is refused as a broken pipe.
    // Were it accepted, the test above would pass with or without the allowance and show nothing.
    use std::io::Write;
    let mut child = ends_at_once().spawn().expect("the setup: a shell is here");
    let refused = child
        .stdin
        .take()
        .unwrap()
        .write_all(&vec![b'x'; 4 * 1024 * 1024])
        .unwrap_err();
    assert_eq!(refused.kind(), std::io::ErrorKind::BrokenPipe, "{refused}");
    child.wait().unwrap();
}

#[cfg(unix)]
#[test]
fn a_program_that_reads_its_input_is_handed_all_of_it() {
    let child = Command::new("cat")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("the setup: cat is here");
    let out = hand(child, b"first line\nsecond line\n");
    assert!(out.status.success(), "{out:?}");
    assert_eq!(out.stdout, b"first line\nsecond line\n");

    // And its input is closed, or `cat` would never have ended.
    let child = Command::new("cat")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("the setup: cat is here");
    assert_eq!(hand(child, b"").stdout, b"");
}
