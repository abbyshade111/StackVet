//! For tests that start `sv` itself, and for nothing else: `sv` started without the settings of the computer the
//! tests run on (backlog 0816).
//!
//! `sv` reads a few settings from its environment, each one a person may have set for their own use. A test that
//! starts `sv` with them in place tests that computer, not `sv`: on 14 December 2026, with each set to a harmless
//! stand-in, `SV_LOG` (a relative name) wrote a log into the folders four tests watch for writes, `SV_IN_CONTAINER`
//! turned three into runs inside `sv`'s own image, and `SV_ADVISORY_DIR` gave a database to a test of having none.

use std::ffi::OsStr;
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

/// `program` (a built `sv`) ready to start, with none of `OWN_SETTINGS`: a test sets what it means to, after this.
pub fn sv_command(program: impl AsRef<OsStr>) -> Command {
    let mut command = Command::new(program);
    for name in OWN_SETTINGS {
        command.env_remove(name);
    }
    command
}
