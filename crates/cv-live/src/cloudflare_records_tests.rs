//! What a zone's records say about mail and certificates (backlog 0901): each record read by its standard's own words,
//! the ones built to look right turned away, and nothing of a record kept but what it says.

use super::*;
use crate::cloudflare::cloudflare_tests::{Fake, user_token, whole};
use crate::cloudflare::{Reading, Zone, read};
use crate::cloudflare_judge::judge;

fn listed(records: &[(&str, &str)]) -> Listed {
    Listed {
        records: records
            .iter()
            .map(|(kind, content)| Record {
                kind: (*kind).to_owned(),
                name: String::new(),
                content: (*content).to_owned(),
                data: Value::Null,
            })
            .collect(),
        all_read: true,
    }
}

fn txt(texts: &[&str]) -> Listed {
    listed(&texts.iter().map(|t| ("TXT", *t)).collect::<Vec<_>>())
}

fn word(says: &Says) -> (&'static str, &str) {
    match says {
        Says::Safe(w) => ("safe", w),
        Says::Unsafe(w) => ("unsafe", w),
        Says::NotKnown(w) => ("not known", w),
    }
}

/// Each case's standing, and a piece of what is said.
fn assert_says(says: &Says, standing: &str, holds: &str, case: &str) {
    let (is, words) = word(says);
    assert!(
        is == standing && words.contains(holds),
        "{case}: {is}: {words}"
    );
}

#[test]
fn a_dmarc_record_is_safe_only_when_it_asks_for_every_forged_message_to_be_refused() {
    let none = listed(&[]);
    for (record, standing, holds) in [
        (
            "v=DMARC1; p=reject; rua=mailto:x@example.net",
            "safe",
            "`p=reject`",
        ),
        ("v=DMARC1;p=quarantine", "safe", "`p=quarantine`"),
        (
            "v = DMARC1 ; P = Reject ; pct=100; t=n; sp=reject",
            "safe",
            "`p=reject`",
        ),
        ("\"v=DMARC1; p=re\" \"ject\"", "safe", "`p=reject`"),
        (
            "v=DMARC1; p=none; rua=mailto:x@example.net",
            "unsafe",
            "`p=none`",
        ),
        // Built to look right: a strict policy that is not applied, or not to everything.
        ("v=DMARC1; p=reject; t=y", "unsafe", "marked as a test"),
        ("v=DMARC1; p=reject; pct=0", "unsafe", "`pct=0`"),
        ("v=DMARC1; p=reject; sp=none", "unsafe", "every subdomain"),
        ("v=DMARC1; p=reject; np=none", "unsafe", "do not exist"),
        ("v=DMARC1; p=rejected", "unsafe", "not a policy"),
        ("v=DMARC1; p=reject; sp=block", "unsafe", "not a policy"),
        ("v=DMARC1; rua=mailto:x@example.net", "unsafe", "no policy"),
        ("v=DMARC1; p=reject; p=none", "not known", "more than once"),
        // Not DMARC records at all: the version is in capitals, first, and ended.
        ("v=dmarc1; p=reject", "unsafe", "no DMARC record"),
        ("p=reject; v=DMARC1", "unsafe", "no DMARC record"),
        ("v=DMARC1 p=reject", "unsafe", "no DMARC record"),
        ("v=DMARC10; p=reject", "unsafe", "no DMARC record"),
    ] {
        assert_says(
            &dmarc("a.test", &txt(&[record]), Some(&none)),
            standing,
            holds,
            record,
        );
    }
    let two = txt(&["v=DMARC1; p=reject", "v=DMARC1; p=reject"]);
    assert_says(
        &dmarc("a.test", &two, Some(&none)),
        "unsafe",
        "ignores them all",
        "two",
    );
}

#[test]
fn a_missing_dmarc_record_is_a_finding_only_when_nothing_else_could_answer() {
    let none = listed(&[]);
    assert_says(
        &dmarc("a.test", &none, Some(&none)),
        "unsafe",
        "no DMARC record",
        "none",
    );
    assert_says(
        &dmarc("app.a.test", &none, Some(&none)),
        "not known",
        "larger domain",
        "below",
    );
    let wild = listed(&[("CNAME", "x.test")]);
    assert_says(
        &dmarc("a.test", &none, Some(&wild)),
        "not known",
        "may answer",
        "wildcard",
    );
    // An address at the wildcard answers no question about text.
    let address = listed(&[("A", "203.0.113.7")]);
    assert_says(
        &dmarc("a.test", &none, Some(&address)),
        "unsafe",
        "no DMARC record",
        "address",
    );
    assert_says(
        &dmarc("a.test", &none, None),
        "not known",
        "was not read",
        "wildcard unread",
    );
    for kind in ["CNAME", "NS"] {
        let kept = listed(&[(kind, "x.test")]);
        assert_says(
            &dmarc("a.test", &kept, Some(&none)),
            "not known",
            "another name",
            kind,
        );
    }
    let part = Listed {
        all_read: false,
        ..listed(&[])
    };
    assert_says(
        &dmarc("a.test", &part, Some(&none)),
        "not known",
        "more records",
        "part",
    );
}

