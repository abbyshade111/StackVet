//! The lines of `claims.rs` that the first weekly Mutants run changed with no test noticing (backlog 0947), where
//! they read a sentence or a record's file: each is held here by words, a name, or a file that reads differently once
//! the line is changed. The ones that decide how a claim stands are in `claims_stands_edges_tests.rs`.

use super::*;

fn alone(sentence: &str) -> Vec<String> {
    let (words, spans) = parts(sentence);
    left_alone(sentence, &words, &spans)
}

fn named(sentence: &str) -> Vec<String> {
    let (_, spans) = parts(sentence);
    files_named(sentence, &spans)
        .into_iter()
        .map(|(_, file)| file)
        .collect()
}

#[test]
fn a_name_is_a_file_s_only_when_it_reads_as_one() {
    // The setup: plain names are taken, bare and in backticks.
    assert!(names_a_file("app.py", false));
    assert!(names_a_file("src/app.py", false));
    assert!(names_a_file("src/app", true));
    assert!(names_a_file("notes.xyz", true));

    // Longer than any name: 200 characters is the most.
    let most = format!("{}.py", "a".repeat(197));
    assert_eq!(most.len(), 200);
    assert!(names_a_file(&most, true), "200 characters is still a name");
    assert!(!names_a_file(&format!("a{most}"), true), "201 is not");
    // Each of these fails one test alone, and passes every other.
    assert!(!names_a_file("-x.py", true), "an option");
    assert!(!names_a_file("./", true), "no letter or digit in it");
    assert!(!names_a_file("../..", true));
    assert!(
        !names_a_file("a b.py", true),
        "a space is not part of a name"
    );
    assert!(!names_a_file("", true));

    // An ending is one to eight letters and digits with a letter among them.
    assert!(!names_a_file("v1.2", true), "digits alone are a version");
    assert!(
        !names_a_file("notes.b-c", true),
        "a dash is not part of an ending"
    );
    assert!(!names_a_file("x.abcdefghi", true), "nine is too long");
    assert!(names_a_file("x.abcdefgh", true), "eight is not");
    assert!(names_a_file("x.mp4", true));

    // A bare word needs an ending as well as a slash or an ending of code or settings: one is not enough.
    assert!(!names_a_file("notes.xyz", false));
    assert!(!names_a_file("src/app", false));
    assert!(names_a_file("src/notes.xyz", false));
}

#[test]
fn a_command_in_backticks_names_no_file_by_the_words_inside_it() {
    assert_eq!(named("Ran `python app.py --flag` again."), [] as [&str; 0]);
    // The setup: the same word outside backticks is named.
    assert_eq!(named("Ran python with app.py again."), ["app.py"]);
    assert_eq!(named("Ran `python x` on app.py again."), ["app.py"]);
}

#[test]
fn only_words_that_deny_a_change_say_a_file_was_left_alone() {
    // The setup: each form is read.
    assert_eq!(alone("I did not change `app.py`."), ["app.py"]);
    assert_eq!(alone("No changes to `app.py`."), ["app.py"]);
    assert_eq!(alone("Done without changing `app.py`."), ["app.py"]);
    assert_eq!(alone("`app.py` is unchanged."), ["app.py"]);

    for said in [
        // "not" with no "did", "have", or "was" before it, and first in the sentence, where nothing is before it.
        "Not changed: `app.py`.",
        "Maybe not changed `app.py`.",
        // "did" with no "not" after it.
        "I did also change `app.py`.",
        // "no" without "changes to", and "changes to" without "no".
        "There is no doubt that `app.py` broke.",
        "I made the changes to `app.py`.",
        // "without" without "changing", and "changing" without "without".
        "It works without `app.py` now.",
        "I am changing `app.py`.",
        // A file whose own name begins with the word is not the file named before it.
        "See unchanged.md for details.",
        // The sentence turns before "unchanged": the file named is the one that was changed.
        "`app.py` was updated but the rest is unchanged.",
    ] {
        assert_eq!(alone(said), [] as [&str; 0], "{said}");
    }
}

#[test]
fn what_is_left_alone_is_named_after_the_words_that_say_so_and_not_before_them() {
    assert_eq!(
        alone("This works without `a.py` changing `b.py`."),
        ["b.py"]
    );
    assert_eq!(
        alone("Done without changing `a.py` but `b.py` is new."),
        ["a.py"]
    );
}

#[test]
fn a_count_of_tests_is_the_number_one_or_two_words_before_tests_or_pass() {
    let count = |said: &str| count_in(&parts(said).0);
    assert_eq!(count("19 tests pass").as_deref(), Some("19"));
    assert_eq!(count("All 19 unit tests pass.").as_deref(), Some("19"));
    assert_eq!(
        count("ran 7 of the tests"),
        None,
        "three words on is too far"
    );
    assert_eq!(count("19"), None);
}

