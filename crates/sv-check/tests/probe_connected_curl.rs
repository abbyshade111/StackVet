//! Backlog 0865, for the two questions `sv probe` reads from curl's exit and its own words: the stapling question
//! and the handshake offering only old TLS. A stand-in `curl` first on the PATH refuses the handshake as a site does
//! and says which address it connected to. A binary of its own, so the PATH it sets is read by nothing else.
//!
//! A stand-in and not the real curl, because whether a handshake that fails after connecting names the address
//! turned on curl's version (8.5.0 named it; the curl on the checks' machines named none, 26 December 2026).

use sv_check::production::{Curl, Fetch, NOT_HELD, OldTls, Stapling, read_target};

/// A `curl` that refuses the handshake in the words a site refusing old TLS draws, and says it connected to
/// `address`.
#[cfg(unix)]
fn stand_in(curl: &std::path::Path, address: &str) {
    sv_check::test_support::executable(
        curl,
        &format!(
            "#!/bin/sh\ncase \"$1\" in --version) echo 'curl 8.0.0 (x86_64-pc-linux-gnu) libcurl/8.0.0'; exit 0;; esac\n\
             echo 'curl: (35) error:1404B42E:SSL routines:ST_CONNECT:tlsv1 alert protocol version' >&2\n{}exit 35\n",
            sv_check::test_support::stand_in_curl_says_it_connected_to(address)
        ),
    );
}

#[cfg(unix)]
#[test]
fn a_refusal_from_an_address_that_was_not_checked_is_not_read_as_the_sites() {
    let dir = sv_frameworks::scratch::Scratch::unmade(format!(
        "sv-probe-connected-curl-{}",
        std::process::id()
    ));
    std::fs::remove_dir_all(&dir).ok();
    std::fs::create_dir_all(&dir).unwrap();
    let curl = dir.join("curl");
    stand_in(&curl, "203.0.113.7");
    let path = format!(
        "{}:{}",
        dir.display(),
        std::env::var("PATH").unwrap_or_default()
    );
    // SAFETY: the only test in this binary, and no thread of its own has started.
    unsafe { std::env::set_var("PATH", path) };

    let target = read_target("https://example.test").unwrap();
    let mut http = Curl::held_to(&target, &["203.0.113.7".parse().unwrap()]);
    // The control: from the address that was checked, the refusal is the site's, and is read as one.
    match http.old_tls(&target.https) {
        OldTls::Refused(why) => assert!(why.contains("alert protocol version"), "{why}"),
        other => panic!("the stand-in's refusal was not read: {other:?}"),
    }
    match http.stapled(&target.https) {
        Stapling::CannotAsk(why) => assert!(!why.starts_with(NOT_HELD), "{why}"),
        other => panic!("{other:?}"),
    }

    // The same refusal, from an address on this computer's own network.
    stand_in(&curl, "10.0.0.5");
    match http.old_tls(&target.https) {
        OldTls::CannotTell(why) => {
            assert!(why.starts_with(NOT_HELD), "{why}");
            assert!(
                why.contains("`10.0.0.5`") && why.contains("203.0.113.7"),
                "{why}"
            );
        }
        other => panic!("a refusal from elsewhere was read as the site's: {other:?}"),
    }
    match http.stapled(&target.https) {
        Stapling::CannotAsk(why) => assert!(
            why.starts_with(NOT_HELD) && why.contains("`10.0.0.5`"),
            "{why}"
        ),
        other => panic!("{other:?}"),
    }
    std::fs::remove_dir_all(&dir).ok();
}
