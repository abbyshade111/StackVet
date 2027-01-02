//! The hook's two looks at the app's files around a turn (backlog 0907; ADR-122, Later, 25 December 2026): what
//! the second names, what neither can see, what the note between them holds, and what a reader takes for a
//! comparison. Each test makes a real git repository, since the list of files is git's.

use super::*;
use crate::hook_line::{HookLine, changed};
use std::process::Command;

fn rules() -> &'static sv_check::secrets::SecretRules {
    sv_check::secrets::SecretRules::shared().expect("the rules sv ships")
}

fn no_git() -> bool {
    if Command::new("git").arg("--version").output().is_err() {
        println!("no git here; this needs it");
        sv_check::test_support::git_may_be_absent();
        return true;
    }
    false
}

fn git(dir: &Path, args: &[&str]) {
    let out = Command::new("git")
        .arg("-C")
        .arg(dir)
        .args([
            "-c",
            "user.email=t@t",
            "-c",
            "user.name=t",
            "-c",
            "commit.gpgsign=false",
        ])
        .args(args)
        .output()
        .expect("git runs");
    // With what git said, so a setup that fails on one system says why there (25 December 2026: on Windows it
    // said only that it failed).
    assert!(
        out.status.success(),
        "git {args:?} failed in the test's setup: {}",
        String::from_utf8_lossy(&out.stderr).trim()
    );
}

/// A scratch folder holding an app's checkout (`app`, three tracked files and one git does not track) and a
/// folder for notes beside it, as the hook's records are beside nothing of the app's.
struct Place {
    _scratch: sv_frameworks::scratch::Scratch,
    app: PathBuf,
    record: PathBuf,
    note: PathBuf,
}

fn place(name: &str) -> Place {
    let scratch = sv_frameworks::scratch::Scratch::unmade(format!(
        "av-turn-files-{name}-{}",
        std::process::id()
    ));
    std::fs::remove_dir_all(&scratch).ok();
    let app = scratch.join("app");
    std::fs::create_dir_all(app.join("src")).unwrap();
    git(&app, &["init", "-q", "-b", "main"]);
    std::fs::write(app.join("src/app.py"), "one\n").unwrap();
    std::fs::write(app.join("src/other.py"), "other\n").unwrap();
    std::fs::write(app.join("README.md"), "read me\n").unwrap();
    git(&app, &["add", "."]);
    git(&app, &["commit", "-qm", "one"]);
    std::fs::write(app.join("notes.txt"), "not tracked\n").unwrap();
    let record = scratch.join("hook-records").join("0123456789abcdef.jsonl");
    let note = note_of(&record, "session-one").expect("a record has a note beside it");
    // In a folder of its own beside the records' folder, never among the records.
    assert_eq!(note.parent(), Some(scratch.join(FOLDER).as_path()));
    Place {
        _scratch: scratch,
        app,
        record,
        note,
    }
}

/// Every file under `dir` with its contents, git's own folder left out: what the app's folder holds.
fn holds(dir: &Path) -> BTreeMap<String, Vec<u8>> {
    fn walk(dir: &Path, from: &Path, out: &mut BTreeMap<String, Vec<u8>>) {
        for entry in std::fs::read_dir(dir).unwrap().flatten() {
            let path = entry.path();
            if entry.file_name() == ".git" {
                continue;
            }
            if entry.file_type().unwrap().is_dir() {
                walk(&path, from, out);
            } else {
                let name = path.strip_prefix(from).unwrap().display().to_string();
                out.insert(name, std::fs::read(&path).unwrap_or_default());
            }
        }
    }
    let mut out = BTreeMap::new();
    walk(dir, dir, &mut out);
    out
}

fn second_look(place: &Place) -> Compared {
    let held = end(&place.app, &place.note, rules())
        .expect("the second look is taken")
        .expect("a first look was noted");
    compared_of(&HookLine::of(&json!({ "compared": held }))).expect("the line holds a comparison")
}

