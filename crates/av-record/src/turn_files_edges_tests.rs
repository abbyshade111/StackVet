//! The edges of the hook's two looks (backlog 0951; ADR-122): each limit at the last size allowed and the first one
//! not, a change far into a large file, what a line leaves out when there is nothing to say, and which old notes are
//! cleared. The rest of what the looks do is in `turn_files_tests.rs`.

use super::*;
use crate::hook_line::HookLine;

fn rules() -> &'static sv_check::secrets::SecretRules {
    sv_check::secrets::SecretRules::shared().expect("the rules sv ships")
}

fn scratch(name: &str) -> sv_frameworks::scratch::Scratch {
    let dir = sv_frameworks::scratch::Scratch::unmade(format!(
        "av-turn-edges-{name}-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// An app whose files git tracks, or `None` where there is no git. `files` are written and added.
fn app(dir: &Path, files: &[String]) -> Option<PathBuf> {
    let app = dir.join("app");
    std::fs::create_dir_all(&app).unwrap();
    let git = |args: &[&str]| {
        std::process::Command::new("git")
            .arg("-C")
            .arg(&app)
            .args(args)
            .output()
    };
    if git(&["--version"]).is_err() {
        println!("no git here; this needs it");
        sv_check::test_support::git_may_be_absent();
        return None;
    }
    for file in files {
        std::fs::write(app.join(file), "one\n").unwrap();
    }
    for args in [["init", "-q"], ["add", "."]] {
        assert!(git(&args).unwrap().status.success(), "git {args:?}");
    }
    // The setup: git lists every file, or a count below would be of nothing.
    let listed = sv_check::git::ls_files(&app).expect("git lists the files");
    assert_eq!(listed.len(), files.len());
    Some(app)
}

#[test]
fn the_limits_are_the_sizes_the_records_give() {
    assert_eq!(MOST_BYTES, 134_217_728, "128 MB");
    assert_eq!(PIECE, 1_048_576, "1 MB");
    assert_eq!(MOST_NOTE, 4_194_304, "4 MB");
    assert_eq!(STALE.as_secs(), 604_800, "seven days");
}

#[test]
fn a_change_past_the_first_piece_of_a_file_changes_its_fingerprint() {
    let dir = scratch("pieces");
    let file = dir.join("large.bin");
    let mut piece = [0u8; 4];
    let mut of = |contents: &str| {
        std::fs::write(&file, contents).unwrap();
        of_file(&file, &mut piece).unwrap()
    };
    let first = of("aaaabbbbcc");
    assert_eq!(first, of("aaaabbbbcc"), "the same words, the same print");
    // In the first piece, in the second, in the last and shorter one, and past where the file ended.
    for other in ["Xaaabbbbcc", "aaaaXbbbcc", "aaaabbbbXc", "aaaabbbbccX"] {
        assert_ne!(first, of(other), "{other}");
    }
    // A file that ends where a piece does.
    assert_ne!(of("aaaabbbb"), of("aaaabbbX"));
}

#[test]
fn a_folder_where_a_file_was_is_something_else_and_not_a_file_that_could_not_be_read() {
    let dir = scratch("folder");
    let mut piece = [0u8; 4];
    assert_eq!(contents(&dir, &mut piece), "other");
    assert_eq!(contents(&dir.join("not-there"), &mut piece), "absent");
}

#[test]
fn a_note_is_old_only_past_the_time_it_may_lie() {
    assert!(!is_stale(STALE));
    assert!(is_stale(STALE + std::time::Duration::from_nanos(1)));
}

#[test]
fn only_a_file_named_as_a_note_is_named_is_cleared() {
    let dir = scratch("names");
    let long_ago = std::time::SystemTime::now() - STALE - std::time::Duration::from_secs(60);
    let aged = |name: &str| {
        let path = dir.join(name);
        std::fs::write(&path, "{}").unwrap();
        let file = std::fs::File::options().write(true).open(&path).unwrap();
        file.set_modified(long_ago).unwrap();
        path
    };
    let a_note = aged("0123456789abcdef.aaaaaaaaaaaaaaaa.turn");
    let too_short = aged("0123456789abcdef.abc.turn");
    let not_a_print = aged("0123456789abcdef.zzzzzzzzzzzzzzzz.turn");
    clear_stale(&dir.join("0123456789abcdef.bbbbbbbbbbbbbbbb.turn"));
    assert!(!a_note.exists(), "the setup: an old note is cleared");
    assert!(too_short.exists(), "sixteen characters, and no fewer");
    assert!(not_a_print.exists(), "hex characters, and no others");
}

#[test]
fn a_note_is_read_up_to_its_limit_and_one_past_it_is_not_taken_as_read() {
    let dir = scratch("note-size");
    let Some(app) = app(&dir, &["a.txt".to_owned()]) else {
        return;
    };
    let note = dir.join("n.turn");
    // Spaces after the note's end leave it good JSON, so only its size can be why it is not read.
    let second_look_at = |size: u64| {
        assert!(begin(&app, &note, "t").unwrap());
        let mut text = std::fs::read_to_string(&note).unwrap();
        text.push_str(&" ".repeat(usize::try_from(size).unwrap() - text.len()));
        std::fs::write(&note, &text).unwrap();
        assert_eq!(std::fs::metadata(&note).unwrap().len(), size, "the setup");
        json!(
            end(&app, &note, rules())
                .unwrap()
                .expect("a first look was noted")
        )
    };
    let whole = second_look_at(MOST_NOTE);
    assert_eq!(whole.get("not"), None, "{whole}");
    assert_eq!(whole["files"], json!(1));
    let past = second_look_at(MOST_NOTE + 1);
    assert_eq!(past["not"], json!(NO_START), "{past}");
}

#[test]
fn a_line_that_names_every_changed_file_says_nothing_of_more_or_of_any_gone() {
    let dir = scratch("exactly");
    let names: Vec<String> = (0..MOST_NAMED).map(|n| format!("f{n:03}.txt")).collect();
    let Some(app) = app(&dir, &names) else {
        return;
    };
    let note = dir.join("n.turn");
    assert!(begin(&app, &note, "t").unwrap());
    for name in &names {
        std::fs::write(app.join(name), "two\n").unwrap();
    }
    let held = json!(end(&app, &note, rules()).unwrap().unwrap());
    assert_eq!(held["changed"].as_array().map(Vec::len), Some(MOST_NAMED));
    assert_eq!(held.get("more"), None, "{held}");
    assert_eq!(held.get("gone"), None, "{held}");
}

#[test]
fn a_turn_that_changed_no_file_is_written_with_an_empty_list_and_not_with_none() {
    // The empty list is what says the two looks were set side by side and no file differed.
    let dir = scratch("nothing-changed");
    let Some(app) = app(&dir, &["a.txt".to_owned()]) else {
        return;
    };
    let note = dir.join("n.turn");
    assert!(begin(&app, &note, "t").unwrap());
    let held = json!(end(&app, &note, rules()).unwrap().unwrap());
    assert_eq!(held, json!({ "since": "t", "files": 1, "changed": [] }));
}

#[test]
fn each_reason_a_turn_was_not_compared_is_said_in_its_own_words() {
    let why = |not: &str| {
        compared_of(&HookLine::of(&json!({ "compared": { "not": not } })))
            .unwrap()
            .why_not()
            .expect("a reason was given")
    };
    for (not, says) in [
        (NOT_GIT, "is not a git repository"),
        (TOO_MANY, "tracks more files there"),
        (TOO_LARGE, "are larger together"),
        (NO_START, "at the turn's first call could not be read"),
        ("anything else", "av has no words for"),
    ] {
        assert!(why(not).contains(says), "{not}: {}", why(not));
    }
}
