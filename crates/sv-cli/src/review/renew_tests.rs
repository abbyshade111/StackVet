//! ADR-180: an entry signed before is said and offered again from 30 days before it ends, and after; each alone and in
//! full; a check by hand only by being made again; and one left keeps the day it had.

use super::super::tests::{HEAD, LINE, Scratch, WHY};
use super::*;

pub(super) const SAW: &str =
    "Opened two browsers, booked the same seat in both, and one was refused.";
const CHECK: &str = "V12.2.2";

/// The day an entry was signed for it to have `left` days left today; less than none for one that has lapsed.
pub(super) fn signed_with_left(left: i64) -> String {
    let today = Day::today().unwrap();
    let ago = u32::try_from(90 - left).unwrap();
    let on = (0..400)
        .map(|n| Day::parse("2026-01-01").unwrap().plus(n))
        .chain((0..4000).map(|n| Day::parse("2026-12-01").unwrap().plus(n)))
        .find(|d| d.plus(ago) == today)
        .expect("the setup: a day that many before today");
    on.show()
}

/// A scratch app whose signing key is made and trusted, with no entry yet.
pub(super) fn app(name: &str) -> Scratch {
    let s = Scratch::new(name);
    super::super::tests::with_app(&s, HEAD);
    s.run("").0.unwrap();
    s
}

pub(super) fn seal(s: &Scratch, fields: &[String]) -> String {
    let Some(sv_check::signed::Stored::Ready(key)) =
        sv_check::signed::SigningKey::load_from(&s.keys()).unwrap()
    else {
        panic!("the setup: the signing key the first run made, with no passphrase");
    };
    let app = App::of(&s.app()).unwrap();
    key.for_app(&app)
        .seal(&sv_check::seal::as_strs(fields))
        .unwrap()
}

/// A `[[finding-review]]` entry signed as the owner's with `left` days left.
fn risk(s: &Scratch, rule: &str, verdict: &str, left: i64) -> String {
    let mut e = sv_manifest::FindingReview {
        rule: rule.into(),
        file: "app.py".into(),
        fingerprint: sv_check::review::named(rule, "app.py", LINE),
        verdict: verdict.into(),
        why: WHY.into(),
        by: Some("owner".into()),
        on: Some(signed_with_left(left)),
        ..Default::default()
    };
    e.seal = Some(seal(s, &sv_check::seal::finding_review_fields(&e)));
    format!(
        "\n[[finding-review]] # {rule}\nrule = \"{rule}\"\nfile = \"app.py\"\nfingerprint = \"{}\"\nverdict = \
         \"{verdict}\"\nwhy = \"{WHY}\"\nby = \"owner\"\non = \"{}\"\nseal = \"{}\"\n",
        e.fingerprint,
        e.on.unwrap(),
        e.seal.unwrap()
    )
}

/// The owner's check by hand, signed, with `left` days left.
fn check(s: &Scratch, left: i64) -> String {
    let mut h = sv_manifest::HandCheck {
        reviewer: None,
        result: "done".into(),
        on: Some(signed_with_left(left)),
        by: Some("owner".into()),
        how: Some(SAW.into()),
        confirmed: None,
        seal: None,
    };
    h.seal = Some(seal(s, &sv_check::seal::hand_check_fields(CHECK, &h)));
    format!(
        "\n[checked-by-hand.\"{CHECK}\"]\nresult = \"done\"\non = \"{}\"\nby = \"owner\"\nhow = \"{SAW}\"\nseal = \"{}\"\n",
        h.on.unwrap(),
        h.seal.unwrap()
    )
}

