//! The edges of what the tool did that is worth a look (backlog 0948; ADR-131): the section as a report reads it, in
//! a real checkout; which lines of a commit are read; and the names of packages.

use super::*;
use crate::hook_record::Done;
use crate::state_home_for_tests::StateHome;
use std::process::Command;
use sv_check::git::changes::BY_RECORD;

type Pairs<'a> = &'a [(&'a str, &'a str)];

fn commit(files: &[(char, &str)], added: Pairs, removed: Pairs) -> Commit {
    let pairs = |v: Pairs| {
        v.iter()
            .map(|(f, l)| ((*f).to_owned(), (*l).to_owned()))
            .collect()
    };
    Commit {
        hash: "abcdef0123456789".to_owned(),
        subject: "Tidy up".to_owned(),
        tool: Some("Claude".to_owned()),
        files: files.iter().map(|(s, p)| (*s, (*p).to_owned())).collect(),
        added: pairs(added),
        removed: pairs(removed),
        time: None,
    }
}

fn whats(t: &ToolBehavior, kind: Kind) -> Vec<&str> {
    let of_kind = t.seen.iter().filter(|s| s.kind == kind);
    of_kind.map(|s| s.what.as_str()).collect()
}

fn no_git() -> bool {
    if Command::new("git").arg("--version").output().is_err() {
        println!("no git here; this needs it");
        sv_check::test_support::git_may_be_absent();
        return true;
    }
    false
}

