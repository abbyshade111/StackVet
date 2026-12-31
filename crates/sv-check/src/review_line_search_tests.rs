//! Backlog 0675: finding the line an entry's fingerprint names reads each line once. On `data/reach.json`, 4,567 lines
//! with hundreds that read the same (`"finding_only": true`), `sv review` sat for about two minutes with nothing on the
//! screen, because every line's fingerprint counted the earlier lines that read the same and worked out again, for each,
//! the lines that set the names it uses.

use super::*;
use sv_core::{Confidence, Location, Severity};

/// Every line's fingerprint, as the module gives them.
fn fingerprints(rule: &str, file: &str, lines: &[String]) -> Vec<String> {
    let mut read = Lines::of(lines.to_vec());
    (0..lines.len())
        .map(|i| read.fingerprint(rule, file, i))
        .collect()
}

/// A file shaped like `data/reach.json`: blocks whose lines repeat, some setting a name a later line uses.
fn repeating(blocks: usize) -> Vec<String> {
    let mut lines = vec!["{".to_owned(), " \"rules\": [".to_owned()];
    for i in 0..blocks {
        lines.extend([
            "  {".to_owned(),
            format!("   \"id\": \"rule.number-{i}\","),
            "   \"run\": \"Reads the code\",".to_owned(),
            format!(
                "   \"looks_for\": \"Something the rule finds, number {}\",",
                i % 7
            ),
            "   \"finding_only\": true".to_owned(),
            "  },".to_owned(),
        ]);
        if i % 50 == 0 {
            // A name set, then used, so `reaching` has lines to find.
            lines.push(format!("   value = {i}"));
            lines.push("   \"finding_only\": value".to_owned());
        }
    }
    lines.extend([" ]".to_owned(), "}".to_owned()]);
    lines
}

#[test]
fn every_line_has_the_fingerprint_it_had_one_line_at_a_time() {
    // Small enough that the reference, one line at a time, is quick.
    let lines = repeating(120);
    let all = fingerprints(
        "secrets.default-credential-address",
        "data/reach.json",
        &lines,
    );
    assert_eq!(all.len(), lines.len());
    for (i, fingerprint) in all.iter().enumerate() {
        assert_eq!(
            fingerprint,
            &line_fingerprint(
                "secrets.default-credential-address",
                "data/reach.json",
                &lines,
                i
            ),
            "line {}: {}",
            i + 1,
            lines[i]
        );
    }
    // The setup: lines that read the same are told apart, so the count of earlier ones is in play.
    let repeated = lines
        .iter()
        .filter(|l| l.trim() == "\"finding_only\": true")
        .count();
    assert!(repeated >= 120, "{repeated}");
    let distinct: std::collections::HashSet<&String> = all.iter().collect();
    assert_eq!(distinct.len(), all.len(), "two lines share a fingerprint");
}

#[test]
fn a_line_is_found_in_a_file_the_size_of_reach_json_in_seconds() {
    let dir = crate::test_support::scratch("line-search");
    let lines = repeating(760);
    assert!(
        lines.len() > 4_500,
        "the setup is the size of reach.json: {}",
        lines.len()
    );
    std::fs::create_dir_all(dir.join("data")).unwrap();
    std::fs::write(dir.join("data/reach.json"), lines.join("\n") + "\n").unwrap();
    // Near the end, as line 3616 of 4,567 was.
    let at = lines.len() - 900;
    let fingerprint = line_fingerprint(
        "secrets.default-credential-address",
        "data/reach.json",
        &lines,
        at,
    );
    let started = std::time::Instant::now();
    let found = lines_with_fingerprint(
        &dir,
        "secrets.default-credential-address",
        "data/reach.json",
        &fingerprint,
    );
    let took = started.elapsed();
    assert_eq!(found, vec![(at + 1, lines[at].trim().to_owned())]);
    // 330 seconds before, in a debug build; under a tenth of a second after. The limit is for the first, not a measure of
    // the second: at 2 seconds, a Windows runner that stopped for a moment went past it (backlog 1031).
    assert!(took.as_secs_f64() < 20.0, "finding the line took {took:?}");
}

