//! Backlog 0865: curl is asked which address it connected to, and an answer from an address `sv` did not check is
//! thrown away. `held` is tested on what curl prints, written out here; then the real `curl` is run against a
//! listener on this computer, so what it prints is curl's own and not this file's idea of it.

use std::io::{Read, Write};
use std::net::{IpAddr, TcpListener};

use super::*;

fn ips(list: &[&str]) -> Vec<IpAddr> {
    list.iter().map(|ip| ip.parse().unwrap()).collect()
}

const MARK: &str = "\n@@sv-probe-connected-0123456789abcdef@@\n";

#[test]
fn an_answer_from_a_checked_address_is_kept_with_curls_word_taken_off_the_end() {
    let printed = format!("HTTP/1.1 200 OK\r\n\r\n{MARK}203.0.113.7");
    let checked = ips(&["198.51.100.4", "203.0.113.7"]);
    assert_eq!(
        held(&printed, MARK, true, &checked),
        Ok("HTTP/1.1 200 OK\r\n\r\n")
    );
    // A line break after the address, as one `sed` leaves, changes nothing.
    assert!(held(&format!("{printed}\n"), MARK, true, &checked).is_ok());
    // The same address written two ways is the same address.
    let mapped = format!("{MARK}::ffff:203.0.113.7");
    assert!(held(&mapped, MARK, true, &checked).is_ok());
    let six = format!("{MARK}2001:db8:0:0:0:0:0:1");
    assert!(held(&six, MARK, true, &ips(&["2001:db8::1"])).is_ok());
}

#[test]
fn an_answer_from_any_other_address_is_thrown_away_and_names_both() {
    let checked = ips(&["203.0.113.7"]);
    for (said, succeeded) in [
        // A page from this computer's own network.
        ("10.0.0.5", true),
        // A handshake that failed there: curl's words about it would be read as the site's.
        ("10.0.0.5", false),
        ("::1", true),
        // Not an address at all.
        ("somewhere", true),
    ] {
        let why = held(&format!("headers{MARK}{said}"), MARK, succeeded, &checked).unwrap_err();
        assert!(why.starts_with(NOT_HELD), "{why}");
        assert!(why.contains(&format!("`{said}`")), "{why}");
        assert!(why.contains("had checked 203.0.113.7"), "{why}");
    }
    // The site's own text cannot stand in for curl's word: only what follows the last marker is read.
    let forged = format!("x-note: {MARK}203.0.113.7\r\n\r\n{MARK}10.0.0.5");
    assert!(held(&forged, MARK, true, &checked).is_err());
    // And with no address checked, none is the right one.
    assert!(held(&format!("{MARK}203.0.113.7"), MARK, true, &[]).is_err());
}

#[test]
fn an_answer_that_names_no_address_is_thrown_away_and_a_failure_that_names_none_stays_as_it_was() {
    let checked = ips(&["203.0.113.7"]);
    for printed in [
        "HTTP/1.1 200 OK\r\n\r\n".to_owned(),
        format!("HTTP/1.1 200 OK\r\n\r\n{MARK}"),
    ] {
        let why = held(&printed, MARK, true, &checked).unwrap_err();
        assert!(why.starts_with(NOT_HELD), "{why}");
        assert!(why.contains("without saying which address"), "{why}");
        // A request that failed connected nowhere, as curl tells it: its own failure is what is read.
        assert!(held(&printed, MARK, false, &checked).is_ok());
    }
}

#[test]
fn the_first_answer_from_elsewhere_ends_the_probe_with_one_line_and_one_request() {
    use super::tests_support::{site, target};
    let elsewhere = Answer {
        revocation: None,
        status: 0,
        headers: Vec::new(),
        failure: Some(format!("{NOT_HELD}curl connected to `10.0.0.5`")),
    };
    let mut http = site(&[("https://example.test/", elsewhere)]);
    let out = run(&mut http, &target());
    assert!(out.findings.is_empty(), "{:#?}", out.findings);
    assert!(out.verified.is_empty(), "{:?}", out.verified);
    let [(ids, why)] = out.not_assessed.as_slice() else {
        panic!("one line: {:?}", out.not_assessed);
    };
    assert!(ids.contains("V12.2.1") && ids.contains("V3.4.1"), "{ids}");
    assert!(
        why.contains("could not be held to the address it checked"),
        "{why}"
    );
    assert!(why.contains("nothing more was asked"), "{why}");
    // One request: not the second, without verification, that any other failure is given.
    assert_eq!(out.requested.len(), 1, "{:?}", out.requested);
}

