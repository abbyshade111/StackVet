//! Hiding what is typed for a passphrase, watched on a terminal the test makes for itself (backlog 0944). A test run
//! has no terminal on standard input, so nothing here ran before: turn the hiding into its opposite and no test
//! noticed.

use crate::plain::quiet::hide_typing_on;

/// A terminal of this test's own: the two ends of a new pseudo-terminal. The second is the end a program reads a
/// passphrase from.
fn terminal() -> (libc::c_int, libc::c_int) {
    let (mut ours, mut theirs) = (0, 0);
    // SAFETY: two integers of this function's own for the call to fill in, and no name, settings, or size asked for.
    let made = unsafe {
        libc::openpty(
            &mut ours,
            &mut theirs,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            std::ptr::null_mut(),
        )
    };
    assert_eq!(made, 0, "this computer gave the test no terminal to try");
    (ours, theirs)
}

/// Whether the terminal shows what is typed into it.
fn shows_typing(terminal: libc::c_int) -> bool {
    // SAFETY: a zeroed termios is only written into by `tcgetattr`, and read only once that has succeeded.
    let mut now: libc::termios = unsafe { std::mem::zeroed() };
    // SAFETY: a descriptor this test holds open and a `termios` of its own for the call to fill in.
    assert_eq!(unsafe { libc::tcgetattr(terminal, &mut now) }, 0);
    now.c_lflag & libc::ECHO != 0
}

fn close(ends: (libc::c_int, libc::c_int)) {
    // SAFETY: both were opened by `terminal` above and are used nowhere after this.
    unsafe {
        libc::close(ends.0);
        libc::close(ends.1);
    }
}

#[test]
fn typing_is_hidden_while_the_guard_lives_and_shown_again_after_it() {
    let ends = terminal();
    // The setup: a new terminal shows what is typed.
    assert!(shows_typing(ends.1));
    // SAFETY: as in `shows_typing`.
    let mut before: libc::termios = unsafe { std::mem::zeroed() };
    // SAFETY: as in `shows_typing`.
    assert_eq!(unsafe { libc::tcgetattr(ends.1, &mut before) }, 0);

    let shown = hide_typing_on(ends.1);
    assert!(!shows_typing(ends.1), "the passphrase would show");
    // Nothing else about the terminal was changed.
    // SAFETY: as in `shows_typing`.
    let mut during: libc::termios = unsafe { std::mem::zeroed() };
    // SAFETY: as in `shows_typing`.
    assert_eq!(unsafe { libc::tcgetattr(ends.1, &mut during) }, 0);
    assert_eq!(during.c_lflag | libc::ECHO, before.c_lflag);

    drop(shown);
    assert!(shows_typing(ends.1), "typing stayed hidden afterwards");
    close(ends);
}

#[test]
fn a_terminal_that_already_hid_typing_is_left_hiding_it() {
    let ends = terminal();
    drop(hide_typing_on(ends.1));
    let first = hide_typing_on(ends.1);
    // What is put back is what was there, not "shown": a second guard taken while the first lives puts back hidden.
    let second = hide_typing_on(ends.1);
    drop(second);
    assert!(!shows_typing(ends.1));
    drop(first);
    assert!(shows_typing(ends.1));
    close(ends);
}

#[test]
fn what_is_not_a_terminal_is_left_alone() {
    let dir =
        sv_frameworks::scratch::Scratch::unmade(format!("av-plain-quiet-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let file = std::fs::File::create(dir.join("not-a-terminal")).unwrap();
    use std::os::fd::AsRawFd;
    // Nothing to hide and nothing to put back: taking and dropping the guard does no harm.
    drop(hide_typing_on(file.as_raw_fd()));
}
