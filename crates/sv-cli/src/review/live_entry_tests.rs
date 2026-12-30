//! An entry about one of `cv live`'s findings (backlog 1032): the person is shown what the finding says, only when those
//! words make the entry's own fingerprint, and what they record is sealed as `cv` checks it.

use super::tests::{HEAD, Scratch, WHY, with_app};

const RULE: &str = "cv.cloudflare-old-tls-accepted";
const PLACE: &str = "dash.cloudflare.com shop.dev settings: Edge Certificates";
const ACCOUNT: &str = "dash.cloudflare.com shop.dev";
const SAYS: &str = "Cloudflare accepts TLS 1.1 from visitors to shop.dev.";

/// The app with the AI coding tool's proposal about the finding that says `SAYS`, and `cv live`'s report of `account`
/// beside it, whose finding, listed under `aside` or not, says `says`.
fn app(name: &str, account: &str, says: &str, aside: bool) -> Scratch {
    let s = Scratch::new(name);
    let named = sv_check::review::live_fingerprint(ACCOUNT, RULE, PLACE, SAYS);
    with_app(
        &s,
        &format!(
            "{HEAD}\n[[finding-review]]\nrule = \"{RULE}\"\nfile = \"{PLACE}\"\nfingerprint = \"{named}\"\n\
             verdict = \"false-alarm\"\nwhy = \"{WHY}\"\nby = \"ai-tool\"\n"
        ),
    );
    let finding =
        serde_json::json!({"rule_id": RULE, "location": {"file": PLACE}, "description": says});
    let (counted, set_aside) = if aside {
        (vec![], vec![serde_json::json!({ "finding": finding })])
    } else {
        (vec![finding], vec![])
    };
    let report = serde_json::json!({
        "live": {"account": account, "evidence": {"findings": counted}}, "set_aside": set_aside,
    });
    let folder = s.app().join(sv_frameworks::names::LIVE_REPORT_DIR);
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(folder.join("report.json"), report.to_string()).unwrap();
    s
}

const SHOWN: &str = "What `cv live` found:";
const NOT_SHOWN: &str = "What it says cannot be shown here";

#[test]
fn the_person_reads_what_the_finding_says_and_what_they_would_be_saying_of_it() {
    for aside in [false, true] {
        let s = app(&format!("live-shown-{aside}"), ACCOUNT, SAYS, aside);
        let out = s.run("\n").1;
        for said in [
            &format!("{SHOWN} {SAYS}"),
            &format!("Account: {ACCOUNT}"),
            &format!("Setting: {PLACE}"),
            "the setting is fine as it is",
            "you looked at the setting, it is no problem as it is",
            "or until the setting changes",
            WHY,
        ] {
            assert!(out.contains(said), "{said}: {out}");
        }
        assert!(!out.contains("to find the line"), "{out}");
        assert!(!out.contains("No line of the file"), "{out}");
    }
}

/// Words changed in the report, by the tool that wrote the proposal or anyone, are never what the person reads.
#[test]
fn words_that_do_not_make_the_entrys_fingerprint_are_not_shown() {
    for (name, account, says) in [
        (
            "live-says",
            ACCOUNT,
            "Cloudflare accepts TLS 1.2 and up, which is safe.",
        ),
        ("live-account", "dash.cloudflare.com test.dev", SAYS),
    ] {
        let out = app(name, account, says, false).run("\n").1;
        assert!(out.contains(NOT_SHOWN), "{out}");
        assert!(
            out.contains("nothing with this entry's fingerprint"),
            "{out}"
        );
        assert!(!out.contains(SHOWN) && !out.contains(says), "{out}");
    }
    let s = app("live-none", ACCOUNT, SAYS, false);
    std::fs::remove_dir_all(s.app().join(sv_frameworks::names::LIVE_REPORT_DIR)).unwrap();
    let out = s.run("\n").1;
    assert!(
        out.contains(NOT_SHOWN) && out.contains("security.md"),
        "{out}"
    );
}

#[test]
fn what_is_recorded_keeps_the_fingerprint_and_carries_a_seal_that_holds() {
    let s = app("live-record", ACCOUNT, SAYS, false);
    let (result, out) = s.run("Sam Lee\nyes\n");
    result.unwrap();
    assert!(out.contains("Recorded as Sam Lee's decision"), "{out}");
    let manifest = sv_manifest::Manifest::load(&s.app().join("stackvet.toml")).unwrap();
    let entry = &manifest.finding_review[0];
    assert_eq!(
        entry.fingerprint,
        sv_check::review::live_fingerprint(ACCOUNT, RULE, PLACE, SAYS)
    );
    let fields = sv_check::seal::finding_review_fields(entry);
    s.checker()
        .check(entry.seal.as_deref(), &sv_check::seal::as_strs(&fields))
        .expect("the seal holds");
}
