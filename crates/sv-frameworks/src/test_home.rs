//! For tests that start `sv`, `av`, or `cv`, and for nothing else: folders of their own in place of the person's
//! (backlog 0817).
//!
//! The three keep files in the person's config, data, and state folders (`crate::home`): keys, a history, crash notes,
//! and hook records. A test that starts one with those folders as they are writes into the person's own. On 14 December
//! 2026 a run of each test program alone found that most of `sv-cli`'s and `cv-cli`'s made a `report-key` there, and
//! that Semgrep, run by `sv`, kept its own log and settings in the same config folder; on the owner's Mac the tests had
//! left 92 crash notes in the history the dashboard reads.

use std::ffi::OsStr;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Output};
use std::sync::OnceLock;

/// The settings that say where the person's own folders are (`crate::home`), each given a folder under `folder`.
pub const OWN_FOLDERS: [(&str, &str); 3] = [
    ("XDG_CONFIG_HOME", "config"),
    ("XDG_DATA_HOME", "data"),
    ("XDG_STATE_HOME", "state"),
];

/// The folder that stands for the person's own folders in this test process: one for the whole process, so two runs
/// in one test see what each other kept, as two runs on a person's computer do, and removed when the process exits.
/// Made on first use.
pub fn folder() -> &'static Path {
    static HOME: OnceLock<PathBuf> = OnceLock::new();
    HOME.get_or_init(|| {
        let home = crate::scratch::removed_at_exit(format!("sv-test-home-{}", std::process::id()));
        for (_, sub) in OWN_FOLDERS {
            std::fs::create_dir_all(home.join(sub)).expect("the setup: the test home is made");
        }
        home
    })
}

/// `command` with each of `OWN_FOLDERS` under `folder`.
pub fn give(command: &mut Command) -> &mut Command {
    for (name, sub) in OWN_FOLDERS {
        command.env(name, folder().join(sub));
    }
    command
}

/// `program` ready to start, with `give`: a built `av` or `cv`, or a program that starts one and passes its
/// environment on. A test sets what it means to after this, its own home included. `sv` has
/// `sv_cli::test_support::sv_command`, which does this and more.
pub fn command(program: impl AsRef<OsStr>) -> Command {
    let mut command = Command::new(program);
    give(&mut command);
    command
}

/// Hands a started program `input` on its standard input, closes it, and waits for the program to end.
///
/// A program may rightly end before it has read what it was handed: a hook that finds something wrong with the
/// folder, a command that refuses its arguments. The write then fails with a broken pipe, and whether it does is a
/// race the test loses on a busy computer (backlog 0966, where one test failed that way once in a full run and never
/// by itself). That is not this function's to judge: the caller reads how the program ended and what it printed,
/// which is what it started it for. Any other failure to write still stops the test.
///
/// The program must have been started with a pipe for its standard input. What is handed should be small, or the
/// program's output read by something else: a program that prints more than a pipe holds before it has read its input
/// waits on this function, which waits on it.
pub fn hand(mut child: Child, input: &[u8]) -> Output {
    let mut to_program = child
        .stdin
        .take()
        .expect("the setup: the program was started with a pipe for its input");
    match to_program.write_all(input) {
        Ok(()) => {}
        Err(why) if why.kind() == std::io::ErrorKind::BrokenPipe => {}
        Err(why) => panic!("the program's input could not be written: {why}"),
    }
    drop(to_program);
    child
        .wait_with_output()
        .expect("the program ends and what it printed is read")
}
