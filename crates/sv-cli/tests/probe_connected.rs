//! `sv probe` throws away an answer from an address it did not check (backlog 0865). It looks the name up once,
//! refuses an address that is not public, and holds curl to what it found; this is the check afterwards, that curl
//! went where it was held. The whole command is run with the stand-in `curl` the probe's tests share, which says
//! where it connected as real curl does, so no real site is asked.

use std::path::Path;

use sv_check::test_support::scratch;

/// `sv probe` of a name that looks up to 93.184.215.14, with a stand-in `curl` that answers with a page and says it
/// connected to `connected`.
fn probe(dir: &Path, connected: &str) -> (Option<i32>, String) {
    let curl = sv_cli::test_support::curl_stand_in(dir);
    let out = sv_cli::test_support::sv_command(env!("CARGO_BIN_EXE_sv"))
        .args(["probe", "https://example.com"])
        .env("SV_CURL_FOR_TEST", &curl)
        .env("SV_RESOLVE_FOR_TEST", "93.184.215.14")
        .env("PROBE_EXIT_ANSWERS", "1")
        .env("PROBE_CONNECTED", connected)
        .output()
        .unwrap();
    (
        out.status.code(),
        format!(
            "{}{}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        ),
    )
}

/// `said` on one line: the command wraps what it prints, and a sentence looked for may be broken across lines.
fn one_line(said: &str) -> String {
    said.split_whitespace().collect::<Vec<_>>().join(" ")
}

#[test]
fn an_answer_from_an_address_that_was_not_checked_is_thrown_away_and_said() {
    // The control: the same stand-in, saying it connected to the address that was checked, is read.
    let (code, said) = probe(&scratch("held"), "93.184.215.14");
    assert_eq!(code, Some(0), "{said}");
    assert!(
        said.contains("The site is served over plain HTTP"),
        "{said}"
    );
    assert!(!said.contains("could not be held"), "{said}");

    // An address on this computer's own network, which the lookup would have refused.
    let (code, said) = probe(&scratch("elsewhere"), "10.0.0.5");
    let flat = one_line(&said);
    assert!(!flat.contains("could not reach that address"), "{said}");
    for expected in [
        "Its request went to an address it had not checked, so it threw the answer away",
        "the probe could not be held to the address it checked",
        "curl connected to `10.0.0.5`",
        "`sv` had checked 93.184.215.14",
        "Nothing was read from it and nothing more was asked",
    ] {
        assert!(flat.contains(expected), "{expected}: {said}");
    }
    // Nothing the stand-in served is reported: not its page over plain HTTP, and no certificate that held.
    assert!(!said.contains("served over plain HTTP"), "{said}");
    assert!(!said.contains("completed a TLS handshake"), "{said}");
    // One request, and no more: the first answer settled it.
    let asked: Vec<&str> = said
        .lines()
        .skip_while(|line| *line != "It asked for:")
        .skip(1)
        .take_while(|line| line.starts_with("  http"))
        .collect();
    assert_eq!(asked, ["  https://example.com/"], "{said}");
    // Not assessed, as an address that could not be reached is: a CI step fails and does not pass on it.
    assert_eq!(code, Some(2), "{said}");
}

#[test]
fn an_answer_that_names_no_address_is_thrown_away_too() {
    let (code, said) = probe(&scratch("unnamed"), "");
    assert!(
        one_line(&said).contains("without saying which address it connected to"),
        "{said}"
    );
    assert_eq!(code, Some(2), "{said}");
}