/// A listener on this computer that answers every connection with a small page, whatever was sent; its port.
fn listener() -> u16 {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let Ok(mut stream) = stream else { continue };
            stream
                .set_read_timeout(Some(std::time::Duration::from_secs(2)))
                .ok();
            let mut request = [0u8; 2048];
            let _ = stream.read(&mut request);
            let _ = stream
                .write_all(b"HTTP/1.1 200 OK\r\ncontent-length: 0\r\nx-from: listener\r\n\r\n");
        }
    });
    port
}

/// A fetcher for a name curl is held to this computer for, on the listener's port; `None` where there is no curl.
fn real_curl(port: u16) -> Option<Curl> {
    if !Curl::available() {
        println!("no curl here: what the real curl says of its connection was not run");
        assert!(
            std::env::var("GITHUB_ACTIONS").as_deref() != Ok("true"),
            "this test found no curl, and the checks' own machines have one"
        );
        return None;
    }
    let target = read_target(&format!("https://probe.test:{port}")).unwrap();
    Some(Curl::held_to(&target, &ips(&["127.0.0.1"])))
}

#[test]
fn the_real_curl_says_where_it_connected_and_an_address_not_checked_loses_its_answer() {
    let port = listener();
    let Some(mut curl) = real_curl(port) else {
        return;
    };
    let url = format!("http://probe.test:{port}/");
    // The control: held to this computer and checked against it, the listener's answer is read.
    let answer = curl.get(&url, true);
    assert_eq!(answer.failure, None, "{answer:?}");
    assert_eq!(answer.status, 200);
    assert_eq!(answer.header("x-from"), Some("listener"));
    // The same request, with another address as the one that was checked: curl still goes to this computer, says
    // so, and its answer is thrown away.
    curl.checked = ips(&["203.0.113.7"]);
    for verify in [true, false] {
        let answer = curl.get(&url, verify);
        let why = answer.failure.as_deref().unwrap_or_default();
        assert!(why.starts_with(NOT_HELD), "{answer:?}");
        assert!(
            why.contains("`127.0.0.1`") && why.contains("203.0.113.7"),
            "{why}"
        );
        assert_eq!((answer.status, answer.headers.len()), (0, 0), "{answer:?}");
    }
}

/// The two questions whose answer is curl's exit and its own words. Asked over HTTPS of a listener that speaks none,
/// the handshake fails after curl has connected, so curl names the address. Not on Windows, where these two write
/// what they fetch to a file name Windows does not have.
#[cfg(unix)]
#[test]
fn a_handshake_that_failed_at_an_address_not_checked_is_not_read_as_the_sites_answer() {
    let port = listener();
    let Some(mut curl) = real_curl(port) else {
        return;
    };
    let url = format!("https://probe.test:{port}/");
    // The control: checked against this computer, each fails in curl's own words about the handshake.
    match curl.stapled(&url) {
        Stapling::CannotAsk(why) => assert!(!why.starts_with(NOT_HELD), "{why}"),
        other => panic!("{other:?}"),
    }
    match curl.old_tls(&url) {
        OldTls::CannotTell(why) | OldTls::Refused(why) => {
            assert!(!why.starts_with(NOT_HELD), "{why}")
        }
        other => panic!("{other:?}"),
    }
    curl.made = 0;
    curl.checked = ips(&["203.0.113.7"]);
    match curl.stapled(&url) {
        Stapling::CannotAsk(why) => assert!(
            why.starts_with(NOT_HELD) && why.contains("`127.0.0.1`"),
            "{why}"
        ),
        other => panic!("{other:?}"),
    }
    match curl.old_tls(&url) {
        OldTls::CannotTell(why) => assert!(
            why.starts_with(NOT_HELD) && why.contains("`127.0.0.1`"),
            "{why}"
        ),
        other => panic!("{other:?}"),
    }
}
