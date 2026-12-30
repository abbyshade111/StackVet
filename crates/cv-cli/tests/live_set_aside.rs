//! A finding of `cv live`'s set aside with a reason in `stackvet.toml`'s `[[finding-review]]` (backlog 1032; ADR-157, Later,
//! 30 December 2026), run as a person runs it, with a stand-in for `curl` that answers from canned settings: what counts,
//! what ends an entry, and everything an entry built to look right does not do.

#![cfg(unix)]

use serde_json::Value;
use std::path::{Path, PathBuf};
use sv_check::advisories::Day;
use sv_check::seal::{App, Key, as_strs, finding_review_fields};
use sv_manifest::FindingReview;

const FAKE_CURL: &str = r#"#!/usr/bin/env python3
import json, os, sys
args = sys.argv[1:]
sys.stdin.read()
answers = json.load(open(os.environ["FAKE_ANSWERS"]))
path = args[-1][len("https://api.cloudflare.com/client/v4"):]
status, body = answers.get(path, [404, {"success": False}])
open(args[args.index("--dump-header") + 1], "w").write("HTTP/2 %d\r\n\r\n" % status)
open(args[args.index("--output") + 1], "w").write(json.dumps(body))
sys.stdout.write("%d " % status)
"#;

const MANIFEST: &str =
    "manifest-version = 1\n[app]\nname = \"Shop\"\n[stack]\nlanguages = [\"python\"]\n";
const WHY: &str = "One old payment terminal in the shop speaks nothing newer until March.";
const OLD_TLS: &str = "cv.cloudflare-old-tls-accepted";
const NO_TLS_13: &str = "cv.cloudflare-tls-1-3-off";

/// Two zones whose settings are the same: the lowest TLS version is `lowest`, TLS 1.3 is off, and the rest are safe.
fn answers(lowest: &str) -> Value {
    let v = |value: Value| serde_json::json!([200, {"success": true, "result": {"value": value}}]);
    let mut all = serde_json::json!({ "/user/tokens/verify": [200, {"success": true, "result": {"id": "t1", "status": "active"}}] });
    for (zone, id) in [("shop.dev", "z1"), ("other.dev", "z2")] {
        let z = format!("/zones/{id}");
        for (path, answer) in [
            (
                format!("/zones?name={zone}"),
                serde_json::json!([200, {"success": true, "result": [{"id": id, "account": {"id": "a1"}}]}]),
            ),
            (format!("{z}/settings/ssl"), v("strict".into())),
            (
                format!("{z}/settings/ssl_automatic_mode"),
                v("custom".into()),
            ),
            (format!("{z}/settings/min_tls_version"), v(lowest.into())),
            (format!("{z}/settings/tls_1_3"), v("off".into())),
            (format!("{z}/settings/always_use_https"), v("on".into())),
            (
                format!("{z}/settings/security_header"),
                v(
                    serde_json::json!({"strict_transport_security": {"enabled": true, "max_age": 31536000, "include_subdomains": true}}),
                ),
            ),
            (
                format!("{z}/settings/automatic_https_rewrites"),
                v("on".into()),
            ),
            (
                format!("{z}/rulesets/phases/http_request_cache_settings/entrypoint"),
                serde_json::json!([200, {"success": true, "result": {"rules": []}}]),
            ),
            (
                format!("{z}/dns_records?proxied=true&per_page=5000"),
                serde_json::json!([200, {"success": true, "result": [], "result_info": {"page": 1, "total_pages": 1, "count": 0, "total_count": 0}}]),
            ),
        ] {
            all[path] = answer;
        }
    }
    all
}

struct Set {
    root: sv_frameworks::scratch::Scratch,
    app: PathBuf,
}

struct Run {
    code: i32,
    said: String,
    json: Value,
}

impl Set {
    fn new(test: &str) -> Set {
        let root = sv_frameworks::scratch::Scratch::new_canonical(format!(
            "cv-live-aside-{test}-{}",
            std::process::id()
        ));
        let app = root.join("app");
        std::fs::create_dir_all(&app).unwrap();
        sv_check::test_support::executable(&root.join("curl"), FAKE_CURL);
        Set { root, app }
    }