#[test]
fn an_spf_record_that_lets_everyone_in_is_found_however_it_says_so() {
    for (record, open, open_holds, settled, settled_holds) in [
        ("v=spf1 -all", "safe", "", "safe", "`-all`"),
        (
            "V=SPF1 a mx ip4:203.0.113.0/24 ~ALL",
            "safe",
            "",
            "safe",
            "`~all`",
        ),
        (
            "v=spf1 include:_spf.x.test ~all",
            "safe",
            "were not read",
            "safe",
            "`~all`",
        ),
        (
            "\"v=spf1 include:_spf.x.test\" \" -all\"",
            "safe",
            "",
            "safe",
            "`-all`",
        ),
        ("v=spf1 ?all", "safe", "", "unsafe", "`?all`"),
        ("v=spf1 a mx", "safe", "", "unsafe", "no `all`"),
        (
            "v=spf1 +all",
            "unsafe",
            "every server",
            "not known",
            "on its own",
        ),
        (
            "v=spf1 all",
            "unsafe",
            "every server",
            "not known",
            "on its own",
        ),
        // Built to look right: a strict end that is never reached, or that everyone passes before.
        ("v=spf1 all -all", "unsafe", "every server", "not known", ""),
        (
            "v=spf1 ip4:0.0.0.0/0 -all",
            "unsafe",
            "`/0`",
            "safe",
            "`-all`",
        ),
        (
            "v=spf1 ip4:0.0.0.0/1 ip4:128.0.0.0/1 -all",
            "unsafe",
            "`/1`",
            "safe",
            "",
        ),
        ("v=spf1 ip6:::/0 -all", "unsafe", "`/0`", "safe", ""),
        ("v=spf1 a/0 -all", "unsafe", "`/0`", "safe", ""),
        ("v=spf1 mx:x.test/24//0 -all", "unsafe", "`/0`", "safe", ""),
        (
            "v=spf1 exists:x.test -all",
            "not known",
            "every server or none",
            "safe",
            "",
        ),
        (
            "v=spf1 exists:%{i}._spf.x.test -all",
            "safe",
            "",
            "safe",
            "",
        ),
        // A wide range that is refused, or comes after the end, lets nobody in.
        ("v=spf1 -ip4:0.0.0.0/0 -all", "safe", "", "safe", ""),
        ("v=spf1 -all ip4:0.0.0.0/0", "safe", "", "safe", ""),
        // Another domain's record decides, unless there is an `all`.
        (
            "v=spf1 redirect=_spf.x.test",
            "not known",
            "another domain's",
            "not known",
            "another domain's",
        ),
        ("v=spf1 redirect=_spf.x.test -all", "safe", "", "safe", ""),
        (
            "v=spf1 ?ip4:0.0.0.0/0 -all",
            "safe",
            "",
            "unsafe",
            "says nothing about a server in it",
        ),
        (
            "v=spf1 redirect=a.test redirect=b.test -all",
            "not known",
            "more than once",
            "not known",
            "",
        ),
        // An error in one term is an error in the whole record.
        (
            "v=spf1 ipv4:203.0.113.7 -all",
            "not known",
            "does not know",
            "not known",
            "",
        ),
        (
            "v=spf1 ip4:203.0.113.7/x -all",
            "not known",
            "does not know",
            "not known",
            "",
        ),
        (
            "v=spf10 -all",
            "not known",
            "no one SPF record",
            "unsafe",
            "no SPF record",
        ),
        (
            "spf2.0/pra -all",
            "not known",
            "",
            "unsafe",
            "no SPF record",
        ),
    ] {
        let (is_open, is_settled) = spf(&txt(&[record, "some-site-verification=1"]));
        assert_says(&is_open, open, open_holds, record);
        assert_says(&is_settled, settled, settled_holds, record);
    }
    let (open, settled) = spf(&txt(&["v=spf1 -all", "v=spf1 mx -all"]));
    assert_says(&open, "not known", "no one SPF record", "two");
    assert_says(&settled, "unsafe", "2 SPF records", "two");
    // One found among a list that was cut short may not be the only one.
    let part = Listed {
        all_read: false,
        ..txt(&["v=spf1 -all"])
    };
    assert_says(&spf(&part).1, "not known", "more records", "part");
}