/// The AI coding tool's word on `id` in `section`, confirmed by Sam Lee with `left` days left; a check of the tool's own is
/// itself `made` that many days from its end.
fn confirmed(s: &Scratch, section: &str, id: &str, left: i64, made: i64) -> String {
    let design = section == "design";
    let mut c = sv_manifest::Confirmed {
        by: Some("Sam Lee".into()),
        on: Some(signed_with_left(left)),
        how: Some(SAW.into()),
        answer: design.then(|| "yes".into()),
        r#where: None,
        result: (!design).then(|| "done".into()),
        fingerprint: None,
        seal: None,
    };
    c.seal = Some(seal(
        s,
        &sv_check::seal::manifest_confirmation_fields(section, id, &c),
    ));
    let said = if design {
        "answer = \"yes\"".to_owned()
    } else {
        format!(
            "result = \"done\"\non = \"{}\"\nhow = \"{SAW}\"",
            signed_with_left(made)
        )
    };
    format!(
        "\n[{section}.\"{id}\"]\n{said}\nby = \"ai-tool\"\nconfirmed = {{ by = \"Sam Lee\", on = \"{}\", {} = \"{}\", \
         how = \"{SAW}\", seal = \"{}\" }}\n",
        c.on.unwrap(),
        if design { "answer" } else { "result" },
        if design { "yes" } else { "done" },
        c.seal.unwrap()
    )
}

pub(super) fn write(s: &Scratch, entries: &str) {
    std::fs::write(s.app().join("stackvet.toml"), format!("{HEAD}{entries}")).unwrap();
}

pub(super) fn loaded(s: &Scratch) -> sv_manifest::Manifest {
    sv_manifest::Manifest::load(&s.app().join("stackvet.toml")).unwrap()
}

/// What is due, as (its last day, the line about it).
pub(super) fn listed(s: &Scratch) -> Vec<String> {
    let today = Day::today().unwrap();
    due(&s.app(), &loaded(s), &s.checker(), today)
        .iter()
        .map(|d| d.line(today))
        .collect()
}

/// A sitting that answers `at_each` to each entry signed before, in turn, and leaves every other question. The key was
/// made with the app.
pub(super) fn sit(s: &Scratch, at_each: &[&str]) -> String {
    let mut answers: std::collections::VecDeque<String> =
        at_each.iter().map(|a| (*a).to_owned()).collect();
    signed::tests::sit(s, false, move |since| {
        Some(if since.contains("To be signed by") {
            "yes".to_owned()
        } else if since.contains("If you have looked again") {
            answers.pop_front().unwrap_or_default()
        } else {
            String::new()
        })
    })
}

const ACCEPTED: &str = sv_check::review::ACCEPTED_RISK;
const FALSE: &str = sv_check::review::FALSE_ALARM;

#[test]
fn it_is_said_from_thirty_days_before_and_after_it_has_lapsed() {
    let s = app("renew-when");
    for (left, starts) in [
        (31, None),
        (30, Some("counts until the end of")),
        (0, Some("counts until the end of")),
        (-1, Some("stopped counting after")),
    ] {
        write(&s, &risk(&s, "ast.open-redirect", ACCEPTED, left));
        assert!(
            counts(&loaded(&s), &Waiting::Finding(0), &s.checker()),
            "the setup: its seal holds"
        );
        let said = listed(&s);
        assert_eq!(
            said.len(),
            usize::from(starts.is_some()),
            "{left}: {said:?}"
        );
        let out = sit(&s, &[]);
        match starts {
            Some(starts) => {
                assert!(said[0].starts_with(starts), "{left}: {said:?}");
                let opening = &out[..out.find("[Signed before, 1 of 1]").expect("offered")];
                assert!(opening.contains(&said[0]), "{left}: {out}");
            }
            None => assert!(!out.contains("Signed before"), "{left}: {out}"),
        }
    }
}

#[test]
fn signed_again_it_has_today_and_a_seal_that_holds_and_left_it_is_as_it_was() {
    let s = app("renew-one");
    write(&s, &risk(&s, "ast.open-redirect", ACCEPTED, -3));
    let before = s.manifest();
    let out = sit(&s, &[""]);
    assert!(out.contains("Left as it was signed."), "{out}");
    assert_eq!(s.manifest(), before);

    let out = sit(&s, &["Sam Lee"]);
    // Shown in full, as the first time: the line, the reason, and what signing says.
    let asked = out.find("If you have looked again").unwrap();
    for shown in [
        format!("Line 2: {LINE}"),
        format!("Reason given: \"{WHY}\""),
        "A finding signed before as an accepted risk".to_owned(),
        "you choose to live with it for now".to_owned(),
    ] {
        assert!(
            out.find(&shown).is_some_and(|at| at < asked),
            "{shown}: {out}"
        );
    }
    let entry = &loaded(&s).finding_review[0];
    assert_eq!(entry.on, Some(Day::today().unwrap().show()));
    assert_eq!(entry.by.as_deref(), Some("Sam Lee"));
    assert!(counts(&loaded(&s), &Waiting::Finding(0), &s.checker()));
    assert_eq!(listed(&s), Vec::<String>::new());
}