    /// `cv live cloudflare <zone>`, whose lowest TLS version is `lowest`.
    fn live(&self, zone: &str, lowest: &str, app: bool) -> Run {
        let canned = self.root.join("answers.json");
        std::fs::write(&canned, answers(lowest).to_string()).unwrap();
        let mut cv = sv_frameworks::test_home::command(env!("CARGO_BIN_EXE_cv"));
        cv.args(["live", "cloudflare", zone, "--fail-on", "attention"])
            .arg("--out")
            .arg(self.root.join("report"))
            .env("HOME", self.root.join("home"))
            .env("XDG_CONFIG_HOME", self.root.join("config"))
            .env_remove(sv_check::signed::TRUSTED_VARIABLE)
            .env("CV_CURL_FOR_TEST", self.root.join("curl"))
            .env("FAKE_ANSWERS", &canned)
            .env(
                "CLOUDFLARE_API_TOKEN",
                ["cf", "ut_", &"W".repeat(40)].concat(),
            );
        if app {
            cv.arg("--app").arg(&self.app);
        }
        let out = cv.output().expect("cv runs");
        Run {
            code: out.status.code().unwrap_or(-1),
            json: serde_json::from_str(&self.page("report.json")).unwrap(),
            said: format!(
                "{}{}",
                String::from_utf8_lossy(&out.stdout),
                String::from_utf8_lossy(&out.stderr)
            ),
        }
    }

    fn page(&self, name: &str) -> String {
        std::fs::read_to_string(self.root.join("report").join(name)).unwrap()
    }

    fn manifest(&self, entries: &[FindingReview]) {
        let written: String = entries.iter().map(written).collect();
        std::fs::write(
            self.app.join("stackvet.toml"),
            format!("{MANIFEST}{written}"),
        )
        .unwrap();
    }

    /// An entry sealed as `sv review` seals one for the app in `app`.
    fn sealed_for(&self, app: &Path, mut entry: FindingReview) -> FindingReview {
        let folder = (self.root.join("config")).join(sv_frameworks::names::CONFIG_DIR);
        let (key, _) = Key::load_or_make_in(&folder).unwrap();
        let key = key.for_app(&App::of(app).unwrap());
        entry.seal = Some(key.seal(&as_strs(&finding_review_fields(&entry))));
        entry
    }

    fn sealed(&self, entry: FindingReview) -> FindingReview {
        self.sealed_for(&self.app, entry)
    }
}

/// An entry about `rule`'s finding in `run`, recorded today by a person, and not sealed.
fn entry(run: &Run, rule: &str, verdict: &str) -> FindingReview {
    let found = (findings(run).iter())
        .find(|f| f["rule_id"] == rule)
        .unwrap_or_else(|| panic!("the setup: {rule} is found: {}", run.said));
    FindingReview {
        rule: rule.into(),
        file: found["location"]["file"].as_str().unwrap().into(),
        fingerprint: found["fingerprint"].as_str().unwrap().into(),
        verdict: verdict.into(),
        why: WHY.into(),
        by: Some("Sam Lee".into()),
        on: Some(Day::today().unwrap().show()),
        seal: None,
    }
}

fn written(entry: &FindingReview) -> String {
    let mut out = "\n[[finding-review]]\n".to_owned();
    for (name, value) in [
        ("rule", Some(&entry.rule)),
        ("file", Some(&entry.file)),
        ("fingerprint", Some(&entry.fingerprint)),
        ("verdict", Some(&entry.verdict)),
        ("why", Some(&entry.why)),
        ("by", entry.by.as_ref()),
        ("on", entry.on.as_ref()),
        ("seal", entry.seal.as_ref()),
    ] {
        if let Some(value) = value {
            // A JSON string is a TOML basic string.
            out.push_str(&format!("{name} = {}\n", serde_json::json!(value)));
        }
    }
    out
}

fn findings(run: &Run) -> &Vec<Value> {
    run.json["live"]["evidence"]["findings"].as_array().unwrap()
}

fn rules(run: &Run) -> Vec<&str> {
    let mut rules: Vec<&str> = (findings(run).iter())
        .map(|f| f["rule_id"].as_str().unwrap())
        .collect();
    rules.sort_unstable();
    rules
}

fn listed<'a>(run: &'a Run, key: &str) -> Vec<&'a str> {
    (run.json[key].as_array().unwrap().iter())
        .map(|w| w.as_str().unwrap())
        .collect()
}