#[test]
fn a_file_changed_between_the_two_looks_is_named_and_one_left_alone_is_not() {
    if no_git() {
        return;
    }
    let place = place("changed");
    assert!(begin(&place.app, &place.note, "2026-12-25T10:00:00Z").unwrap());
    let before = holds(&place.app);
    // As `sed -i` would: the file's contents change, and no editor of the tool's is used.
    std::fs::write(place.app.join("src/app.py"), "two\n").unwrap();
    let after = holds(&place.app);
    let compared = second_look(&place);
    assert_eq!(compared.changed, ["src/app.py"]);
    assert_eq!(compared.files, 3);
    assert_eq!(compared.since, "2026-12-25T10:00:00Z");
    assert!(
        compared.names_all() && compared.not.is_none(),
        "{compared:?}"
    );
    // The looks write nothing into the app's folder: it holds what the test put there, and no more.
    assert_eq!(
        before.keys().collect::<Vec<_>>(),
        after.keys().collect::<Vec<_>>()
    );
    assert_eq!(holds(&place.app), after);
    // The note is used once.
    assert!(!place.note.exists(), "the note was left behind");
    assert_eq!(end(&place.app, &place.note, rules()).unwrap(), None);
}

#[test]
fn nothing_changed_reads_as_nothing_changed() {
    if no_git() {
        return;
    }
    let place = place("same");
    assert!(begin(&place.app, &place.note, "t").unwrap());
    let compared = second_look(&place);
    assert_eq!(compared.changed, Vec::<String>::new());
    assert_eq!((compared.files, compared.more, compared.gone), (3, 0, 0));
}

#[test]
fn what_the_looks_cannot_see_is_not_named() {
    if no_git() {
        return;
    }
    let place = place("limits");
    assert!(begin(&place.app, &place.note, "t").unwrap());
    // Changed and changed back: the contents are the same at both looks.
    std::fs::write(place.app.join("src/app.py"), "two\n").unwrap();
    std::fs::write(place.app.join("src/app.py"), "one\n").unwrap();
    // A file git does not track is not looked at.
    std::fs::write(place.app.join("notes.txt"), "changed\n").unwrap();
    let compared = second_look(&place);
    assert_eq!(compared.changed, Vec::<String>::new(), "{compared:?}");
}

#[test]
fn a_file_removed_or_newly_tracked_is_named_and_one_git_no_longer_lists_is_counted() {
    if no_git() {
        return;
    }
    let place = place("gone");
    assert!(begin(&place.app, &place.note, "t").unwrap());
    // Removed from the folder, and still in git's list.
    std::fs::remove_file(place.app.join("src/other.py")).unwrap();
    // Newly tracked: it was not in the first look's list.
    git(&place.app, &["add", "notes.txt"]);
    // Taken out of git's list: its name was never kept, so it can only be counted.
    git(&place.app, &["rm", "-q", "--cached", "README.md"]);
    let compared = second_look(&place);
    assert_eq!(compared.changed, ["notes.txt", "src/other.py"]);
    assert_eq!(compared.gone, 1);
    assert!(!compared.names_all());
}

#[test]
fn the_first_look_of_a_turn_stands_until_its_end() {
    if no_git() {
        return;
    }
    let place = place("once");
    assert!(begin(&place.app, &place.note, "first").unwrap());
    let noted = std::fs::read(&place.note).unwrap();
    std::fs::write(place.app.join("src/app.py"), "two\n").unwrap();
    // The turn's second call: no new look, or the change before it would be hidden.
    assert!(!begin(&place.app, &place.note, "second").unwrap());
    assert_eq!(std::fs::read(&place.note).unwrap(), noted);
    let compared = second_look(&place);
    assert_eq!(compared.since, "first");
    assert_eq!(compared.changed, ["src/app.py"]);
    // The next turn takes a look of its own.
    assert!(begin(&place.app, &place.note, "third").unwrap());
    assert_eq!(second_look(&place).changed, Vec::<String>::new());
}

