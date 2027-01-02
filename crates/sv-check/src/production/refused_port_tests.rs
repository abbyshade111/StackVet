//! A refused port 80 is credited in part, as a permanent redirect there is (backlog 0466; ADR-090, Later,
//! 14 October 2026).

use super::tests_support::*;
use super::*;

fn ips(addresses: &[&str]) -> Vec<std::net::IpAddr> {
    addresses.iter().map(|a| a.parse().unwrap()).collect()
}

fn refused_at(at: &[&str], not_tried: &[&str]) -> Failure {
    Failure::Refused {
        words: "Failed to connect to example.test port 80 after 3 ms: Couldn't connect to server"
            .to_owned(),
        at: ips(at),
        not_tried: ips(not_tried),
    }
}

#[test]
fn a_refused_port_80_is_credited_in_part_as_the_permanent_redirect_is() {
    let plain_credit = |plain: Answer| {
        let mut s = site(&[
            ("https://example.test/", ok(&[])),
            ("http://example.test/", plain),
        ]);
        run(&mut s, &target())
            .verified
            .into_iter()
            .find(|v| v.check_id == PLAIN_HTTP_SERVED.rule_id)
    };
    let refused = plain_credit(Answer {
        revocation: None,
        status: 0,
        headers: Vec::new(),
        failure: Some(refused_at(&["203.0.113.7"], &[])),
    });
    // The setup: the refusal is credited at all, so its mark below means something.
    let refused = refused.expect("a refused port 80 is credited");
    assert!(refused.in_part, "{refused:?}");
    assert!(
        refused.requirement_ids.contains(&"V12.2.1".to_owned()),
        "{refused:?}"
    );
    let redirected = plain_credit(redirect(301, "https://example.test/"))
        .expect("a permanent redirect to HTTPS is credited");
    assert_eq!(refused.in_part, redirected.in_part);
}

/// What a request held to `checked` makes of what curl printed, ending with `code`.
fn read(checked: &[&str], code: i32, stderr: &str) -> Failure {
    Curl::held_to(&target(), &ips(checked)).why_not_connected(Some(code), stderr)
}

const END: &str = "* Failed to connect to example.test port 80 after 0 ms: Couldn't connect to server\n\
                   * Closing connection\n\
                   curl: (7) Failed to connect to example.test port 80 after 0 ms: Couldn't connect to server\n";
const CURLS: &str =
    "(7) Failed to connect to example.test port 80 after 0 ms: Couldn't connect to server";

/// What curl 8.5.0 printed on 2 January 2027, with the addresses changed: one that refused, and one with no way to it.
fn refuses(at: &str) -> String {
    format!(
        "*   Trying {at}:80...\n* connect to {at} port 80 from 192.0.2.9 port 50000 failed: Connection refused\n"
    )
}

fn no_way_to(at: &str) -> String {
    format!("*   Trying {at}:80...\n* Immediate connect fail for {at}: Network is unreachable\n")
}

#[test]
fn a_port_that_cannot_be_reached_is_not_one_that_refuses() {
    let (a, b) = ("203.0.113.7", "203.0.113.8");
    // The control: each address refused.
    assert_eq!(
        read(&[a, b], 7, &format!("{}{}{END}", refuses(a), refuses(b))),
        Failure::Refused {
            words: CURLS.to_owned(),
            at: ips(&[a, b]),
            not_tried: Vec::new()
        }
    );
    // curl's own last words are the same in every case below.
    for (name, printed, says) in [
        (
            "no way to it",
            no_way_to(a),
            "203.0.113.7: Network is unreachable",
        ),
        (
            "one of two refused",
            format!("{}{}", refuses(a), no_way_to(b)),
            "203.0.113.7: Connection refused; 203.0.113.8: Network is unreachable",
        ),
        (
            "a firewall's word",
            refuses(a).replace("Connection refused", "No route to host"),
            "203.0.113.7: No route to host",
        ),
        (
            "one with no end",
            format!("{}*   Trying {b}:80...\n", refuses(a)),
            "no word on how it ended",
        ),
        ("words in no line this reads", String::new(), CURLS),
    ] {
        let Failure::Other(why) = read(&[a, b], 7, &format!("{printed}{END}")) else {
            panic!("{name}: read as a refusal")
        };
        assert!(
            why.starts_with(CURLS) && why.contains(says),
            "{name}: {why}"
        );
        assert!(
            !why.contains("Trying") && !why.contains("Closing"),
            "{name}: {why}"
        );
    }
}

