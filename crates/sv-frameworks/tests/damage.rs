//! Tests of the search that damages text and gives it to the readers (`src/damage.rs`), in a program of their own, as
//! each search is: it takes any crash in its program for one of its own.

use std::collections::BTreeMap;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::Path;
use std::sync::Mutex;
use sv_frameworks::damage::*;

fn text(text: &str, name: Option<&str>) -> Text {
    Text {
        text: text.to_owned(),
        name: name.map(str::to_owned),
        function: Function {
            number: 1,
            is_test: true,
        },
    }
}

/// What the search says of a reader, or nothing where it holds.
fn said_of(read: impl Fn(&str) + Sync, texts: &[&str]) -> Option<String> {
    let all = [Samples {
        file: "a_tests.rs".into(),
        names: vec!["app.py".into()],
        texts: texts.iter().map(|t| text(t, None)).collect(),
    }];
    let crash = catch_unwind(AssertUnwindSafe(|| texts_hold(&all, Often::Times(1), read))).err()?;
    Some(crash.downcast_ref::<String>().expect("it says so").clone())
}

fn many() -> Vec<String> {
    (0..400)
        .map(|n| format!("version = [1.{n}, 2.0)"))
        .collect()
}

#[test]
fn a_reader_that_crashes_on_damaged_text_is_found_and_the_text_is_said() {
    let many = many();
    let many: Vec<&str> = many.iter().map(String::as_str).collect();
    // Right for every text as written, and wrong where a letter of several bytes lands behind the bracket.
    let reads = |text: &str| {
        if let Some(at) = text.find('[') {
            std::hint::black_box(&text[at..(at + 2).min(text.len())]);
        }
    };
    many.iter().for_each(|text| reads(text));
    let said = said_of(reads, &many).expect("the crash is found");
    assert!(said.contains("damage.rs:"), "where: {said}");
    assert!(said.contains("when it read, from a_tests.rs"), "{said}");
    assert!(said.contains('['), "{said}");
    assert_eq!(said_of(|_| (), &many), None);
}

/// `sv` goes on without a check that crashed, and a reader may do its work on a thread of its own.
#[test]
fn a_crash_that_is_caught_or_on_another_thread_is_found_too() {
    let many = many();
    let many: Vec<&str> = many.iter().map(String::as_str).collect();
    let caught = |text: &str| {
        let _ = catch_unwind(|| assert!(text.contains("version"), "no version"));
    };
    assert!(said_of(caught, &many).unwrap().contains("no version"));
    let elsewhere = |text: &str| {
        let whole = text.contains("version");
        let _ = std::thread::spawn(move || assert!(whole, "no version")).join();
    };
    assert!(said_of(elsewhere, &many).unwrap().contains("no version"));
}

/// A test of an app of two files, whose first is written by a function beside it.
const SOURCE: &str = r##"
fn app(text: &str) { write("composer.json", "{\"require\": {}}"); write("app.php", text); }
#[test]
fn one() { app("<?php return 1;"); write("a/Dockerfile", "FROM php:8"); }
#[test]
fn two() { app("<?php return 2;"); }
"##;

#[test]
fn a_folder_is_what_one_test_writes_with_one_text_of_it_damaged() {
    let all = [of_source("a_tests.rs".into(), SOURCE).unwrap()];
    let seen = Mutex::new(BTreeMap::new());
    folders_hold(&all, Often::Times(400), &[("always.toml", "1")], |folder| {
        assert_eq!(
            std::fs::read_to_string(folder.join("always.toml")).unwrap(),
            "1"
        );
        let text = |name| std::fs::read_to_string(folder.join(name)).ok();
        let whole = [
            text("composer.json").as_deref() == Some("{\"require\": {}}"),
            text("a/Dockerfile").as_deref() == Some("FROM php:8"),
        ];
        let both = (text("a/Dockerfile").is_some(), whole);
        *seen.lock().unwrap().entry(both).or_insert(0) += 1;
    });
    let seen = seen.lock().unwrap().clone();
    // With the test's own file whole, with it damaged, and with the other function's damaged beside a whole one.
    for what in [
        (true, [true, true]),
        (true, [true, false]),
        (false, [true, false]),
        (false, [false, false]),
    ] {
        assert!(
            seen.get(&what).is_some_and(|n| *n > 20),
            "{what:?}: {seen:?}"
        );
    }
}

#[test]
fn a_folder_that_crashes_a_reader_is_said_by_the_one_file_that_does_it() {
    let all = [of_source("a_tests.rs".into(), SOURCE).unwrap()];
    let reads = |folder: &Path| {
        assert!(!folder.join("a/Dockerfile").exists(), "a Dockerfile");
    };
    let crash = catch_unwind(AssertUnwindSafe(|| {
        folders_hold(&all, Often::Times(1), &[], reads);
    }));
    let said = crash.unwrap_err().downcast_ref::<String>().unwrap().clone();
    assert!(said.contains("a Dockerfile"), "{said}");
    assert!(said.contains("\n  a/Dockerfile \""), "{said}");
    assert!(!said.contains("\n  composer.json"), "{said}");
}

/// The samples come from the crates' own tests, so a crate moved or a folder renamed must not leave them empty.
#[test]
fn every_crate_s_tests_hold_samples() {
    for one in ["av-record", "cv-rules", "sv-check", "sv-scan"] {
        let all = samples(env!("CARGO_MANIFEST_DIR"), &[one]);
        let texts: usize = all.iter().map(|s| s.texts.len()).sum();
        println!("{one}: {} files, {texts} texts", all.len());
        assert!(texts > 100, "{one}: {texts}");
    }
}