/// Public halves made for this test by OpenSSL and thrown away: `openssl genrsa <bits>`, then `openssl rsa -pubout`.
const RSA_512: &str = "MFwwDQYJKoZIhvcNAQEBBQADSwAwSAJBAOlhW6V4uM6RQfyEGjf2ds4YEFqRG8+u/TNopvnxLIsmcoN24Fm+PBPnI40q63nEwFfYo/yeP8dR8DDi3YaxLocCAwEAAQ==";
const RSA_1024: &str = "MIGfMA0GCSqGSIb3DQEBAQUAA4GNADCBiQKBgQDX9LgdjMtyNUW8WNlDtDDVRsQ/hRfGw3PDOVqShRUicxiJaOL5f3rIqlMKE4Lh5sNR+j47ynUO3alHLdzeZE9BC8mD2rk/ix9j+c7R1y4iRvvraAfNwWEk7KBgNGtCHnJPziKnl3g5sTrXLeWtL/ar/4C+ZooODBbHSofSyyj+hwIDAQAB";
pub(crate) const RSA_2048: &str = "MIIBIjANBgkqhkiG9w0BAQEFAAOCAQ8AMIIBCgKCAQEA6Va5cLG8XDt8+iOKgyyBvrAcMgS1KZ4DOghHn5TdbMLT4XkmhJjnRqycjICNjdMKjXtu86tDqyC236I1fJNIcUSTC1drcTByVOuPvJ09hz3GD/wuZEMaGzCIXhdBW4oYttxcUMN+pM20SLNhdQIDP7wsfXCWbWHMDok2bUB3C7+1rEwFBXs0EfuCkr1jX1buzzHn6AcFkXlyOMZYTCGsOcWGsS65N/lPE9scE6GtCEq/0+yQubsSSymiZxNg8UkwBWGnOUaveBGDZSIUJyMfDKrp3YVG1/B5m1XPZ4hWxB/8TA3aF2+K/r/OfPOAOeqV8scmv67yWBvf1qiLgsiNgQIDAQAB";
/// The 1024-bit key again as RFC 6376 has it, with nothing in front (`openssl rsa -RSAPublicKey_out`).
const RSA_1024_BARE: &str = "MIGJAoGBANf0uB2My3I1RbxY2UO0MNVGxD+FF8bDc8M5WpKFFSJzGIlo4vl/esiqUwoTguHmw1H6PjvKdQ7dqUct3N5kT0ELyYPauT+LH2P5ztHXLiJG++toB83BYSTsoGA0a0Ieck/OIqeXeDmxOtct5a0v9qv/gL5mig4MFsdKh9LLKP6HAgMBAAE=";

#[test]
fn an_rsa_keys_length_is_read_from_the_key_itself() {
    for (key, bits) in [
        (RSA_512, 512),
        (RSA_1024, 1024),
        (RSA_2048, 2048),
        (RSA_1024_BARE, 1024),
    ] {
        assert_eq!(rsa_bits(&unbase64(key).unwrap()), Some(bits));
    }
    // Cut short, padded, or not a key: no length, and no panic.
    let whole = unbase64(RSA_1024).unwrap();
    for end in 0..whole.len() {
        assert_eq!(rsa_bits(&whole[..end]), None, "{end}");
    }
    for bad in [
        vec![],
        vec![0x30],
        vec![0x30, 0x84, 1, 1, 1, 1],
        vec![0x30, 3, 2, 1, 0],
    ] {
        assert_eq!(rsa_bits(&bad), None, "{bad:?}");
    }
    // A short key's number with zeros in front of it is still a short key.
    let mut padded = vec![0x30, 0x82, 0x01, 0x01, 0x02, 0x81, 0xFE];
    padded.extend([0u8; 254]);
    padded[260] = 1;
    assert_eq!(rsa_bits(&padded), Some(1));
    for bad in ["A", "AB C", "AB-_", "====A"] {
        assert_eq!(unbase64(bad), None, "{bad}");
    }
    assert_eq!(unbase64("aGk="), Some(b"hi".to_vec()));
    assert_eq!(unbase64("aGk"), Some(b"hi".to_vec()));
}

