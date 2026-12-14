//! For tests that start `sv` itself, and for nothing else: `sv` started without the settings of the computer the
//! tests run on (backlog 0816), and with folders of its own in place of the person's (backlog 0817).
//!
//! `sv` reads a few settings from its environment, each one a person may have set for their own use. A test that
//! starts `sv` with them in place tests that computer, not `sv`: on 14 December 2026, with each set to a harmless
//! stand-in, `SV_LOG` (a relative name) wrote a log into the folders four tests watch for writes, `SV_IN_CONTAINER`
//! turned three into runs inside `sv`'s own image, and `SV_ADVISORY_DIR` gave a database to a test of having none.
//!
//! `sv` also keeps files of its own in the person's config, data, and state folders: its keys, its history, and its
//! crash notes. A test that starts `sv` with those folders as they are writes into the person's own: on the owner's Mac
//! the tests had left 92 crash notes in the history the dashboard reads, and sealed test reports with the owner's own
//! report key.

use std::ffi::OsStr;
use std::path::Path;
use std::process::Command;

/// The settings `sv` reads that a computer may hold for its own use, each of which changes what a run does or
/// writes. `SV_TRUSTED_SEALS` is here too, though a test that reads trusted keys inside its own process cannot
/// remove it, and asserts it is unset instead (`review::ticks_tests`).
pub const OWN_SETTINGS: [&str; 5] = [
    "SV_LOG",
    "SV_IN_CONTAINER",
    sv_frameworks::paths::HOST_FOLDER_ENV,
    "SV_ADVISORY_DIR",
    sv_check::signed::TRUSTED_VARIABLE,
];

/// The settings that say where `sv` keeps its own files, each given a folder under `test_home`
/// (`sv_frameworks::test_home`, which `av`'s and `cv`'s tests use too).
pub use sv_frameworks::test_home::OWN_FOLDERS;

/// The folder that stands for the person's own folders in this test process (`sv_frameworks::test_home::folder`).
pub fn test_home() -> &'static Path {
    sv_frameworks::test_home::folder()
}

/// `program` ready to start, with `own_environment`: a built `sv`, a copy of one, or a program that starts one (a
/// stand-in terminal, an install script), which passes its environment on. A test sets what it means to after this,
/// its own home included.
pub fn sv_command(program: impl AsRef<OsStr>) -> Command {
    let mut command = Command::new(program);
    own_environment(&mut command);
    command
}

/// `command` without `OWN_SETTINGS`, and with `sv`'s own folders under `test_home`.
pub fn own_environment(command: &mut Command) -> &mut Command {
    for name in OWN_SETTINGS {
        command.env_remove(name);
    }
    sv_frameworks::test_home::give(command)
}
