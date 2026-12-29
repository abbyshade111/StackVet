//! ADR-180: the report lists every signed entry that ends by the calendar with its last day, tells a person of those with
//! 30 days or fewer left, and says nothing of one that ends some other way or that nobody signed.

use super::*;
use crate::bluf::tests::{a_finding, report};
use sv_check::review::FALSE_ALARM;
use sv_check::verified::{Tier, Word, WordSeal};

fn day(text: &str) -> Day {
    Day::parse(text).unwrap()
}

fn aside(rule: &str, verdict: &str, on: &str) -> SetAside {
    SetAside {
        finding: a_finding(rule),
        verdict: verdict.into(),
        why: "A reason long enough to have been taken by the review.".into(),
        by: "owner".into(),
        on: on.into(),
        sealed: sv_check::seal::Sealed::Here,
    }
}

fn word(check: &str, id: &str, until: Option<&str>, sealed: bool) -> sv_check::Verified {
    sv_check::Verified::new(check, &[id], "a scope".to_owned())
        .resting_on(Tier::ByHand)
        .in_the_words(Word {
            by: Some("Sam Lee".into()),
            on: Some("2026-10-05".into()),
            until: until.map(str::to_owned),
            said: Some("What was seen.".into()),
            place: None,
            sealed: sealed.then_some(WordSeal::Here),
        })
}

/// The section as it reads in the Markdown report.
fn markdown(report: &Report) -> String {
    let mut out = crate::written::Written::default();
    super::markdown(&mut out, report);
    out.text()
}

#[test]
fn every_entry_with_a_last_day_is_listed_and_no_other() {
    let today = day("2026-12-28");
    let all = of(
        &[
            // Ends when the line changes, so it has no last day.
            aside("ast.eval", FALSE_ALARM, "2026-10-01"),
            aside("ast.eval", ACCEPTED_RISK, "2026-12-20"),
            aside("advisory.known", FALSE_ALARM, "2026-10-01"),
        ],
        &[
            word("hand.checked", "V1.1.1", Some("2027-01-27"), true),
            word(
                sv_check::confirm::DESIGN_CONFIRMED,
                "V1.1.2",
                Some("2027-01-28"),
                true,
            ),
            // The tool's own word lapses too, and nobody signed it.
            word("hand.stated-by-ai", "V1.2.1", Some("2027-01-03"), false),
            word("design.attested", "V1.2.2", None, true),
        ],
        Some(today),
    );
    let brief: Vec<_> = all
        .iter()
        .map(|l| (l.what, l.until.as_str(), l.soon))
        .collect();
    assert_eq!(
        brief,
        [
            (What::FalseAlarm, "2026-12-30", true),
            (What::CheckedByHand, "2027-01-27", true),
            (What::Confirmed, "2027-01-28", false),
            (What::AcceptedRisk, "2027-03-20", false),
        ]
    );
    let json = serde_json::to_value(&all[0]).unwrap();
    assert_eq!(json["what"], "false-alarm");
    assert_eq!(json["rule"], "advisory.known");
    assert!(json.get("requirement").is_none(), "{json}");
}

#[test]
fn a_person_is_told_of_those_about_to_end_and_not_of_the_others() {
    let mut r = report(crate::Counts::default());
    r.findings = vec![a_finding("ast.to-fix")];
    r.lapses = of(
        &[
            aside("advisory.known", FALSE_ALARM, "2026-10-01"),
            aside("ast.later", ACCEPTED_RISK, "2026-12-20"),
        ],
        &[word("hand.checked", "V1.1.1", Some("2027-01-05"), true)],
        Some(day("2026-12-28")),
    );
    for (page, fix) in [
        (crate::markdown::compliance(&r), "\n## 1 thing to fix"),
        (crate::html::page(&r), "<h2>1 thing to fix"),
    ] {
        assert!(
            page.contains("2 signed entries stop counting within 30 days"),
            "{page}"
        );
        for said in ["advisory.known", "2026-12-30", "V1.1.1", "Sam Lee"] {
            assert!(page.contains(said), "{said}: {page}");
        }
        assert!(!page.contains("ast.later"), "{page}");
        // The list never stands between a reader and what there is to fix; the one line above it does the telling.
        let at = |what: &str| page.find(what).unwrap_or_else(|| panic!("{what}: {page}"));
        assert!(at(fix) < at("The last day is"), "{page}");
        assert!(at("the first after 2026-12-30") < at(fix), "{page}");
    }
    let line = one_line(&r).unwrap();
    assert!(
        line.starts_with("2 signed entries") && line.contains("after 2026-12-30"),
        "{line}"
    );
}

#[test]
fn nothing_is_said_when_nothing_is_about_to_end() {
    let mut r = report(crate::Counts::default());
    r.lapses = of(
        &[aside("ast.later", ACCEPTED_RISK, "2026-12-20")],
        &[],
        Some(day("2026-12-28")),
    );
    assert_eq!(r.lapses.len(), 1, "the setup: it is in the list");
    assert_eq!(one_line(&r), None);
    assert_eq!((markdown(&r), html(&r)), (String::new(), String::new()));
}

/// A person's name and a file's name are other people's text, on both pages.
#[test]
fn a_name_made_to_look_like_markup_stays_text() {
    let mut entry = aside("advisory.known", FALSE_ALARM, "2026-10-01");
    entry.by = "<script>x</script>\n## Forged".into();
    let mut r = report(crate::Counts::default());
    r.lapses = of(&[entry], &[], Some(day("2026-12-28")));
    assert!(!html(&r).contains("<script>"), "{}", html(&r));
    let md = markdown(&r);
    assert!(md.contains("Forged"), "the setup: the name is shown: {md}");
    assert!(
        !md.lines()
            .any(|l| l.starts_with("## Forged") || l.starts_with("Forged")),
        "{md}"
    );
}
