//! The zone's proxied DNS records, and what the SSL/TLS mode guards (backlog 0739): a zone with a server behind a
//! proxied record, one with none (a Worker's), one with records cv cannot place or did not read in full, and one whose
//! records were refused. A record's name and address are never kept.

use super::*;
use crate::cloudflare::cloudflare_tests::{Fake, user_token, whole};
use crate::cloudflare::{Points, Zone, points, read};

const DNS: &str = "/zones/z1/dns_records?proxied=true&per_page=5000";

fn records(list: &[(&str, &str, bool)], total_pages: u64) -> String {
    let items: Vec<String> = list
        .iter()
        .enumerate()
        .map(|(i, (kind, content, proxied))| {
            format!(r#"{{"type":"{kind}","content":"{content}","proxied":{proxied},"name":"host{i}.stackvet.dev"}}"#)
        })
        .collect();
    format!(
        r#"{{"success":true,"result":[{}],"result_info":{{"page":1,"total_pages":{total_pages},"count":{n},"total_count":{n}}}}}"#,
        items.join(","),
        n = list.len()
    )
}

fn judged(ssl: &str, dns: Option<(u16, String)>) -> (Evidence, Reading) {
    let mut fake: Fake = whole().ok(
        "/zones/z1/settings/ssl",
        &format!(r#"{{"success":true,"result":{{"id":"ssl","value":"{ssl}"}}}}"#),
    );
    if let Some((status, body)) = dns {
        fake = fake.answer(DNS, status, &body);
    }
    let reading = read(
        &Zone::parse("stackvet.dev").unwrap(),
        &user_token(),
        &mut fake,
    );
    (judge(&reading), reading)
}

fn origin_rules(e: &Evidence) -> (usize, usize, Vec<String>) {
    let ids = [ORIGIN_UNENCRYPTED.id, ORIGIN_UNCHECKED.id];
    (
        e.findings
            .iter()
            .filter(|f| ids.contains(&f.rule_id.as_str()))
            .count(),
        e.verified
            .iter()
            .filter(|v| ids.contains(&v.check_id.as_str()))
            .count(),
        e.not_assessed
            .iter()
            .filter(|n| ids.contains(&n.rule_id.as_str()))
            .map(|n| n.why.clone())
            .collect(),
    )
}

#[test]
fn each_record_is_placed_by_its_type_and_address() {
    assert_eq!(points("CNAME", "app.example.net"), Points::Server);
    assert_eq!(points("A", "203.0.113.7"), Points::Server);
    assert_eq!(points("AAAA", "2001:db8::1"), Points::Server);
    // Cloudflare's originless placeholders, and the rest of their ranges.
    for (kind, content) in [
        ("A", "192.0.2.0"),
        ("A", "192.0.2.1"),
        ("AAAA", "100::"),
        ("AAAA", "100::1"),
    ] {
        assert_eq!(
            points(kind, content),
            Points::Placeholder,
            "{kind} {content}"
        );
    }
    assert_eq!(points("A", "192.0.3.1"), Points::Server);
    assert_eq!(points("A", "not an address"), Points::NotPlaced);
    assert_eq!(points("MX", "mail.example.net"), Points::NotPlaced);
}

#[test]
fn the_reader_counts_proxied_records_only_and_keeps_no_address() {
    let body = records(
        &[
            ("A", "203.0.113.7", true),
            ("AAAA", "100::", true),
            ("CNAME", "x.example.net", true),
            ("A", "198.51.100.9", false),
        ],
        1,
    );
    let (_, reading) = judged("full", Some((200, body)));
    let o = reading
        .settings
        .origins
        .clone()
        .expect("the records were read");
    assert_eq!(
        (
            o.proxied,
            o.to_a_server,
            o.placeholders,
            o.not_placed,
            o.all_read
        ),
        (3, 2, 1, 0, true)
    );
    let kept = serde_json::to_string(&reading).unwrap();
    for leaked in ["203.0.113.7", "x.example.net", "host0.stackvet.dev"] {
        assert!(!kept.contains(leaked), "{leaked} was kept");
    }
    assert!(
        reading
            .requests
            .iter()
            .any(|r| r.path.contains("dns_records")),
        "the request is listed"
    );
}

#[test]
fn a_server_behind_a_proxied_record_keeps_the_finding_and_says_how_many() {
    let (e, _) = judged(
        "full",
        Some((
            200,
            records(
                &[("A", "203.0.113.7", true), ("CNAME", "x.example.net", true)],
                1,
            ),
        )),
    );
    let (found, credited, _) = origin_rules(&e);
    assert_eq!(
        (found, credited),
        (1, 1),
        "Full: encrypted (credit), unchecked (finding)"
    );
    let f = e
        .findings
        .iter()
        .find(|f| f.rule_id == ORIGIN_UNCHECKED.id)
        .unwrap();
    assert!(
        f.description
            .contains("2 proxied DNS records send requests on to a server"),
        "{}",
        f.description
    );
    let (e, _) = judged(
        "flexible",
        Some((200, records(&[("A", "203.0.113.7", true)], 1))),
    );
    assert!(
        e.findings
            .iter()
            .any(|f| f.rule_id == ORIGIN_UNENCRYPTED.id)
    );
}

#[test]
fn a_zone_with_no_server_is_neither_a_finding_nor_a_credit_in_any_mode() {
    for dns in [
        records(&[], 1),
        records(&[("AAAA", "100::", true), ("A", "192.0.2.0", true)], 1),
    ] {
        for mode in ["off", "flexible", "full", "strict"] {
            let (e, _) = judged(mode, Some((200, dns.clone())));
            let (found, credited, why) = origin_rules(&e);
            assert_eq!((found, credited), (0, 0), "{mode}: {e:#?}");
            assert_eq!(why.len(), 2, "{mode}: both rules say why");
            assert!(
                why.iter().all(|w| w.contains("guards no connection")),
                "{why:?}"
            );
        }
    }
}

#[test]
fn records_not_placed_or_not_all_read_leave_it_undecided_and_refused_ones_unread() {
    let cases = [
        (
            Some((
                200,
                records(&[("AAAA", "100::", true), ("A", "?", true)], 1),
            )),
            "cannot place",
        ),
        (
            Some((200, records(&[("AAAA", "100::", true)], 2))),
            "more proxied DNS records",
        ),
        (
            Some((
                403,
                r#"{"success":false,"errors":[{"code":10000,"message":"Authentication error"}]}"#
                    .to_owned(),
            )),
            "were not read",
        ),
        (
            Some((500, r#"{"success":false,"errors":[]}"#.to_owned())),
            "were not read",
        ),
    ];
    for (dns, says) in cases {
        let (e, reading) = judged("full", dns);
        let f = e
            .findings
            .iter()
            .find(|f| f.rule_id == ORIGIN_UNCHECKED.id)
            .expect("the mode's finding stays, with its words");
        assert!(f.description.contains(says), "{says}: {}", f.description);
        if says == "were not read" {
            assert!(reading.settings.origins.is_none());
            assert!(
                reading.unread.iter().any(|u| u.contains("DNS")),
                "{:?}",
                reading.unread
            );
        }
    }
}