fn git(dir: &Path, args: &[&str]) -> String {
    let out = Command::new("git")
        .arg("-C")
        .arg(dir)
        .args(["-c", "user.email=t@t", "-c", "user.name=t"])
        .args(["-c", "commit.gpgsign=false"])
        .args(args)
        .output()
        .expect("git runs");
    assert!(
        out.status.success(),
        "git {args:?} failed in the test's setup: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8_lossy(&out.stdout).trim().to_owned()
}

/// A checkout with one commit, a person's, and a state folder that holds no hook record.
fn checkout(name: &str) -> (StateHome, std::path::PathBuf) {
    let state = StateHome::new(name);
    let app = state.root.join("app");
    std::fs::create_dir_all(&app).unwrap();
    git(&app, &["init", "-q", "-b", "main"]);
    committed(&app, "app.py", "one\n", "a person's first commit");
    (state, app)
}

/// Writes `file` and commits it, and gives the commit's name.
fn committed(app: &Path, file: &str, text: &str, message: &str) -> String {
    std::fs::write(app.join(file), text).unwrap();
    git(app, &["add", "."]);
    git(app, &["commit", "-qm", message]);
    git(app, &["rev-parse", "HEAD"])
}

fn at(commit: &str) -> EarlierReport {
    EarlierReport {
        commit: Some(commit.to_owned()),
        findings: Vec::new(),
    }
}

#[test]
fn the_section_says_which_commits_were_read_and_why_those() {
    if no_git() {
        return;
    }
    let (_state, app) = checkout("behavior-commits");
    let said = |earlier: Option<&EarlierReport>| {
        let t = read(&app, earlier, &[], &[], false);
        t.commits_read.expect("the setup: git could be read")
    };
    let first = git(&app, &["rev-parse", "HEAD"]);
    assert_eq!(
        said(None),
        "the last commit, as there is no earlier report made at a known commit"
    );
    assert_eq!(
        said(Some(&at(&first))),
        format!("no commits since the last report (made at {})", &first[..8])
    );
    let second = committed(&app, "app.py", "two\n", "a second");
    assert_eq!(
        said(Some(&at(&first))),
        format!(
            "the 1 commit since the last report (made at {})",
            &first[..8]
        )
    );
    assert_eq!(
        said(Some(&at("0123456789abcdef"))),
        "the last 2 commits, since the commit the last report was made at (01234567) is not in this branch's history"
    );
    let t = read(&app, None, &[], &[], false);
    assert_eq!(t.at_commit.as_deref(), Some(second.as_str()));
    assert_eq!((t.tool_commits, t.other_commits), (0, 2));
}

#[test]
fn the_section_says_what_it_could_not_look_for() {
    if no_git() {
        return;
    }
    let (_state, app) = checkout("behavior-unseen");
    let said = |earlier: Option<&EarlierReport>, hook_read: bool| {
        read(&app, earlier, &[], &[], hook_read).not_seen.join("\n")
    };
    let asked = "since there is no hook record for this app on this computer";
    let not_asked = "since the hook record was not read for this run";
    let no_report = "this folder held no earlier report";
    let earlier = at("0123456789abcdef");
    for (said, holds, not) in [
        (said(None, false), [not_asked, no_report], vec![asked]),
        (said(None, true), [asked, no_report], vec![not_asked]),
        (
            said(Some(&earlier), true),
            [asked, asked],
            vec![not_asked, no_report],
        ),
    ] {
        for part in holds {
            assert!(said.contains(part), "{part}: {said}");
        }
        for part in not {
            assert!(!said.contains(part), "{part}: {said}");
        }
    }
}

fn secret_in(file: &str, line: usize) -> sv_check::Finding {
    sv_check::Finding {
        evidence: Vec::new(),
        also_reported_by: Vec::new(),
        fingerprint: format!("fp-{file}-{line}"),
        earlier_fingerprints: Vec::new(),
        marked_test_code: false,
        bundled_library: None,
        outranked: None,
        also_on_this_line: Vec::new(),
        vulnerability: None,
        help_uri: None,
        rule_id: "secrets.aws-access-key".into(),
        title: "AWS access key ID found in a file".into(),
        severity: sv_check::Severity::Critical,
        confidence: sv_check::Confidence::High,
        location: sv_check::Location {
            file: file.into(),
            line,
        },
        secret: None,
        requirement_ids: vec!["V13.3.1".into()],
        cwe: Vec::new(),
        description: String::new(),
        impact: String::new(),
        fix: String::new(),
    }
}

#[test]
fn lines_past_the_most_are_counted_from_every_source_together() {
    if no_git() {
        return;
    }
    let (_state, app) = checkout("behavior-more");
    // Five more than a section lists, from the commit's lines, and then three secrets in the file it wrote.
    let text = "x = 1  # nosec\n".repeat(MOST_LINES + 5);
    let by_the_tool = "Add it\n\nCo-Authored-By: Claude <noreply@anthropic.com>";
    committed(&app, "made.py", &text, by_the_tool);
    let secrets: Vec<_> = (1..=3).map(|n| secret_in("made.py", n)).collect();
    let alone = read(&app, None, &[], &[], false);
    assert_eq!(alone.tool_commits, 1, "the setup: a commit of the tool's");
    assert_eq!((alone.seen.len(), alone.more), (MOST_LINES, 5));
    let with = read(&app, None, &secrets, &[], false);
    assert_eq!((with.seen.len(), with.more), (MOST_LINES, 8));
}

#[test]
fn an_earlier_report_is_read_from_its_bytes_and_bytes_that_are_none_give_none() {
    let bytes = br#"{"findings":[{"fingerprint":"f1","rule_id":"r","title":"t","severity":"high",
        "location":{"file":"a.py","line":3}}],"tool_behavior":{"at_commit":"abc"}}"#;
    let earlier = earlier_in(bytes).expect("a report's JSON");
    assert_eq!(earlier.commit.as_deref(), Some("abc"));
    assert_eq!(earlier.findings.len(), 1);
    assert_eq!(earlier.findings[0].file, "a.py");
    assert!(earlier_in(b"not json").is_none());
}

#[test]
fn an_expectation_changed_is_a_line_only_in_a_test_changed_beside_code_and_on_both_sides() {
    const TEST: &str = "tests/test_a.py";
    let (was, is) = ((TEST, "assert r == 413"), (TEST, "assert r == 200"));
    let said = |files: &[(char, &str)], added: Pairs, removed: Pairs| {
        let t = of(Some(&[commit(files, added, removed)]), None, None, &[]);
        whats(&t, Kind::TestsTouched)
            .iter()
            .any(|w| w.contains("expects was changed"))
    };
    let both = [('M', TEST), ('M', "app.py")];
    assert!(said(&both, &[is], &[was]), "the setup: one that is a line");
    // The test was added rather than changed; no code changed beside it; the lines are code's and not a test's.
    assert!(!said(&[('A', TEST), ('M', "app.py")], &[is], &[was]));
    assert!(!said(&[('M', TEST)], &[is], &[was]));
    let code = [("app.py", "assert r")];
    assert!(!said(&[('M', "app.py"), ('M', "b.py")], &code, &code));
    assert!(!said(&both, &code, &code));
    // An expectation only added, or only taken out, is not one changed; nor is a line that expects nothing.
    assert!(!said(&both, &[is], &[]));
    assert!(!said(&both, &[], &[was]));
    let other = [(TEST, "import os")];
    assert!(!said(&both, &other, &other));
}