/// One answer signs one entry: with two due, the second keeps the day it had.
#[test]
fn one_answer_never_signs_two() {
    let s = app("renew-two");
    write(
        &s,
        &(risk(&s, "ast.open-redirect", ACCEPTED, 5) + &risk(&s, "ast.eval", ACCEPTED, 6)),
    );
    let second = loaded(&s).finding_review[1].clone();
    let out = sit(&s, &["owner", ""]);
    assert!(out.contains("[Signed before, 2 of 2]"), "{out}");
    let now = loaded(&s).finding_review;
    assert_eq!(now[0].on, Some(Day::today().unwrap().show()), "{out}");
    assert_eq!((&now[1].on, &now[1].seal), (&second.on, &second.seal));
}

#[test]
fn a_false_alarm_about_a_line_has_no_last_day_and_one_about_a_package_does() {
    let s = app("renew-false-alarm");
    write(
        &s,
        &(risk(&s, "ast.open-redirect", FALSE, -200) + &risk(&s, "advisory.known", FALSE, 4)),
    );
    let said = listed(&s);
    assert_eq!(said.len(), 1, "{said:?}");
    assert!(said[0].contains("advisory.known"), "{said:?}");
}

/// The test made to fool it (ADR-169): `owner` at every question. The check keeps its day, since it was not made again.
#[test]
fn a_check_by_hand_is_made_again_and_never_signed_again() {
    let s = app("renew-check");
    write(&s, &check(&s, 3));
    let before = loaded(&s).checked_by_hand[CHECK].clone();
    let out = signed::tests::sit(&s, false, |since| {
        (!since.contains("Type a number")).then(|| "owner".to_owned())
    });
    assert!(
        out.contains("Checks by hand to make again: 1 ") && !out.contains("[Signed before"),
        "{out}"
    );
    let after = loaded(&s).checked_by_hand[CHECK].clone();
    assert_eq!((after.on, after.seal), (before.on, before.seal), "{out}");

    // Made again, it is recorded from its own prompt, in today's words.
    let new = "Opened the live site in a private window; the padlock names our own domain.";
    let mut typed = [CHECK, "done", new, "owner"].into_iter();
    let mut began = false;
    let out = signed::tests::sit(&s, false, move |since| {
        began |= since.contains("Type the id of a check");
        Some(
            if began {
                typed.next().unwrap_or("")
            } else {
                ""
            }
            .to_owned(),
        )
    });
    let after = loaded(&s).checked_by_hand[CHECK].clone();
    assert_eq!(after.how.as_deref(), Some(new), "{out}");
    assert_eq!(after.on, Some(Day::today().unwrap().show()));
}

#[test]
fn a_confirmation_is_offered_again_unless_the_check_it_confirms_is_ending() {
    let s = app("renew-confirmed");
    write(&s, &confirmed(&s, "design", "V8.3.3", -2, 0));
    let out = sit(&s, &["Sam Lee"]);
    assert!(
        out.contains("signed before as confirmed by a person"),
        "{out}"
    );
    let c = loaded(&s).design["V8.3.3"].confirmed.clone().unwrap();
    assert_eq!(c.on, Some(Day::today().unwrap().show()));
    assert_eq!(listed(&s), Vec::<String>::new());

    // The tool's own check has 60 days left: the confirmation of it is what is ending.
    write(&s, &confirmed(&s, "checked-by-hand", CHECK, 5, 60));
    assert!(sit(&s, &[]).contains("[Signed before, 1 of 1]"));
    // It has 5 left, and the confirmation 60: confirming it again would not carry it further, so the check is asked for.
    write(&s, &confirmed(&s, "checked-by-hand", CHECK, 60, 5));
    let out = sit(&s, &["owner"]);
    assert!(!out.contains("[Signed before"), "{out}");
    assert!(out.contains("Checks by hand to make again: 1 "), "{out}");
}