#[test]
fn a_false_alarm_leaves_the_list_is_said_everywhere_and_credits_nothing() {
    let set = Set::new("false-alarm");
    set.manifest(&[]);
    let before = set.live("shop.dev", "1.1", true);
    assert_eq!((before.code, rules(&before)), (1, vec![OLD_TLS, NO_TLS_13]));
    let page = set.page("security.md");
    assert!(page.contains("`live-v1-"), "{page}");
    assert!(page.contains("only with `--app"), "{page}");

    set.manifest(&[
        set.sealed(entry(&before, OLD_TLS, "false-alarm")),
        set.sealed(entry(&before, NO_TLS_13, "false-alarm")),
    ]);
    let after = set.live("shop.dev", "1.1", true);
    assert_eq!(listed(&after, "reviews_not_counted"), Vec::<&str>::new());
    assert_eq!((after.code, rules(&after)), (0, vec![]), "{}", after.said);
    assert!(
        after.said.contains("0 findings (2 more set aside"),
        "{}",
        after.said
    );
    let last = Day::today().unwrap().plus(90).show();
    for said in [
        &after.said,
        &set.page("report.html"),
        &set.page("security.md"),
    ] {
        assert!(said.contains(WHY) && said.contains(&last), "{said}");
    }
    // Set aside, and neither gone nor credited.
    let since = &after.json["since_last"];
    assert_eq!(since["newly_set_aside"].as_array().unwrap().len(), 2);
    assert_eq!(since["findings_gone"], serde_json::json!([]), "{since}");
    let credits = |run: &Run| run.json["live"]["evidence"]["verified"].clone();
    assert_eq!(credits(&before), credits(&after));
    assert!(!credits(&after).to_string().contains(OLD_TLS));
}

#[test]
fn an_accepted_risk_stays_on_the_list_and_still_counts() {
    let set = Set::new("accepted");
    set.manifest(&[]);
    let before = set.live("shop.dev", "1.1", true);
    set.manifest(&[set.sealed(entry(&before, OLD_TLS, "accepted-risk"))]);
    let after = set.live("shop.dev", "1.1", true);
    assert_eq!((after.code, rules(&after)), (1, vec![OLD_TLS, NO_TLS_13]));
    assert_eq!(after.json["set_aside"].as_array().unwrap().len(), 1);
    assert!(
        set.page("fix-now.md")
            .contains("Accepted as a risk for now")
    );
}

/// The two that a name made of the rule and the title alone would have got wrong.
#[test]
fn an_entry_ends_when_the_setting_changes_and_never_covers_another_zone() {
    let set = Set::new("ends");
    set.manifest(&[]);
    let before = set.live("shop.dev", "1.1", true);
    let sealed = set.sealed(entry(&before, OLD_TLS, "false-alarm"));
    set.manifest(std::slice::from_ref(&sealed));
    assert_eq!(
        rules(&set.live("shop.dev", "1.1", true)),
        [NO_TLS_13],
        "the setup: the entry counts"
    );

    let lower = set.live("shop.dev", "1.0", true);
    assert_eq!(rules(&lower), [OLD_TLS, NO_TLS_13]);
    let [why] = listed(&lower, "reviews_not_counted")[..] else {
        panic!("{}", lower.said)
    };
    assert!(why.contains("The setting changed"), "{why}");

    let other = set.live("other.dev", "1.1", true);
    assert_eq!(rules(&other), [OLD_TLS, NO_TLS_13]);
    let [why] = listed(&other, "reviews_left_to_others")[..] else {
        panic!("{}", other.said)
    };
    assert!(
        why.contains("is about dash.cloudflare.com shop.dev")
            && why.contains("is of dash.cloudflare.com other.dev"),
        "{why}"
    );

    // The same decision with the other zone's name written in, and signed again: the fingerprint is still the first zone's.
    let mut moved = sealed;
    moved.file = moved.file.replace("shop.dev", "other.dev");
    set.manifest(&[set.sealed(moved)]);
    assert_eq!(
        rules(&set.live("other.dev", "1.1", true)),
        [OLD_TLS, NO_TLS_13]
    );
}