#[test]
fn a_refusal_is_curl_s_own_word_and_at_an_address_that_was_checked() {
    let a = "203.0.113.7";
    let refused = format!("{}{END}", refuses(a));
    assert!(
        matches!(read(&[a], 7, &refused), Failure::Refused { .. }),
        "the control"
    );
    // At another address than the ones checked.
    assert!(matches!(
        read(&["203.0.113.8"], 7, &refused),
        Failure::Other(_)
    ));
    // Any other end than "no connection made": what was printed may be the site's.
    assert!(matches!(read(&[a], 52, &refused), Failure::Other(_)));
    // Made to fool it: a header of the site's that reads as curl's line. curl marks it as the site's.
    let forged = format!(
        "*   Trying {a}:80...\n* Connected to example.test ({a}) port 80\n< X: y\n\
         < * connect to {a} port 80 from 1.2.3.4 port 5 failed: Connection refused\n\
         curl: (7) Recv failure\n"
    );
    assert!(matches!(read(&[a], 7, &forged), Failure::Other(_)));
}

#[test]
fn an_address_curl_did_not_try_is_named_and_an_older_curl_s_lines_are_read() {
    let (four, six) = ("203.0.113.7", "2001:db8::7");
    // Where a computer has no IPv6, curl leaves the address out with no line for it.
    let Failure::Refused { at, not_tried, .. } =
        read(&[four, six], 7, &format!("{}{END}", refuses(four)))
    else {
        panic!("a refusal")
    };
    assert_eq!((at, not_tried), (ips(&[four]), ips(&[six])));
    // curl 7 leaves out where it connected from, and names an IPv6 address with no brackets.
    let old = format!(
        "*   Trying {six}...\n* connect to {six} port 80 failed: Connection refused\n{END}"
    );
    assert!(matches!(read(&[six], 7, &old), Failure::Refused { .. }));
}

#[test]
fn the_credit_names_where_it_was_refused_and_what_was_not_tried() {
    let scope = |failure: Failure| {
        let mut s = site(&[
            ("https://example.test/", ok(&[])),
            (
                "http://example.test/",
                Answer {
                    revocation: None,
                    status: 0,
                    headers: Vec::new(),
                    failure: Some(failure),
                },
            ),
        ]);
        run(&mut s, &target())
            .verified
            .into_iter()
            .find(|v| v.check_id == PLAIN_HTTP_SERVED.rule_id)
            .map(|v| v.scope)
    };
    let all = scope(refused_at(&["203.0.113.7", "203.0.113.8"], &[])).expect("credited");
    assert!(
        all.contains("refused the connection at 203.0.113.7 and 203.0.113.8"),
        "{all}"
    );
    assert!(
        all.contains("a firewall between this computer and the site"),
        "{all}"
    );
    assert!(!all.contains("not tried"), "{all}");
    let some = scope(refused_at(&["203.0.113.7"], &["2001:db8::7"])).expect("credited");
    assert!(
        some.contains("its other address, 2001:db8::7, was not tried"),
        "{some}"
    );
    // The words alone are no longer enough, whoever says them, and nor is an answer thrown away.
    for failure in [
        Failure::Other("Couldn't connect to server".to_owned()),
        Failure::Other("Connection refused".to_owned()),
        Failure::NotHeld("curl connected to `connection refused`".to_owned()),
    ] {
        assert_eq!(scope(failure.clone()), None, "{failure:?}");
    }
}

/// The curl this computer has, asked for a port nothing listens on.
#[test]
fn this_computer_s_curl_says_refused_in_words_this_reads() {
    if !Curl::available() {
        assert!(
            std::env::var_os("CI").is_none(),
            "the computers that run CI have curl"
        );
        eprintln!("not asked: there is no curl here");
        return;
    }
    let port = std::net::TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap()
        .port();
    let target = read_target(&format!("https://example.test:{port}/")).unwrap();
    let mut curl = Curl::held_to(&target, &ips(&["127.0.0.1"]));
    let answer = curl.get(&format!("http://example.test:{port}/"), true);
    let Some(Failure::Refused { words, at, .. }) = &answer.failure else {
        panic!("{answer:?}")
    };
    assert_eq!(at, &ips(&["127.0.0.1"]));
    assert!(
        words.contains("Failed to connect") && !words.contains('*'),
        "{words}"
    );
}
