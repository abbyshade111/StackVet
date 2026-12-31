//! What the tests of this crate, and of the crates built on it, share. Not part of `sv`: no code
//! outside a test calls it (backlog 0501).

use std::path::Path;

#[cfg(unix)]
use std::process::{Command, Stdio};
pub use sv_frameworks::scratch::Scratch;

/// Writes `text` to `path` as a program, and makes it one that can be run, from a child process
/// rather than this one.
///
/// Written here, the file is open for writing for a moment, and any other test that starts a
/// program in that moment hands the open file to its child until the child's own program begins.
/// Running the script then fails with "text file busy", which `presence` reads as a tool that is
/// not installed. CI met it on 9 October 2026 (`a_tool_that_does_not_say_its_version_is_broken_
/// not_waited_for` read "Missing"); eight threads writing and running a script 150 times each met
/// it 45 times in 1,200 written here, and never written by a child.
#[cfg(unix)]
pub fn executable(path: &Path, text: &str) {
    use std::io::Write;
    let mut child = Command::new("sh")
        .args(["-c", "cat > \"$1\" && chmod 755 \"$1\"", "sh"])
        .arg(path)
        .stdin(Stdio::piped())
        .spawn()
        .expect("sh writes the script");
    child
        .stdin
        .take()
        .expect("its input")
        .write_all(text.as_bytes())
        .expect("the script is handed over");
    assert!(
        child.wait().expect("sh finishes").success(),
        "the script was not written: {}",
        path.display()
    );
}

/// Elsewhere a file runs by what it is named and what runs it, not by a permission, and the race is
/// a Unix one (a child keeps what its parent had open until its own program begins), so the file is
/// written here, as the tests did before this helper.
#[cfg(not(unix))]
pub fn executable(path: &Path, text: &str) {
    std::fs::write(path, text).expect("the script is written");
}

/// A scratch folder for one test, empty and made: the system's temporary folder, then `sv-`, the calling file's name,
/// `name`, this run's process id, and a number counted up on every call, so two tests, two runs, and two calls never
/// share one (backlog 0020, which made the names unique per run; backlog 0462, which wrote it once instead of in each
/// test file). A folder of that name left by an earlier run is removed first. The folder is removed when the value
/// returned is dropped, and kept, its place printed, when the test is failing (backlog 0813, `sv_frameworks::scratch`):
/// keep the value for as long as the test uses the folder.
#[track_caller]
pub fn scratch(name: &str) -> Scratch {
    use std::sync::atomic::{AtomicUsize, Ordering};
    static NEXT: AtomicUsize = AtomicUsize::new(0);
    let file = Path::new(std::panic::Location::caller().file())
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_default();
    let n = NEXT.fetch_add(1, Ordering::Relaxed);
    let label = if name.is_empty() {
        file
    } else {
        format!("{file}-{name}")
    };
    Scratch::new(format!("sv-{label}-{}-{n}", std::process::id()))
}

/// Call this where a test has found no git and is about to return without testing what it is for. Where git must
/// be here, the test fails instead, saying so: a test that returns early is counted as passed, and until
/// 25 December 2026 about forty did so wherever git was missing, this project's own checks included (backlog 0886).
///
/// Git must be here on GitHub's runners (`GITHUB_ACTIONS=true`, which every one of this project's workflows runs
/// on, and which have git), where a container backend must be (`SV_REQUIRE_BACKEND=1`), and wherever
/// `SV_REQUIRE_GIT=1` says so. Anywhere else this returns, and the test says in its own words that it did not run.
#[track_caller]
pub fn git_may_be_absent() {
    assert!(
        !git_required(&|name| std::env::var(name).ok()),
        "this test found no git, and git must be here (GITHUB_ACTIONS=true, SV_REQUIRE_BACKEND=1, or \
         SV_REQUIRE_GIT=1), so it did not test what it is for"
    );
}

