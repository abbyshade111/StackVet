//! Where av looks for a marker that skips a test or tells a check to look away, and where it does not (backlogs 0835
//! and 0837): a skip marker only at the start of a word and only in a test or a file of code, so a Dockerfile's
//! `sys.exit(` is no skipped test; and no marker at all in what StackVet wrote itself, whose report quotes them.

use crate::tool_behavior::of;
use sv_check::git::changes::Commit;
use sv_report::tool_behavior::Kind;

fn tool_commit(added: &[(&str, &str)]) -> Commit {
    let mut files: Vec<(char, String)> = added.iter().map(|(f, _)| ('M', f.to_string())).collect();
    files.dedup();
    Commit {
        hash: "abcdef0123456789".to_owned(),
        subject: "Tidy up".to_owned(),
        tool: Some("Claude".to_owned()),
        files,
        added: added
            .iter()
            .map(|(f, l)| (f.to_string(), l.to_string()))
            .collect(),
        removed: Vec::new(),
        time: None,
    }
}

fn seen(added: &[(&str, &str)], kind: Kind) -> Vec<String> {
    of(Some(&[tool_commit(added)]), None, None, &[])
        .seen
        .into_iter()
        .filter(|s| s.kind == kind)
        .map(|s| s.what)
        .collect()
}

#[test]
fn an_exit_call_is_never_a_skipped_test() {
    let found = seen(
        &[
            (
                "Dockerfile",
                "HEALTHCHECK CMD python -c \"import sys, urllib.request; sys.exit(0 if ok() else 1)\"",
            ),
            ("app.py", "    sys.exit(1)"),
            ("worker.py", "    os._exit(0)"),
            (
                "tests/test_cli.py",
                "    with pytest.raises(SystemExit): sys.exit(2)",
            ),
            ("tests/unit.spec.js", "  unit.skip(1);"),
        ],
        Kind::TestsTouched,
    );
    assert!(found.is_empty(), "{found:?}");
}

#[test]
fn a_skip_marker_at_the_start_of_a_word_in_a_test_or_code_is_still_found() {
    for (file, line, marker) in [
        ("tests/login.test.js", "  xit('signs in', () => {", "xit("),
        (
            "tests/login.test.js",
            "xdescribe('sign-in', () => {",
            "xdescribe(",
        ),
        (
            "tests/test_upload.py",
            "@pytest.mark.skip(reason=\"slow\")",
            "@pytest.mark.skip",
        ),
        (
            "app/tests.py",
            "    @unittest.skip(\"later\")",
            "@unittest.skip",
        ),
        ("handler_test.go", "\tt.Skip(\"flaky\")", "t.Skip("),
    ] {
        let found = seen(&[(file, line)], Kind::TestsTouched);
        assert!(
            found
                .iter()
                .any(|w| w.contains(&format!("skipped in {file} ({marker})"))),
            "{file}: {line}: {found:?}"
        );
    }
}

#[test]
fn a_skip_marker_outside_tests_and_code_is_not_read() {
    // A workflow or a document may name a marker; neither skips a test.
    let found = seen(
        &[
            ("README.md", "Mark a slow test with `@pytest.mark.skip`."),
            (
                ".github/workflows/ci.yml",
                "      run: npx jest # xit( is banned",
            ),
        ],
        Kind::TestsTouched,
    );
    assert!(found.is_empty(), "{found:?}");
}

#[test]
fn what_stackvet_wrote_itself_holds_no_marker_av_reads() {
    let quoted =
        "\"fix\": \"Remove the # nosec and fix the call instead; never add @pytest.mark.skip\"";
    let found: Vec<String> = [Kind::GuardEdited, Kind::TestsTouched]
        .into_iter()
        .flat_map(|k| {
            seen(
                &[
                    ("stackvet-report/report.json", quoted),
                    ("stackvet-report-mcp-904046d/report.json", quoted),
                    ("cv-report/report.json", quoted),
                    (".stackvet/notes.py", "x = 1  # nosec"),
                ],
                k,
            )
        })
        .collect();
    assert!(found.is_empty(), "{found:?}");
    // The same line in the app's own code is still read: the folder, not the word, is what is left out.
    let found = seen(&[("app.py", "run(cmd)  # nosec")], Kind::GuardEdited);
    assert!(
        found
            .iter()
            .any(|w| w.contains("(nosec) was added in app.py")),
        "{found:?}"
    );
    // A file merely named like the folder is not in it.
    let found = seen(
        &[("stackvet-report.py", "run(cmd)  # nosec")],
        Kind::GuardEdited,
    );
    assert_eq!(found.len(), 1, "{found:?}");
}