/// The lines of a file that sets names in every way that matters: anew, by adding to them, more often than are kept, and
/// not at all, with spaces that differ.
fn setting_names() -> Vec<String> {
    let mut lines = Vec::new();
    for i in 0..28 {
        lines.push(format!("query = \"part {}\"", i % 3));
        for _ in 0..i % 14 {
            lines.push(format!("  query += where{}", i % 2));
        }
        lines.push(format!("{}run(query, limit)", " ".repeat(i % 4)));
        if i % 5 == 0 {
            lines.push(format!("limit: int = {}", i % 10));
        }
        lines.push(String::new());
    }
    lines
}

/// Backlog 1038: whichever line is asked for, and in whatever order, each has the fingerprint it has when it is worked out
/// alone, so a decision recorded before is still found.
#[test]
fn a_line_has_the_same_fingerprint_whatever_was_asked_for_before_it() {
    for lines in [setting_names(), repeating(20)] {
        let alone: Vec<String> = (0..lines.len())
            .map(|i| line_fingerprint("ast.sql", "app.py", &lines, i))
            .collect();
        let mut read = Lines::of(lines.clone());
        for i in (0..lines.len()).rev() {
            assert_eq!(
                read.fingerprint("ast.sql", "app.py", i),
                alone[i],
                "line {}: {}",
                i + 1,
                lines[i]
            );
        }
        for i in (0..lines.len()).step_by(17) {
            let mut only = Lines::of(lines.clone());
            assert_eq!(
                only.fingerprint("ast.sql", "app.py", i),
                alone[i],
                "line {}",
                i + 1
            );
        }
        // The rule and the file are in it, and neither is what is kept.
        assert_ne!(read.fingerprint("ast.other", "app.py", 0), alone[0]);
        assert_ne!(read.fingerprint("ast.sql", "other.py", 0), alone[0]);
    }
}

/// Lines that read the same are worked out together. Shown without a clock: once one was asked for, the text is changed
/// under it, and the others still have the fingerprints they had.
#[test]
fn lines_that_read_the_same_are_worked_out_once() {
    let lines = repeating(40);
    let same: Vec<usize> = (0..lines.len())
        .filter(|&i| lines[i].trim() == "\"finding_only\": true")
        .collect();
    assert!(same.len() >= 40, "{}", same.len());
    let mut read = Lines::of(lines.clone());
    let _ = read.fingerprint("r", "f.json", same[0]);
    read.text
        .iter_mut()
        .for_each(|line| *line = "gone".to_owned());
    for &i in &same {
        assert_eq!(
            read.fingerprint("r", "f.json", i),
            line_fingerprint("r", "f.json", &lines, i)
        );
    }
}

fn finding(rule: &str, file: &str, line: usize) -> Finding {
    Finding {
        evidence: Vec::new(),
        rule_id: rule.into(),
        title: format!("found by {rule}"),
        severity: Severity::High,
        confidence: Confidence::Medium,
        location: Location {
            file: file.into(),
            line,
        },
        secret: None,
        requirement_ids: Vec::new(),
        cwe: Vec::new(),
        description: String::new(),
        impact: String::new(),
        fix: String::new(),
        also_reported_by: Vec::new(),
        fingerprint: format!("fp-{rule}"),
        earlier_fingerprints: Vec::new(),
        marked_test_code: false,
        bundled_library: None,
        outranked: None,
        also_on_this_line: Vec::new(),
        vulnerability: None,
        help_uri: None,
    }
}

/// A file is read and masked once for all its findings: here it is gone by the time the second is named.
#[test]
fn a_file_is_read_once_however_many_findings_are_in_it() {
    let dir = crate::test_support::scratch("read-once");
    let lines = repeating(4);
    let file = dir.join("reach.json");
    std::fs::write(&file, lines.join("\n") + "\n").unwrap();
    let one = |line: usize| Finding {
        fingerprint: String::new(),
        ..finding("cv.a-rule", "reach.json", line)
    };
    let mut found = [one(3), one(7), one(9)];
    found[2].fingerprint = "kept".to_owned();
    let mut named = 0;
    name_each(
        &dir,
        found.iter_mut().inspect(|_| {
            if named == 1 {
                std::fs::remove_file(&file).unwrap();
            }
            named += 1;
        }),
    );
    assert!(
        !file.exists(),
        "the setup: the file was gone for the second"
    );
    for f in &found[..2] {
        let line = f.location.line;
        let alone = line_fingerprint("cv.a-rule", "reach.json", &lines, line - 1);
        assert_eq!(f.fingerprint, alone, "line {line}");
    }
    assert_eq!(
        found[2].fingerprint, "kept",
        "one that has a fingerprint keeps it"
    );
}