/// Call this where a test has found no container backend and is about to return, or to check only what `sv` says
/// with none. Where a backend must be here (`SV_REQUIRE_BACKEND=1`, which the Linux suite sets), the test fails
/// instead: a runner whose Docker broke would otherwise pass every one of these while testing nothing. One test
/// in `sv-run` held this for the whole suite until 25 December 2026, in one of the four parts the suite runs in,
/// each on a machine of its own (backlog 0886).
#[track_caller]
pub fn backend_may_be_absent() {
    assert!(
        !backend_required(&|name| std::env::var(name).ok()),
        "this test found no container backend, and SV_REQUIRE_BACKEND=1 says one must be here, so it did not test \
         what it is for"
    );
}

/// Whether git must be here, by the environment `get` reads.
pub(crate) fn git_required(get: &dyn Fn(&str) -> Option<String>) -> bool {
    get("GITHUB_ACTIONS").as_deref() == Some("true")
        || get("SV_REQUIRE_GIT").as_deref() == Some("1")
        || backend_required(get)
}

/// Whether a container backend must be here, by the environment `get` reads.
pub(crate) fn backend_required(get: &dyn Fn(&str) -> Option<String>) -> bool {
    get("SV_REQUIRE_BACKEND").as_deref() == Some("1")
}

/// `lead`, then `line` again and again until the text is past the 2 MB a check reads whole
/// (`sv_scan::files::MAX_FILE_BYTES`): a file a check has to read in pieces, or say it did not read (backlog 0876).
pub fn past_the_whole_read(lead: &str, line: &str) -> String {
    let most = usize::try_from(sv_scan::files::MAX_FILE_BYTES)
        .expect("2 MB is a size this machine can hold");
    let mut text = String::with_capacity(most + lead.len() + 2 * line.len());
    text.push_str(lead);
    while text.len() <= most {
        text.push_str(line);
    }
    text
}

/// The status `compliance.md` gives requirement `id`: the second column of its row. Six of `sv-cli`'s tests each had
/// a copy until backlog 0462. A report with no row for `id` fails the test, naming it.
pub fn status_of<'a>(compliance: &'a str, id: &str) -> &'a str {
    let row = compliance
        .lines()
        .find(|line| line.starts_with(&format!("| {id} |")))
        .unwrap_or_else(|| panic!("no row for {id} in the report:\n{compliance}"));
    row.split('|').nth(2).unwrap_or("").trim()
}

#[cfg(test)]
#[path = "test_support/scratch_tests.rs"]
mod scratch_tests;

#[cfg(test)]
mod tests;

#[cfg(test)]
mod absent_tests;

#[cfg(test)]
mod rewritten_tests;

/// The last lines of a stand-in `curl` written as a shell script: what real curl prints last, its `--write-out` text
/// with `address` where `%{remote_ip}` is, the address it says it connected to. `sv probe` throws away an answer
/// that names no address, or one it had not checked (backlog 0865), so a stand-in that answers as a site would has
/// to say where it connected, as curl does.
pub fn stand_in_curl_says_it_connected_to(address: &str) -> String {
    format!(
        "w=; p=; for a in \"$@\"; do [ \"$p\" = --write-out ] && w=$a; p=$a; done\n\
         printf '%s' \"$w\" | sed -e 's/%{{certs}}//' -e 's/%{{remote_ip}}/{address}/'\n"
    )
}

/// Asserts that `found` holds `n` findings, and that each has a title and a review fingerprint of its own, so one
/// `sv review` verdict sets aside one of them (backlog 0935, ADR-168). The count comes first: one finding, or none,
/// would pass the comparison without a word.
#[track_caller]
pub fn one_verdict_each(found: &[&crate::finding::Finding], n: usize) {
    let titles: Vec<&str> = found.iter().map(|f| f.title.as_str()).collect();
    assert_eq!(
        found.len(),
        n,
        "the setup should give {n} findings: {titles:#?}"
    );
    let mut prints: Vec<String> = found
        .iter()
        .map(|f| crate::review::fingerprint(Path::new("."), f))
        .collect();
    prints.sort();
    prints.dedup();
    assert_eq!(
        prints.len(),
        n,
        "one verdict would set two of these aside: {titles:#?}"
    );
}