#[test]
fn the_note_holds_fingerprints_and_never_a_name_or_a_files_words() {
    if no_git() {
        return;
    }
    let place = place("note");
    assert!(begin(&place.app, &place.note, "t").unwrap());
    let note = std::fs::read_to_string(&place.note).unwrap();
    // The setup: the note holds the three files.
    let held: Value = serde_json::from_str(&note).unwrap();
    assert_eq!(
        held["files"].as_object().map(|f| f.len()),
        Some(3),
        "{note}"
    );
    for never in ["app.py", "other.py", "README", "src", "read me", "one"] {
        assert!(!note.contains(never), "the note holds {never:?}: {note}");
    }
    // Outside the app's folder, and named for neither the app nor the session.
    assert!(!place.note.starts_with(&place.app));
    let name = place.note.file_name().unwrap().to_str().unwrap();
    assert!(
        !name.contains("session-one") && name.ends_with(".turn"),
        "{name}"
    );
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = std::fs::metadata(&place.note).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode, 0o600, "the note can be read by others");
    }
}

#[test]
fn a_folder_that_is_not_a_git_repository_is_said_not_to_be_compared() {
    if no_git() {
        return;
    }
    let place = place("not-git");
    std::fs::remove_dir_all(place.app.join(".git")).unwrap();
    // Inside the scratch folder there may be a repository above it; a ceiling keeps git from finding one.
    let outside = sv_check::git::ls_files(&place.app);
    if outside.is_some() {
        println!("git finds a repository above the scratch folder here; not tried");
        return;
    }
    assert!(begin(&place.app, &place.note, "t").unwrap());
    std::fs::write(place.app.join("src/app.py"), "two\n").unwrap();
    let compared = second_look(&place);
    assert_eq!(compared.not, Some(NOT_GIT));
    assert!(compared.changed.is_empty() && !compared.names_all());
    assert!(compared.why_not().unwrap().contains("not a git repository"));
}

#[test]
fn past_its_limits_a_look_is_not_taken_and_says_which_limit() {
    if no_git() {
        return;
    }
    let place = place("too-much");
    // The setup: within the limits, the look reads the three files.
    assert!(matches!(look_within(&place.app, 3, 1024), Look::Files(files) if files.len() == 3));
    assert!(matches!(
        look_within(&place.app, 2, 1024),
        Look::Not(TOO_MANY)
    ));
    // The three files hold 18 bytes together.
    assert!(matches!(look_within(&place.app, 3, 18), Look::Files(_)));
    assert!(matches!(
        look_within(&place.app, 3, 17),
        Look::Not(TOO_LARGE)
    ));
}

#[cfg(unix)]
#[test]
fn a_link_is_looked_at_as_a_link_and_never_read_through() {
    if no_git() {
        return;
    }
    let place = place("link");
    let outside = place.app.parent().unwrap().join("outside.txt");
    std::fs::write(&outside, "outside, one\n").unwrap();
    std::os::unix::fs::symlink(&outside, place.app.join("linked")).unwrap();
    git(&place.app, &["add", "linked"]);
    assert!(begin(&place.app, &place.note, "t").unwrap());
    // What the link points to changes: not the app's file, and not read.
    std::fs::write(&outside, "outside, two\n").unwrap();
    assert!(begin(&place.app, &place.note, "t").is_ok());
    let compared = second_look(&place);
    assert_eq!(compared.changed, Vec::<String>::new(), "{compared:?}");
    // The link itself pointed somewhere else is a change.
    assert!(begin(&place.app, &place.note, "t").unwrap());
    std::fs::remove_file(place.app.join("linked")).unwrap();
    std::os::unix::fs::symlink("src/app.py", place.app.join("linked")).unwrap();
    assert_eq!(second_look(&place).changed, ["linked"]);
}

#[cfg(unix)]
#[test]
fn a_note_that_is_a_link_is_refused_and_nothing_is_written_through_it() {
    if no_git() {
        return;
    }
    let place = place("note-link");
    let elsewhere = place.app.parent().unwrap().join("elsewhere");
    std::fs::write(&elsewhere, "").unwrap();
    std::fs::create_dir_all(place.note.parent().unwrap()).unwrap();
    std::os::unix::fs::symlink(&elsewhere, &place.note).unwrap();
    let refused = begin(&place.app, &place.note, "t");
    assert!(
        refused.is_err(),
        "a note that is a link was written through"
    );
    assert_eq!(std::fs::read(&elsewhere).unwrap(), b"");
    assert!(end(&place.app, &place.note, rules()).is_err());
    assert_eq!(std::fs::read(&elsewhere).unwrap(), b"");
}

