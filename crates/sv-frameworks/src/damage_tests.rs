//! Tests of how the text to damage is found, and how it is damaged. The search itself is tested in `tests/damage.rs`.

use super::*;

/// A test of an app of two files, whose first is written by a function beside it.
const SOURCE: &str = r##"
fn app(text: &str) { write("composer.json", "{\"require\": {}}"); write("app.php", text); }
#[test]
fn one() { app("<?php return 1;"); write("a/Dockerfile", "FROM php:8"); }
#[test]
fn two() { app("<?php return 2;"); }
"##;

#[test]
fn the_damage_to_a_text_is_the_same_each_time_and_is_damage() {
    let once = |round| {
        damaged(
            &mut Dice::of("FROM alpine:3", round),
            "FROM alpine:3",
            "USER app",
        )
    };
    let all: std::collections::BTreeSet<String> = (0..200).map(once).collect();
    assert!(all.len() > 100, "{}", all.len());
    assert_eq!(all, (0..200).map(once).collect());
    assert!(
        all.iter().any(|t| !t.is_ascii()),
        "letters outside English are put in"
    );
}

#[test]
fn what_is_written_between_quotes_in_rust_is_read_as_the_program_holds_it() {
    let source = r##"
        // "not this" it's
        let c = '"'; let e = '\''; let u = '\u{1f511}'; fn f<'a>(x: &'a str) {}
        let one = "a \"b\" \\ \t \x41 \u{e9}\
                   carried on";
        let two = r#"raw "quoted" \n"#; let three = r"c:\d"; let for_r = "";
    "##;
    assert_eq!(
        written_in(source)
            .into_iter()
            .map(|(_, text)| text)
            .collect::<Vec<_>>(),
        [
            "a \"b\" \\ \t A écarried on",
            "raw \"quoted\" \\n",
            "c:\\d",
            ""
        ]
    );
    assert_eq!(written_in("\"never closed")[0].1, "never closed");
}

#[test]
fn a_text_goes_with_the_name_beside_it_in_its_own_function() {
    let all = of_source("a_tests.rs".into(), SOURCE).unwrap();
    let held: Vec<_> = (all.texts.iter())
        .map(|t| (t.text.as_str(), t.name.as_deref(), t.function.is_test))
        .collect();
    assert_eq!(
        held,
        [
            ("{\"require\": {}}", Some("composer.json"), false),
            ("<?php return 1;", Some("a/Dockerfile"), true),
            ("FROM php:8", Some("a/Dockerfile"), true),
            ("<?php return 2;", None, true),
        ]
    );
    assert_eq!(all.names, ["a/Dockerfile", "app.php", "composer.json"]);
}

#[test]
fn a_file_s_name_is_told_from_other_text() {
    for name in [
        "app.py",
        "a/b-c/Dockerfile",
        ".env",
        "k8s/deploy.yaml",
        ".github/workflows/ci.yml",
    ] {
        assert!(is_a_name(name), "{name}");
    }
    for text in [
        "1.2.3",
        "a sentence. Another",
        "https://a.example",
        "/etc/passwd",
        "../up.py",
        "-x.y",
        "word",
    ] {
        assert!(!is_a_name(text), "{text}");
    }
}