/// Only what was signed is said to have been: an old date beside a seal that does not hold is a proposal like any other.
#[test]
fn an_old_entry_nobody_signed_is_not_said_to_be_signed_before() {
    let s = app("renew-forged");
    let real = risk(&s, "ast.open-redirect", ACCEPTED, 5);
    write(&s, &real);
    assert_eq!(listed(&s).len(), 1, "the setup: as signed, it is due");
    write(
        &s,
        &real.replace(
            WHY,
            "A reason somebody else wrote over the one that was signed.",
        ),
    );
    assert_eq!(listed(&s), Vec::<String>::new());
    assert!(sit(&s, &[]).contains("A finding proposed as"));
}

/// The report's own list and `sv review`'s name the same last day, and one that lapsed is not in the report's.
#[test]
fn the_report_and_the_review_give_the_same_day() {
    let (s, _) = ticks::tests::with_report("renew-report");
    let head = s.manifest();
    std::fs::write(s.app().join("app.py"), format!("def go():\n    {LINE}\n")).unwrap();
    s.run("").0.unwrap();
    ticks::tests::trust_review_key(&s);
    ticks::tests::write_report(&s);
    let report = ticks::tests::report_json(&s);
    let found = report["findings"]
        .as_array()
        .unwrap()
        .iter()
        .find(|f| f["rule_id"] == "ast.open-redirect")
        .expect("the setup: the redirect is found");
    assert_eq!(report["lapses"], serde_json::json!([]));
    for left in [9, -9] {
        let mut e = sv_manifest::FindingReview {
            rule: "ast.open-redirect".into(),
            file: "app.py".into(),
            fingerprint: found["fingerprint"].as_str().unwrap().into(),
            verdict: ACCEPTED.into(),
            why: WHY.into(),
            by: Some("owner".into()),
            on: Some(signed_with_left(left)),
            ..Default::default()
        };
        e.seal = Some(seal(&s, &sv_check::seal::finding_review_fields(&e)));
        let entry = format!(
            "\n[[finding-review]]\nrule = \"ast.open-redirect\"\nfile = \"app.py\"\nfingerprint = \"{}\"\nverdict = \
             \"{ACCEPTED}\"\nwhy = \"{WHY}\"\nby = \"owner\"\non = \"{}\"\nseal = \"{}\"\n",
            e.fingerprint,
            e.on.unwrap(),
            e.seal.unwrap()
        );
        std::fs::write(s.app().join("stackvet.toml"), format!("{head}{entry}")).unwrap();
        ticks::tests::write_report(&s);
        let report = ticks::tests::report_json(&s);
        let lapses = report["lapses"].as_array().unwrap();
        let said = listed(&s);
        assert_eq!(said.len(), 1, "{left}: {said:?}");
        if left < 0 {
            assert!(lapses.is_empty(), "{lapses:?}");
            assert!(
                report["reviews_not_counted"][0]
                    .as_str()
                    .is_some_and(|w| w.contains("has lapsed after 90 days")),
                "the setup: the report judged it: {}",
                report["reviews_not_counted"]
            );
            continue;
        }
        assert_eq!(lapses.len(), 1, "{}", report["reviews_not_counted"]);
        assert_eq!(lapses[0]["what"], "accepted-risk");
        assert_eq!(lapses[0]["soon"], true);
        let until = lapses[0]["until"].as_str().unwrap();
        assert!(said[0].contains(until), "{until}: {said:?}");
        let folder = s.app().join(sv_frameworks::names::REPORT_DIR);
        let page = std::fs::read_to_string(folder.join("compliance.md")).unwrap();
        assert!(page.contains("1 signed entry stops counting"), "{until}");
        // The report holds this finding, and not one about a package it never looked for.
        assert!(!sit(&s, &[]).contains(NOT_IN_REPORT));
        let other = risk(&s, "advisory.known", ACCEPTED, 9);
        std::fs::write(s.app().join("stackvet.toml"), format!("{head}{other}")).unwrap();
        assert!(sit(&s, &[]).contains(NOT_IN_REPORT));
    }
}