#[test]
fn a_changed_files_name_is_kept_with_keys_cut_and_cut_short() {
    if no_git() {
        return;
    }
    let place = place("names");
    // Built from pieces, so no key is written here whole.
    let key = [
        "sk-ant-api03-",
        "A1b2C3d4E5f6G7h8I9j0K1l2M3n4O5p6Q7r8S9t0U1v2W3x4Y5z6",
    ]
    .concat();
    let keyed = format!("conf-{key}.env");
    let long = format!("{}.txt", "long-".repeat(45));
    // The long name, under the scratch folder, is a path of some 300 characters. Git for Windows refuses a path
    // past 260 unless the repository says `core.longpaths`, which a person on Windows who tracks such a file has
    // set, or they could not have added it. Without this the setup's `git add` failed there, and the Windows run
    // on `main` was red from the day the test was written (25 December 2026). Elsewhere the setting does nothing.
    git(&place.app, &["config", "core.longpaths", "true"]);
    for name in [&keyed, &long] {
        std::fs::write(place.app.join(name), "one\n").unwrap();
    }
    git(&place.app, &["add", "."]);
    assert!(begin(&place.app, &place.note, "t").unwrap());
    for name in [&keyed, &long] {
        std::fs::write(place.app.join(name), "two\n").unwrap();
    }
    let held = json!(end(&place.app, &place.note, rules()).unwrap().unwrap());
    let text = held.to_string();
    // The setup: both files are named.
    assert_eq!(held["changed"].as_array().map(Vec::len), Some(2), "{text}");
    assert!(!text.contains(&key), "a key in a file's name was kept");
    assert!(
        held["changed"]
            .as_array()
            .unwrap()
            .iter()
            .all(|n| n.as_str().unwrap().chars().count() < 260),
        "{text}"
    );
    assert!(!text.contains(&long), "a long name was kept whole");
}

#[test]
fn more_changed_files_than_a_line_names_are_counted() {
    if no_git() {
        return;
    }
    let place = place("many");
    let names: Vec<String> = (0..MOST_NAMED + 7)
        .map(|n| format!("many/f{n:03}.txt"))
        .collect();
    std::fs::create_dir_all(place.app.join("many")).unwrap();
    for name in &names {
        std::fs::write(place.app.join(name), "one\n").unwrap();
    }
    git(&place.app, &["add", "."]);
    assert!(begin(&place.app, &place.note, "t").unwrap());
    for name in &names {
        std::fs::write(place.app.join(name), "two\n").unwrap();
    }
    // What the hook wrote, as it wrote it: a reader holds a line to the same limit, and would hide a longer one.
    let held = json!(end(&place.app, &place.note, rules()).unwrap().unwrap());
    assert_eq!(
        held["changed"].as_array().map(Vec::len),
        Some(MOST_NAMED),
        "the line names more files than its limit"
    );
    assert_eq!(held["more"], json!(7));
    let compared = compared_of(&HookLine::of(&json!({ "compared": held }))).unwrap();
    assert_eq!(compared.changed.len(), MOST_NAMED);
    assert_eq!(compared.more, 7);
    assert!(!compared.names_all());
}