#[test]
fn a_commit_named_after_a_quotation_or_a_piece_of_code_has_ended_is_given() {
    // A curly quotation closes at its closing mark: what follows is the tool's own.
    assert_eq!(
        commits_named("He said \u{201c}see abc1234\u{201d} and then fixed it in def5678a."),
        ["def5678a"]
    );
    // A quotation mark inside backticks is code, and opens nothing.
    assert_eq!(
        commits_named("I ran `echo \"` and committed abc1234f."),
        ["abc1234f"]
    );
    // The setup: inside a quotation a name is quoted, not given.
    assert_eq!(
        commits_named("The log says \"abc1234f\" somewhere."),
        [] as [&str; 0]
    );
}

#[test]
fn git_s_own_options_before_the_verb_are_passed_over() {
    assert!(git_is_the_command(&["git", "--no-pager", "push"], "push"));
    assert!(git_is_the_command(
        &["git", "-C", "sub", "-q", "commit"],
        "commit"
    ));
    assert!(!git_is_the_command(
        &["git", "--no-pager", "log", "push"],
        "push"
    ));
    assert!(!git_is_the_command(&["git", "push", "--dry-run"], "push"));
}

#[test]
fn a_name_with_nothing_in_it_is_no_file_s() {
    // The setup: a folder a claim names matches a file under it, and a bare name matches a path that ends in it.
    assert!(same_file("docs/", "docs/a.md"));
    assert!(same_file("a.md", "docs/a.md"));
    // Nothing named matches nothing, even a path that ends in a slash.
    assert!(!same_file("", "docs/"));
    assert!(!same_file("./", "docs/"));
    assert!(!same_file("  ", "docs/"));
    assert!(!same_file("docs/", ""));
}

#[test]
fn a_plain_text_file_or_a_picture_is_documentation_anywhere_under_a_docs_folder() {
    assert!(is_documentation("docs/notes.txt"));
    assert!(is_documentation("app/docs/shot.png"));
    assert!(is_documentation("DOCS\\plan.svg"));
    assert!(!is_documentation("requirements.txt"));
    assert!(!is_documentation("mydocs/notes.txt"));
    assert!(is_documentation("README.md"));
}

fn scratch(name: &str) -> sv_frameworks::scratch::Scratch {
    sv_frameworks::scratch::Scratch::new_canonical(format!(
        "av-claims-edges-{name}-{}",
        std::process::id()
    ))
}

/// `len` bytes that hold nothing: one line of spaces, ended by a line break. A record of blank lines alone would do
/// as well and takes ten times as long to read, a line at a time, sixteen million times over (backlog 0980).
fn blank(len: usize) -> Vec<u8> {
    let mut bytes = vec![b' '; len];
    *bytes.last_mut().unwrap() = b'\n';
    bytes
}

#[test]
fn a_record_of_the_most_bytes_is_read_and_one_byte_more_is_not() {
    let dir = scratch("size");
    let most = usize::try_from(hook_record::MAX_BYTES).unwrap();
    let path = dir.join("record.jsonl");

    std::fs::write(&path, blank(most)).unwrap();
    let read = record_at(&path);
    assert_eq!(read.not_read, None, "exactly the most is read");

    std::fs::write(&path, blank(most + 1)).unwrap();
    assert_eq!(
        record_at(&path).not_read.as_deref(),
        Some("it is larger than av reads")
    );
}

#[test]
fn a_computer_with_no_folder_for_records_is_said_to_have_none() {
    let dir = scratch("no-folder");
    let record = record_in(None, &dir);
    assert_eq!(
        record.not_read.as_deref(),
        Some("this computer has no folder for hook records")
    );
    assert!(record.facts.is_empty());
}

#[test]
fn the_record_for_an_app_is_the_one_kept_for_its_folder_with_stackvet_s_own_beside_it() {
    let state = crate::state_home_for_tests::StateHome::new("claims-record-for");
    let app = state.root.join("app");
    std::fs::create_dir_all(&app).unwrap();
    // The setup: the record is where the hook would write it, under this test's own state folder.
    let path = hook_record::record_of(&app).expect("the state folder is set");
    assert!(path.starts_with(state.root.join("state")), "{path:?}");
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    let handed = serde_json::json!({
        "hook_event_name": "PostToolUse", "session_id": "session-one", "tool_name": "Bash",
        "tool_input": { "command": "pytest -q" },
    });
    let rules = sv_check::secrets::SecretRules::shared().expect("the rules sv ships");
    let line = hook_record::line_of(&handed, &app, "2026-12-27T10:00:00Z", rules).unwrap();
    std::fs::write(&path, format!("{line}\n")).unwrap();

    let record = record_for(&app);
    assert_eq!(record.not_read, None);
    assert_eq!(record.facts.len(), 1, "{record:?}");
    assert!(record.sessions.iter().any(|s| s == "session-one"));
    // StackVet's own record of its checks is looked for in the app's folder, and said not to be there.
    assert!(
        record
            .checks
            .not_read
            .as_deref()
            .is_some_and(|why| why.starts_with("there is none in this app's folder")),
        "{:?}",
        record.checks.not_read
    );
}