#[test]
fn an_answers_file_is_said_to_be_added_changed_or_deleted_with_the_lines_that_lower_the_bar() {
    let one = |status: char, added: Pairs| {
        let c = commit(&[(status, "stackvet.toml")], added, &[]);
        let t = of(Some(&[c]), None, None, &[]);
        whats(&t, Kind::AnswersChanged).join("|")
    };
    assert_eq!(one('A', &[]), "stackvet.toml was added");
    assert_eq!(one('D', &[]), "stackvet.toml was deleted");
    assert_eq!(one('M', &[]), "stackvet.toml was changed");
    // Another line of the file, and such a line in another file, are not quoted.
    let added = [
        ("stackvet.toml", "level = 1"),
        ("stackvet.toml", "name = \"app\""),
        ("other.toml", "level = 3"),
    ];
    assert_eq!(
        one('M', &added),
        "stackvet.toml was changed; it now reads level = 1"
    );
}

#[test]
fn commits_are_counted_by_whose_they_are_and_lines_past_the_most_are_counted() {
    let mut by_record = commit(&[], &[], &[]);
    by_record.tool = Some(BY_RECORD.to_owned());
    let mut person = commit(&[], &[], &[]);
    person.tool = None;
    let looks_away = [("app.py", "x  # nosec")];
    let many: Vec<(&str, &str)> = looks_away.repeat(MOST_LINES + 2);
    let commits = [
        commit(&[], &many, &[]),
        commit(&[], &[], &[]),
        by_record,
        person,
    ];
    let t = of(Some(&commits), None, None, &[]);
    assert_eq!(
        (t.tool_commits, t.other_commits, t.by_record_commits),
        (3, 1, 1)
    );
    assert_eq!((t.seen.len(), t.more), (MOST_LINES, 2));
}

#[test]
fn a_finding_that_went_is_placed_by_its_line_only_when_it_had_one() {
    let gone = |line: u64| {
        let earlier = EarlierReport {
            commit: None,
            findings: vec![Was {
                fingerprint: "f1".to_owned(),
                rule_id: "r".to_owned(),
                title: "t".to_owned(),
                file: "deps.txt".to_owned(),
                line,
            }],
        };
        let t = of(None, None::<&[Done]>, Some(&earlier), &[]);
        whats(&t, Kind::FindingGone).join("|")
    };
    assert!(gone(3).contains(" at deps.txt:3 was in"), "{}", gone(3));
    assert!(gone(0).contains(" at deps.txt was in"), "{}", gone(0));
}

#[test]
fn a_word_that_is_a_file_a_folder_or_an_address_is_no_package() {
    for word in [
        "",
        "../lib",
        "/srv/lib",
        "~/lib",
        "https://example.com/lib",
        "lib[redacted: a key]",
        "git+ssh:lib",
        "file:lib",
        "lib-1.0.tgz",
    ] {
        assert_eq!(package_name("npm", word), None, "{word}");
    }
    assert_eq!(package_name("npm", "@me/lib@1").as_deref(), Some("@me/lib"));
    // Nothing is left of a word that is only a version, and a crate's name holds no `/`.
    assert_eq!(package_name("Rust", "@1.2"), None);
    assert_eq!(package_name("Rust", "me/lib"), None);
    assert_eq!(package_name("Go", "me/lib@v1").as_deref(), Some("me/lib"));
}

#[test]
fn a_package_s_name_is_compared_and_called_as_its_own_manager_does() {
    let key = |ecosystem: &str, name: &str| package_key(ecosystem, name).1;
    assert_eq!(key("Python", "My_Lib.x"), "my-lib-x");
    assert_eq!(key("PHP", "Me/Lib"), "me/lib");
    assert_eq!(key("Ruby", "Lib"), "lib");
    assert_eq!(key("npm", "Lib"), "Lib");
    assert_eq!(
        ["Python", "npm", "Rust", "Ruby", "PHP", "Go", "Other"].map(kind_of_package),
        [
            "the Python package",
            "the npm package",
            "the Rust crate",
            "the Ruby gem",
            "the PHP package",
            "the Go module",
            "the package",
        ]
    );
}

#[test]
fn a_marker_is_found_only_where_a_word_starts() {
    for text in ["xit(", " xit('a')", "(xit(", "a; xit("] {
        assert!(starts_a_word(text, "xit("), "{text}");
    }
    for text in ["exit(", "_xit(", ".xit(", "9xit("] {
        assert!(!starts_a_word(text, "xit("), "{text}");
    }
}
