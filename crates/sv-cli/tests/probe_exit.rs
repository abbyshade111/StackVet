//! `sv probe` exits 2 when it could not reach the address (backlog 0235), so a CI step that runs it fails rather than
//! passing on an address it never touched. Reached, it exits 0 whatever it found.
//!
//! This runs the whole command with a stand-in `curl`, named by `SV_CURL_FOR_TEST` (a debug build only, see
//! `production.rs`). It is used on every platform: Windows finds the system's own `curl.exe` before anything on the
//! PATH, so a stand-in there was never run (backlog 0245). The decision the command makes is also tested in
//! `probe_verdict_tests.rs`. The address is a public one, which `sv` resolves before it asks anything, so no real
//! site is asked: the stand-in is a small program this test compiles with `rustc` before it runs.

use std::path::Path;

use sv_check::test_support::scratch;

fn probe(dir: &Path, answers: bool) -> std::process::Output {
    // The stand-in `curl` the probe's tests share: it answers with a page when `PROBE_EXIT_ANSWERS` is `1`, and
    // otherwise cannot connect, exiting with status 7 as `curl` does.
    let curl = sv_cli::test_support::curl_stand_in(dir);
    // The debug `sv` this test runs asks the stand-in instead of the system's `curl`, on every platform.
    sv_cli::test_support::sv_command(env!("CARGO_BIN_EXE_sv"))
        .args(["probe", "https://example.com"])
        .env("SV_CURL_FOR_TEST", &curl)
        // And its one name lookup is answered without a name server (backlog 0844), with a public address, so the
        // test needs no network to reach the stand-in.
        .env("SV_RESOLVE_FOR_TEST", "93.184.215.14")
        .env("PROBE_EXIT_ANSWERS", if answers { "1" } else { "0" })
        .output()
        .unwrap()
}

#[test]
fn an_address_that_cannot_be_reached_exits_2_and_one_that_answers_exits_0() {
    let dir = scratch("unreached");
    let unreached = probe(&dir, false);
    let said = String::from_utf8_lossy(&unreached.stdout).to_string();
    // The setup: the message the command prints for it is there.
    assert!(
        said.contains("could not reach that address"),
        "the setup did not reach the unreached branch: {said}"
    );
    assert_eq!(unreached.status.code(), Some(2), "{said}");

    let dir = scratch("reached");
    let reached = probe(&dir, true);
    assert_eq!(
        reached.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&reached.stdout)
    );
}
