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
use std::path::{Path, PathBuf};
use std::process::Command;

/// The settings `sv` reads that a computer may hold for its own use, each of which changes what a run does or
/// writes. `SV_TRUSTED_SEALS` is here too, though a test that reads trusted keys inside its own process cannot
/// remove it, and asserts it is unset instead (`review::ticks_tests`).
pub const OWN_SETTINGS: [&str; 6] = [
    "SV_LOG",
    "SV_IN_CONTAINER",
    sv_frameworks::paths::HOST_FOLDER_ENV,
    "SV_ADVISORY_DIR",
    "SV_SEMGREP_RULES",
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

/// A stand-in for `curl`, as a Rust program a test compiles and names in `SV_CURL_FOR_TEST`, so `sv probe` is run
/// whole on every platform and no real site is asked. It answers `--version`; then, with `PROBE_EXIT_ANSWERS=1`, like
/// a site serving a page, and otherwise like an address nothing answers at (curl's exit 7).
///
/// Last it prints what real curl prints last, its `--write-out` text: with the address it connected to, which is
/// `PROBE_CONNECTED` when that is set and otherwise the address the tests have the name look up to, and with no
/// address when nothing answered. `sv probe` throws away an answer from an address it did not check (backlog 0865).
pub const CURL_STAND_IN: &str = r#"
fn main() -> std::process::ExitCode {
    let args: Vec<String> = std::env::args().collect();
    if args.get(1).map(String::as_str) == Some("--version") {
        println!("curl 8.0.0 (x86_64-pc-linux-gnu) libcurl/8.0.0");
        return std::process::ExitCode::SUCCESS;
    }
    let answers = std::env::var("PROBE_EXIT_ANSWERS").as_deref() == Ok("1");
    if answers {
        print!("HTTP/1.1 200 OK\r\ncontent-type: text/html\r\n\r\n");
    }
    let connected = if answers {
        std::env::var("PROBE_CONNECTED").unwrap_or_else(|_| "93.184.215.14".to_owned())
    } else {
        String::new()
    };
    let format = args.iter().position(|a| a == "--write-out").and_then(|at| args.get(at + 1));
    if let Some(format) = format {
        print!("{}", format.replace("%{certs}", "").replace("%{remote_ip}", &connected));
    }
    if answers {
        std::process::ExitCode::SUCCESS
    } else {
        std::process::ExitCode::from(7)
    }
}
"#;

/// Compiles `CURL_STAND_IN` as `curl` in a `bin` folder under `dir`, and gives the program's path.
pub fn curl_stand_in(dir: &Path) -> PathBuf {
    let bin = dir.join("bin");
    std::fs::create_dir_all(&bin).expect("the stand-in's folder is made");
    let source = dir.join("stand_in.rs");
    std::fs::write(&source, CURL_STAND_IN).expect("the stand-in's source is written");
    let curl = bin.join(format!("curl{}", std::env::consts::EXE_SUFFIX));
    let built = Command::new("rustc")
        .args(["--edition", "2021", "-o"])
        .arg(&curl)
        .arg(&source)
        .output()
        .expect("rustc runs");
    assert!(
        built.status.success(),
        "the stand-in did not compile: {}",
        String::from_utf8_lossy(&built.stderr)
    );
    curl
}

/// What `sv` printed for an AI coding tool, with the tags round the app's own text taken out (ADR-197): for a test of
/// what a line says. Whether the tags are there is `tests/handed_to_an_ai_tool.rs`'s to ask.
pub fn without_tags(printed: &str) -> String {
    let Some((_, rest)) = printed.split_once("<app-text-") else {
        return printed.to_owned();
    };
    let tag = rest.split_once('>').map_or("", |(tag, _)| tag);
    printed
        .replace(&format!("</app-text-{tag}>"), "")
        .replace(&format!("<app-text-{tag}>"), "")
}
