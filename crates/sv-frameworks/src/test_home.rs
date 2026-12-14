//! For tests that start `sv`, `av`, or `cv`, and for nothing else: folders of their own in place of the person's
//! (backlog 0817).
//!
//! The three keep files in the person's config, data, and state folders (`crate::home`): keys, a history, crash notes,
//! and hook records. A test that starts one with those folders as they are writes into the person's own. On 14 December
//! 2026 a run of each test program alone found that most of `sv-cli`'s and `cv-cli`'s made a `report-key` there, and
//! that Semgrep, run by `sv`, kept its own log and settings in the same config folder; on the owner's Mac the tests had
//! left 92 crash notes in the history the dashboard reads.

use std::ffi::OsStr;
use std::path::{Path, PathBuf};
use std::process::Command;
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