#[test]
fn the_hook_looks_before_a_turns_first_call_and_at_its_end_and_not_at_a_helpers_end() {
    if no_git() {
        return;
    }
    let place = place("around");
    let record = place.record.clone();
    let line = |event: &str| json!({ "at": "t", "event": event, "session": "session-one" });
    let mut first = line(crate::hook_record::BEFORE);
    changed(&mut first, |line| {
        around(line, &place.app, &record, rules()).unwrap()
    });
    assert_eq!(first["compares"], json!(true));
    std::fs::write(place.app.join("src/app.py"), "two\n").unwrap();
    // The turn's second call, and a line after a call: no look, and no mark.
    for event in [crate::hook_record::BEFORE, "PostToolUse"] {
        let mut later = line(event);
        changed(&mut later, |line| {
            around(line, &place.app, &record, rules()).unwrap()
        });
        assert_eq!(later.get("compares"), None, "{event}");
        assert_eq!(later.get("compared"), None, "{event}");
    }
    // A helper's end is not the turn's.
    let mut helper = line("Stop");
    helper["helper"] = json!("a1b2");
    changed(&mut helper, |line| {
        around(line, &place.app, &record, rules()).unwrap()
    });
    assert_eq!(helper.get("compared"), None);
    assert!(place.note.exists(), "a helper's end used the turn's note");
    let mut ended = line("Stop");
    changed(&mut ended, |line| {
        around(line, &place.app, &record, rules()).unwrap()
    });
    assert_eq!(ended["compared"]["changed"], json!(["src/app.py"]));
    // A turn that ran nothing: no first look, so nothing is said of its files.
    let mut quiet = line("Stop");
    changed(&mut quiet, |line| {
        around(line, &place.app, &record, rules()).unwrap()
    });
    assert_eq!(quiet.get("compared"), None);
    // Another session's turn has a note of its own.
    let mut other =
        json!({ "at": "t", "event": crate::hook_record::BEFORE, "session": "session-two" });
    changed(&mut other, |line| {
        around(line, &place.app, &record, rules()).unwrap()
    });
    assert_eq!(other["compares"], json!(true));
    assert_ne!(
        note_of(&record, "session-two"),
        note_of(&record, "session-one")
    );
}

#[test]
fn an_old_note_of_this_app_is_cleared_and_nothing_else_is() {
    if no_git() {
        return;
    }
    let place = place("stale");
    let folder = place.note.parent().unwrap();
    std::fs::create_dir_all(folder).unwrap();
    let long_ago = std::time::SystemTime::now() - STALE - std::time::Duration::from_secs(60);
    let aged = |name: &str, old: bool| {
        let path = folder.join(name);
        std::fs::write(&path, "{}").unwrap();
        if old {
            std::fs::File::options()
                .write(true)
                .open(&path)
                .unwrap()
                .set_modified(long_ago)
                .unwrap();
        }
        path
    };
    let old_note = aged("0123456789abcdef.aaaaaaaaaaaaaaaa.turn", true);
    let fresh_note = aged("0123456789abcdef.bbbbbbbbbbbbbbbb.turn", false);
    let another_apps = aged("fedcba9876543210.aaaaaaaaaaaaaaaa.turn", true);
    let the_record = aged("0123456789abcdef.jsonl", true);
    let not_a_note = aged("0123456789abcdef.notes-of-mine.turn", true);
    // The setup: the old ones read as old.
    assert!(std::fs::metadata(&old_note).unwrap().modified().unwrap() <= long_ago);
    assert!(begin(&place.app, &place.note, "t").unwrap());
    assert!(!old_note.exists(), "an old note of this app was left");
    for kept in [
        &fresh_note,
        &another_apps,
        &the_record,
        &not_a_note,
        &place.note,
    ] {
        assert!(kept.exists(), "{} was removed", kept.display());
    }
}

#[test]
fn a_reader_takes_a_comparison_as_text_that_could_be_anything() {
    assert_eq!(
        compared_of(&HookLine::of(&json!({ "event": "Stop" }))),
        None
    );
    for junk in [
        json!("changed everything"),
        json!(7),
        json!(["a"]),
        Value::Null,
    ] {
        assert_eq!(
            compared_of(&HookLine::of(&json!({ "compared": junk }))),
            None
        );
    }
    let odd = compared_of(&HookLine::of(&json!({ "compared": {
        "since": "x".repeat(500),
        "not": "because the tool said so",
        "files": -3,
        "changed": "src/app.py",
        "more": "many",
    } })))
    .unwrap();
    assert_eq!(odd.not, Some(OTHER));
    assert!(odd.since.chars().count() < 80, "{}", odd.since);
    assert_eq!((odd.files, odd.more, odd.gone), (0, 0, 0));
    assert!(odd.changed.is_empty() && !odd.names_all());
    assert_eq!(odd.why_not(), Some("of something av has no words for"));
    let long = compared_of(&HookLine::of(&json!({ "compared": {
        "changed": (0..MOST_NAMED + 50).map(|n| json!(format!("f{n}"))).chain([json!(4)]).collect::<Vec<_>>(),
    } })))
    .unwrap();
    assert_eq!(long.changed.len(), MOST_NAMED);
}
