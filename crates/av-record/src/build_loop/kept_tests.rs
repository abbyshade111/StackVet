//! The names a line of the build-loop record has for what it holds, each in one place (backlog 0922, part 3): every line
//! is written to the letter as it was before, and one `sv` would not have written is still told.

use super::*;

/// A line with everything a line may hold, one with no more than it must, and one that says the record was turned off.
fn each_kind() -> [Line; 3] {
    let fingerprint = "v2-61eb1668992f3990".to_owned();
    let bare = Line {
        time: "T".to_owned(),
        tool: "stackvet_status".to_owned(),
        ..Line::default()
    };
    let full = Line {
        tool: "stackvet_check".to_owned(),
        counts: Some(LoopCounts {
            findings: 1,
            checked: 2,
            needs_attention: 3,
            not_assessed: 4,
        }),
        outcome: Some("ok".to_owned()),
        client: Some("Claude Code 2.1".to_owned()),
        sv: Some("0.5.0".to_owned()),
        fingerprints: Some(vec![fingerprint.clone()]),
        fingerprints_cut: true,
        placed: [(
            fingerprint,
            (
                "config.debug-mode".to_owned(),
                "0123456789abcdef".to_owned(),
            ),
        )]
        .into(),
        asked: vec!["sign-in".to_owned()],
        handed: vec!["report:report.html".to_owned()],
        handed_sizes: [("report:report.html".to_owned(), 900)].into(),
        no_manifest: true,
        ..bare.clone()
    };
    let off = Line {
        time: "T".to_owned(),
        off: true,
        ..Line::default()
    };
    [full, bare, off]
}

/// The text of each, as it was written before the lines were made from a type. The chain is over the text, and an
/// earlier release must read what a later one wrote.
const WRITTEN_BEFORE: [&str; 3] = [
    r#"{"asked":["sign-in"],"client":"Claude Code 2.1","counts":{"checked":2,"findings":1,"needs_attention":3,"not_assessed":4},"fingerprints":["v2-61eb1668992f3990"],"fingerprints_cut":true,"handed":["report:report.html"],"no_manifest":true,"outcome":"ok","placed":{"v2-61eb1668992f3990":["config.debug-mode","0123456789abcdef"]},"sizes":{"report:report.html":900},"sv":"0.5.0","time":"T","tool":"stackvet_check"}"#,
    r#"{"time":"T","tool":"stackvet_status"}"#,
    r#"{"off":true,"time":"T"}"#,
];

#[test]
fn each_line_is_written_to_the_letter_as_it_was_and_reads_back_as_it_was_made() {
    for (line, before) in each_kind().iter().zip(WRITTEN_BEFORE) {
        assert_eq!(line.to_json(), before);
        assert_eq!(Line::parse(before).as_ref(), Some(line), "{before}");
    }
}

/// The full line with `held` under `name`.
fn with(name: &str, held: Value) -> String {
    let [full, _, _] = each_kind();
    let mut line = full.written().expect("the line is written");
    assert!(line.get(name).is_some(), "the setup: {name} is there");
    line[name] = held;
    line.to_string()
}

#[test]
fn a_name_with_nothing_under_it_is_not_a_name_that_is_not_there() {
    // `sv` leaves a name off and never writes nothing under it, so such a line is not one it wrote.
    for name in [
        "fingerprints",
        "placed",
        "asked",
        "handed",
        "sizes",
        "outcome",
        "counts",
        "time",
        "tool",
    ] {
        assert_eq!(Line::parse(&with(name, Value::Null)), None, "{name}");
    }
    // These two are shown and never gone by: in another form, they are not there.
    for name in ["client", "sv"] {
        let line = Line::parse(&with(name, Value::Null)).expect(name);
        assert_ne!(Some(line), Line::parse(WRITTEN_BEFORE[0]), "{name}");
    }
}

#[test]
fn counts_that_are_not_all_four_by_name_are_not_counts() {
    let four = json!({ "findings": 1, "checked": 2, "needs_attention": 3, "not_assessed": 4 });
    assert!(
        Line::parse(&with("counts", four.clone())).is_some(),
        "the setup"
    );
    for name in ["findings", "checked", "needs_attention", "not_assessed"] {
        let mut three = four.clone();
        three.as_object_mut().unwrap().remove(name);
        assert_eq!(Line::parse(&with("counts", three)), None, "{name}");
    }
    assert_eq!(Line::parse(&with("counts", json!([1, 2, 3, 4]))), None);
}

#[test]
fn a_line_that_says_the_record_was_turned_off_says_so_whatever_else_it_holds() {
    let off = Line::parse(r#"{"off":true,"time":"T","counts":7}"#).expect("a line");
    assert!(off.off);
    assert_eq!(Line::parse(r#"["T","stackvet_check"]"#), None);
}