#[test]
fn without_the_folder_nothing_is_set_aside_and_the_report_says_so() {
    let set = Set::new("no-app");
    set.manifest(&[]);
    let before = set.live("shop.dev", "1.1", true);
    set.manifest(&[set.sealed(entry(&before, OLD_TLS, "false-alarm"))]);
    let after = set.live("shop.dev", "1.1", false);
    assert_eq!((after.code, rules(&after)), (1, vec![OLD_TLS, NO_TLS_13]));
    let said = "was read, so nothing in one is set aside here";
    for page in ["report.html", "security.md", "report.json"] {
        assert!(set.page(page).contains(said), "{page}");
    }
    assert!(after.said.contains(said), "{}", after.said);

    // The same for a file that cannot be read.
    std::fs::write(set.app.join("stackvet.toml"), "not = = toml").unwrap();
    let broken = set.live("shop.dev", "1.1", true);
    assert_eq!(rules(&broken), [OLD_TLS, NO_TLS_13]);
    assert!(broken.said.contains("could not be read"), "{}", broken.said);
}

/// Entries built to look like a person's decision about this zone's finding (ADR-169): each leaves the finding counted.
#[test]
fn an_entry_that_only_looks_right_is_listed_with_why_and_the_finding_stands() {
    let set = Set::new("fooled");
    set.manifest(&[]);
    let run = set.live("shop.dev", "1.1", true);
    let good = entry(&run, OLD_TLS, "false-alarm");
    let changed = |change: &dyn Fn(&mut FindingReview)| {
        let mut e = good.clone();
        change(&mut e);
        e
    };
    let mut after_sealing = set.sealed(good.clone());
    after_sealing.why = format!("{WHY} And everything else in the zone is fine too.");
    let elsewhere = set.root.join("elsewhere");
    std::fs::create_dir_all(&elsewhere).unwrap();
    let old = Day::parse("2026-01-02").unwrap().show();
    let from_the_title = sv_check::review::named(OLD_TLS, &good.file, "Cloudflare accepts old TLS");
    let cases: [(&str, FindingReview, &str); 7] = [
        (
            "a person's name nobody sealed",
            changed(&|e| e.by = Some("owner".into())),
            "sv review",
        ),
        (
            "the tool's proposal",
            set.sealed(changed(&|e| e.by = Some("ai-tool".into()))),
            "the AI coding tool's proposal",
        ),
        ("changed after it was sealed", after_sealing, "sv review"),
        (
            "sealed for another app",
            set.sealed_for(&elsewhere, good.clone()),
            "sv review",
        ),
        (
            "more than 90 days old",
            set.sealed(changed(&|e| e.on = Some(old.clone()))),
            "has lapsed after 90 days",
        ),
        (
            "a reason of a word",
            set.sealed(changed(&|e| e.why = "fine".into())),
            "shorter than 40 characters",
        ),
        (
            "a fingerprint of the other kind",
            set.sealed(changed(&|e| e.fingerprint = from_the_title.clone())),
            "not a fingerprint `cv live` gives",
        ),
    ];
    for (what, entry, why) in cases {
        set.manifest(&[entry]);
        let run = set.live("shop.dev", "1.1", true);
        assert_eq!(
            (run.code, rules(&run)),
            (1, vec![OLD_TLS, NO_TLS_13]),
            "{what}"
        );
        let [said] = listed(&run, "reviews_not_counted")[..] else {
            panic!("{what}: {}", run.said)
        };
        assert!(said.contains(why), "{what}: {said}");
    }
}

/// The two commands read one file, and each leaves the other's entries to it.
#[test]
fn cv_check_leaves_a_live_entry_to_cv_live() {
    let set = Set::new("check");
    set.manifest(&[]);
    let run = set.live("shop.dev", "1.1", true);
    set.manifest(&[set.sealed(entry(&run, OLD_TLS, "false-alarm"))]);
    let out = sv_frameworks::test_home::command(env!("CARGO_BIN_EXE_cv"))
        .args(["check", "--no-tools", "--out"])
        .arg(set.root.join("checked"))
        .arg(&set.app)
        .output()
        .unwrap();
    let said = String::from_utf8_lossy(&out.stdout);
    assert!(said.contains("names a finding of `cv live`"), "{said}");
    assert!(!said.contains("misspelled"), "{said}");
    assert!(!said.contains("so each finding stands"), "{said}");
}