#[test]
fn a_dkim_key_too_short_or_marked_as_a_test_is_found_and_none_at_all_is_not() {
    let key = |p: &str| format!("v=DKIM1; k=rsa; p={p}");
    let (short, fair, long) = (key(RSA_512), key(RSA_1024), key(RSA_2048));
    // As it is really stored: too long for one piece.
    let pieces = format!("\"{}\" \"{}\"", &long[..200], &long[200..]);
    assert_says(
        &dkim(&txt(&[&pieces])),
        "safe",
        "2048 bits",
        "2048 in two pieces",
    );
    assert_says(
        &dkim(&txt(&[&fair, &long])),
        "safe",
        "shortest RSA key has 1024",
        "two keys",
    );
    assert_says(
        &dkim(&txt(&[&short, &long])),
        "unsafe",
        "1 of its 2 DKIM keys is shorter",
        "512",
    );
    // With no `k`, a key is RSA.
    let bare = format!("p={RSA_512}");
    assert_says(
        &dkim(&txt(&[&bare])),
        "unsafe",
        "(the shortest is 512)",
        "no k",
    );
    let test = format!("{long}; t=s:y");
    assert_says(&dkim(&txt(&[&test])), "unsafe", "marked as a test", "t=y");
    assert_says(&dkim(&txt(&[&format!("{long}; t=s")])), "safe", "", "t=s");
    let small = format!("v=DKIM1; k=ed25519; p={}", "A".repeat(43));
    assert_says(
        &dkim(&txt(&[&small])),
        "safe",
        "none of its 1 DKIM key",
        "ed25519",
    );
    // A short RSA key does not pass for the other kind, and one nobody can read is not called sound.
    let dressed = format!("v=DKIM1; k=ed25519; p={RSA_512}");
    for unread in [
        dressed.as_str(),
        "v=DKIM1; p=not*base64",
        "v=DKIM1; k=new; p=AAAA",
    ] {
        assert_says(
            &dkim(&txt(&[&long, unread])),
            "not known",
            "could not read 1 of its 2",
            unread,
        );
    }
    // Withdrawn keys, and records that are not DKIM keys, are no keys.
    for none in ["v=DKIM1; p=", "v=DKIM2; p=AAAA", "o=~"] {
        assert_says(
            &dkim(&txt(&[none])),
            "not known",
            "publishes no DKIM key",
            none,
        );
    }
    assert_says(
        &dkim(&listed(&[])),
        "not known",
        "publishes no DKIM key",
        "none",
    );
    assert_says(
        &dkim(&listed(&[("CNAME", "k.x.test")])),
        "not known",
        "kept under other names",
        "CNAME",
    );
    let both = listed(&[("CNAME", "k.x.test"), ("TXT", &long)]);
    assert_says(&dkim(&both), "safe", "others are kept", "both");
    let part = Listed {
        all_read: false,
        ..txt(&[&long])
    };
    assert_says(&dkim(&part), "not known", "more records", "part");
}

#[test]
fn caa_limits_nothing_unless_it_names_who_may_issue() {
    let caa_of =
        |contents: &[&str]| listed(&contents.iter().map(|c| ("CAA", *c)).collect::<Vec<_>>());
    for (contents, standing, holds) in [
        (
            &["0 issue \"ca.x.test\""][..],
            "safe",
            "which certificate authorities",
        ),
        (&["0 issue \";\""], "safe", ""),
        (
            &["0 ISSUE \"ca.x.test\"", "0 iodef \"mailto:x@x.test\""],
            "safe",
            "",
        ),
        (&[], "unsafe", "no CAA record"),
        // Records that look like a limit and are none.
        (
            &["0 iodef \"mailto:x@x.test\""],
            "unsafe",
            "name no authority",
        ),
        (&["0 issuewild \"ca.x.test\""], "unsafe", "only wildcard"),
        (&["0 tbs \"x\""], "unsafe", "name no authority"),
        (&["128 tbs \"x\""], "not known", "does not know"),
    ] {
        assert_says(
            &caa("a.test", &caa_of(contents)),
            standing,
            holds,
            &contents.join(", "),
        );
    }
    assert_says(
        &caa("app.a.test", &listed(&[])),
        "not known",
        "larger domain",
        "below",
    );
    let part = Listed {
        all_read: false,
        ..listed(&[])
    };
    assert_says(&caa("a.test", &part), "not known", "more records", "part");
    // Cloudflare also gives a CAA record in parts, which are read first.
    let mut given = caa_of(&["0 iodef \"mailto:x@x.test\""]);
    given.records[0].data = serde_json::json!({"flags": 0, "tag": "issue", "value": "ca.x.test"});
    assert_says(&caa("a.test", &given), "safe", "", "in parts");
}

#[test]
fn dnssec_counts_only_once_it_is_in_force() {
    for (status, standing, holds) in [
        (Some("active"), "safe", "active"),
        (Some("disabled"), "unsafe", "off"),
        (Some("pending"), "unsafe", "not in force yet"),
        (Some("pending-disabled"), "unsafe", "being turned off"),
        (Some("error"), "not known", ""),
        (None, "not known", ""),
    ] {
        assert_says(&dnssec(status), standing, holds, &format!("{status:?}"));
    }
}

