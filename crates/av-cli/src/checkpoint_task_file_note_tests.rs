//! A plain `av checkpoint` says whether the task file is signed as it stands now, and how to sign it when it is not
//! (backlog 0832): it signs the records alone, and an owner who edited the task file mid-run was not told their edit
//! stayed unsigned. Every key here is made for the test.

use super::tests::Scratch;
use super::*;

const TASK: &str =
    "envelope-version = 1\n\n[task]\ngoal = \"Add a search box\"\n\n[may]\nwrite = [\"src/\"]\n";

fn task_file(app: &Path, text: &str) {
    std::fs::write(app.join(av_record::envelope::FILE), text).unwrap();
}

#[test]
fn a_plain_checkpoint_says_how_the_task_file_stands_and_signs_only_the_records() {
    let s = Scratch::new("note");
    SigningKey::make_in(&s.keys, None).unwrap();
    s.call("2026-12-19T04:00:00Z");

    // No task file: nothing said of one.
    let (done, out) = s.checkpoint("");
    assert_eq!(done, Ok(true), "{out}");
    assert!(!out.contains("task file"), "{out}");

    // A task file the owner never signed: said, with how to sign it, and still not signed.
    task_file(&s.app, TASK);
    let (_, out) = s.checkpoint("");
    assert!(
        out.contains("is not signed as it stands now: no word of yours was ever recorded for it"),
        "{out}"
    );
    assert!(out.contains("--task-file"), "{out}");
    assert!(
        av_record::task_word::read(&s.app).is_empty(),
        "a plain checkpoint signed the task file"
    );

    // Signed with --task-file: said as signed.
    let mut said = Vec::new();
    assert_eq!(
        run_task_file(&s.app, &s.keys, &mut "yes\n".as_bytes(), &mut said),
        Ok(true)
    );
    let (_, out) = s.checkpoint("");
    assert!(
        out.contains("is signed as it stands now, by your word of"),
        "{out}"
    );

    // Edited after the word, as the owner edited Watch Later's: said as changed.
    task_file(&s.app, &TASK.replace("src/", "src/\", \"SECURITY.md"));
    let (_, out) = s.checkpoint("");
    assert!(out.contains("it has changed since your word of"), "{out}");
}

#[test]
fn with_no_record_to_sign_it_still_says_how_the_task_file_stands() {
    let s = Scratch::new("note-empty");
    SigningKey::make_in(&s.keys, None).unwrap();
    task_file(&s.app, TASK);
    let (done, out) = s.checkpoint("");
    assert_eq!(done, Ok(false), "{out}");
    assert!(
        out.contains("No record of this app has anything to sign."),
        "{out}"
    );
    assert!(out.contains("is not signed as it stands now"), "{out}");
}