const OWN: &str = "/zones/z1/dns_records?name.exact=stackvet.dev&per_page=5000";
const AT_DMARC: &str = "/zones/z1/dns_records?name.exact=_dmarc.stackvet.dev&per_page=5000";

fn answer(records: &[(&str, &str, &str)], pages: u64) -> String {
    let result: Vec<Value> = records
        .iter()
        .map(|(kind, name, content)| serde_json::json!({"type": kind, "name": name, "content": content}))
        .collect();
    serde_json::json!({"success": true, "result": result, "result_info": {"total_pages": pages, "total_count": records.len()}})
        .to_string()
}

fn of(mut fake: Fake) -> Reading {
    read(
        &Zone::parse("stackvet.dev").unwrap(),
        &user_token(),
        &mut fake,
    )
}

/// The rules here that found, credited, or did not assess something, by setting.
fn settled(reading: &Reading) -> [Vec<&'static str>; 3] {
    let e = judge(reading);
    let named = |held: &dyn Fn(&str) -> bool| {
        RULES
            .iter()
            .filter(|r| held(r.id))
            .map(|r| r.setting)
            .collect::<Vec<_>>()
    };
    [
        named(&|id| e.findings.iter().any(|f| f.rule_id == id)),
        named(&|id| e.verified.iter().any(|v| v.check_id == id)),
        named(&|id| e.not_assessed.iter().any(|n| n.rule_id == id)),
    ]
}

#[test]
fn a_zone_is_settled_from_its_own_records_and_nothing_of_them_is_kept() {
    let reading = of(whole());
    let all = ["dmarc", "spf-open", "spf", "dkim", "caa", "dnssec"];
    assert_eq!(settled(&reading), [vec![], all.to_vec(), vec![]]);
    // Every credit is in part and cites nothing, since no requirement speaks of these.
    let e = judge(&reading);
    for v in e
        .verified
        .iter()
        .filter(|v| RULES.iter().any(|r| r.id == v.check_id))
    {
        assert!(v.requirement_ids.is_empty() && v.in_part, "{v:?}");
    }
    let kept = serde_json::to_string(&(&reading.settings, &e)).unwrap();
    for leaked in [
        "mail.example.net",
        "reports@",
        "ca.example.net",
        "sel1",
        RSA_2048,
    ] {
        assert!(!kept.contains(leaked), "{leaked} was kept");
    }
}

#[test]
fn a_record_under_another_name_is_not_read_as_this_ones() {
    // As if Cloudflare had passed over the filter and answered with the whole zone.
    let strict = ("TXT", "_dmarc.other.stackvet.dev", "v=DMARC1; p=reject");
    let reading = of(whole().ok(AT_DMARC, &answer(&[strict], 1)));
    assert_eq!(settled(&reading)[0], ["dmarc"]);
    // The same name in capitals, with a dot at its end, is this one.
    let same = ("TXT", "_DMARC.StackVet.dev.", "v=DMARC1; p=reject");
    let reading = of(whole().ok(AT_DMARC, &answer(&[same], 1)));
    assert!(settled(&reading)[1].contains(&"dmarc"));
    // And a list with more pages than were read finds nothing missing.
    let reading = of(whole().ok(OWN, &answer(&[], 2)));
    assert_eq!(settled(&reading)[2], ["spf-open", "spf", "caa"]);
}

#[test]
fn what_cloudflare_refuses_is_not_assessed_and_says_which_permission_it_needs() {
    let refused = r#"{"success":false,"errors":[{"message":"Authentication error"}]}"#;
    let reading = of(whole()
        .answer(OWN, 403, refused)
        .answer("/zones/z1/dnssec", 403, refused));
    assert_eq!(settled(&reading)[2], ["spf-open", "spf", "caa", "dnssec"]);
    assert_eq!(
        settled(&reading)[1],
        ["dmarc", "dkim"],
        "the rest is still read"
    );
    assert_eq!(reading.unread.len(), 2, "{:?}", reading.unread);
    assert!(
        reading.unread.iter().all(|u| u.contains("DNS > Read")),
        "{:?}",
        reading.unread
    );
    let reading = of(whole().ok(OWN, r#"{"success":true,"result":null}"#));
    assert_eq!(settled(&reading)[2], ["spf-open", "spf", "caa"]);
    assert!(
        reading.unread[0].contains("no list"),
        "{:?}",
        reading.unread
    );
}
