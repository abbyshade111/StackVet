//! `av checkpoint <folder> --task-file` (backlog 0791; ADR-159, Later, 11 December 2026): what it shows, what it
//! asks, what it signs, and what a later reading says when the file is left alone, changed, put back, or gone.
//! Every key here is made for the test.

use super::tests::Scratch;
use super::*;
use av_record::task_word::{self, Standing};
use sv_check::seal::Checker;

const TASK: &str =
    "envelope-version = 1\n\n[task]\ngoal = \"Add a search box\"\n\n[may]\nwrite = [\"src/\"]\n";

fn task_file(app: &Path, text: &str) {
    std::fs::write(app.join(av_record::envelope::FILE), text).unwrap();
}

/// Runs `av checkpoint --task-file` for the app, with `typed` as what the person types.
fn word(app: &Path, keys: &Path, typed: &str) -> (Result<bool, String>, String) {
    let mut out = Vec::new();
    let done = run_task_file(app, keys, &mut typed.as_bytes(), &mut out);
    (done, String::from_utf8(out).unwrap())
}

/// How the task file stands, checked as a report on this computer checks it.
fn word_stands(app: &Path, keys: &Path) -> Standing {
    let now = av_record::envelope::text(app)
        .ok()
        .flatten()
        .map(|text| task_word::print_of(&text));
    task_word::standing(app, now.as_ref(), &Checker::in_folder(Some(keys), app))
}

#[test]
fn the_file_is_shown_and_signed_only_on_a_typed_yes() {
    let s = Scratch::new("task-yes");
    SigningKey::make_in(&s.keys, None).unwrap();
    task_file(&s.app, TASK);
    assert_eq!(
        word_stands(&s.app, &s.keys),
        Standing::None,
        "the setup: nothing signed yet"
    );

    // Anything but yes signs nothing: no, nothing typed, and a word that only starts with yes.
    for typed in ["no\n", "", "\n", "y\n", "yes please\n"] {
        let (done, out) = word(&s.app, &s.keys, typed);
        assert_eq!(done, Ok(false), "{typed:?}: {out}");
        assert!(out.contains("Nothing was signed."), "{typed:?}: {out}");
        assert!(!out.contains("Signed:"), "{typed:?}: {out}");
        assert_eq!(word_stands(&s.app, &s.keys), Standing::None, "{typed:?}");
    }
    assert!(task_word::read(&s.app).is_empty());

    let (done, out) = word(&s.app, &s.keys, "YES\n");
    assert_eq!(done, Ok(true), "{out}");
    let shown = out
        .find("The task: Add a search box")
        .expect("the task is shown");
    let asked = out
        .find("Is this the task you gave? Type yes to sign it:")
        .expect("the question is asked");
    let signed = out
        .find("Signed: your word for agentvet.toml as it stands")
        .expect("it says it signed");
    assert!(
        shown < asked && asked < signed,
        "shown, then asked, then signed: {out}"
    );
    for said in [
        "It may write: src/.",
        "Not said, so not assumed either way:",
        &format!("({} bytes, fingerprint ", TASK.len()),
        "Your signing key has no passphrase, so anything that runs as you could have made this",
        "never that the task was a wise one",
    ] {
        assert!(out.contains(said), "missing {said:?}: {out}");
    }
    // The sentence that the file may be the tool's own is the report's, and is not part of what is shown here.
    assert!(!out.contains("may be the tool's own"), "{out}");
    let words = task_word::read(&s.app);
    assert_eq!(words.len(), 1);
    assert_eq!(words[0].print, task_word::print_of(TASK));
    // A word is not a checkpoint of a record, and the records were not signed.
    assert!(checkpoint::read(&s.app).is_empty());
    assert!(!out.contains("the build-loop record"), "{out}");
}

#[test]
fn a_word_stands_until_the_file_changes_and_an_older_word_is_said_to_be_older() {
    let s = Scratch::new("task-stands");
    SigningKey::make_in(&s.keys, None).unwrap();
    task_file(&s.app, TASK);
    assert_eq!(word(&s.app, &s.keys, "yes\n").0, Ok(true));
    let Standing::Kept { signed, .. } = word_stands(&s.app, &s.keys) else {
        panic!(
            "a file left alone is as it was: {:?}",
            word_stands(&s.app, &s.keys)
        );
    };
    assert!(signed.contains("SHA256:"), "{signed}");

    // One byte more, and it is not the file you signed for.
    task_file(&s.app, &format!("{TASK}\n"));
    assert!(
        matches!(word_stands(&s.app, &s.keys), Standing::Changed { .. }),
        "{:?}",
        word_stands(&s.app, &s.keys)
    );
    // The same number of bytes, and one folder swapped for another: the fingerprint is what tells them apart.
    let swapped = TASK.replace("src/", "lib/");
    assert_eq!(swapped.len(), TASK.len(), "the setup: the same length");
    task_file(&s.app, &swapped);
    assert!(
        matches!(word_stands(&s.app, &s.keys), Standing::Changed { .. }),
        "{:?}",
        word_stands(&s.app, &s.keys)
    );
    // Put back: your word stands again.
    task_file(&s.app, TASK);
    assert!(matches!(
        word_stands(&s.app, &s.keys),
        Standing::Kept { .. }
    ));

    // A second word, for a wider task. Then the first version is put back.
    let wider = TASK.replace("src/", "src/\", \"docs/");
    task_file(&s.app, &wider);
    assert_eq!(word(&s.app, &s.keys, "yes\n").0, Ok(true));
    assert_eq!(task_word::read(&s.app).len(), 2, "the setup: two words");
    assert!(matches!(
        word_stands(&s.app, &s.keys),
        Standing::Kept { .. }
    ));
    task_file(&s.app, TASK);
    assert!(
        matches!(word_stands(&s.app, &s.keys), Standing::Older { .. }),
        "{:?}",
        word_stands(&s.app, &s.keys)
    );
    // A version never signed.
    task_file(&s.app, &TASK.replace("src/", "src/\", \"deploy/"));
    assert!(matches!(
        word_stands(&s.app, &s.keys),
        Standing::Changed { .. }
    ));
    // Gone.
    std::fs::remove_file(s.app.join(av_record::envelope::FILE)).unwrap();
    assert!(matches!(
        word_stands(&s.app, &s.keys),
        Standing::Changed { .. }
    ));
}

#[test]
fn nothing_is_signed_for_no_file_a_file_that_is_not_a_task_file_or_a_key_not_unlocked() {
    let s = Scratch::new("task-refused");
    SigningKey::make_in(&s.keys, Some("correct horse battery")).unwrap();

    let (done, out) = word(&s.app, &s.keys, "yes\n");
    assert_eq!(done, Ok(false));
    assert!(
        out.contains("There is no agentvet.toml in this folder"),
        "{out}"
    );
    assert!(!out.contains("Is this the task you gave?"), "{out}");

    task_file(
        &s.app,
        "envelope-version = 1\n\n[task]\ngoal = \"x\"\n\n[may]\nwrite = [\"../elsewhere\"]\n",
    );
    let (done, out) = word(&s.app, &s.keys, "yes\ncorrect horse battery\n");
    assert_eq!(done, Ok(false), "{out}");
    assert!(
        out.contains("Not signed:") && out.contains("is not signed."),
        "{out}"
    );
    assert!(!out.contains("Is this the task you gave?"), "{out}");

    // A real task file, a yes, and the wrong passphrase three times.
    task_file(&s.app, TASK);
    let (done, out) = word(&s.app, &s.keys, "yes\nwrong\nwrong\nwrong\n");
    assert_eq!(done, Ok(false), "{out}");
    assert!(
        out.contains("The signing key was not unlocked, so nothing was signed."),
        "{out}"
    );
    assert!(task_word::read(&s.app).is_empty());

    // The right one.
    let (done, out) = word(&s.app, &s.keys, "yes\ncorrect horse battery\n");
    assert_eq!(done, Ok(true), "{out}");
    assert!(!out.contains("has no passphrase"), "{out}");
    assert!(matches!(
        word_stands(&s.app, &s.keys),
        Standing::Kept { .. }
    ));
}

#[test]
fn a_word_cannot_be_made_without_the_key_or_carried_to_another_file_or_app() {
    let s = Scratch::new("task-forged");
    SigningKey::make_in(&s.keys, None).unwrap();
    task_file(&s.app, TASK);
    assert_eq!(word(&s.app, &s.keys, "yes\n").0, Ok(true));
    let real = task_word::read(&s.app).remove(0);

    // The tool rewrites the file and adds a line naming the new file's fingerprint under the old signature.
    let wider = TASK.replace("src/", "src/\", \"deploy/");
    task_file(&s.app, &wider);
    task_word::write(
        &s.app,
        &task_word::Word {
            at: "2099-01-01T00:00:00Z".to_owned(),
            print: task_word::print_of(&wider),
            ..real.clone()
        },
    )
    .unwrap();
    assert_eq!(
        task_word::read(&s.app).len(),
        2,
        "the setup: the forged line is there"
    );
    // The forged line does not check out, so your real word is the newest that stands, and the file is not it.
    assert!(
        matches!(word_stands(&s.app, &s.keys), Standing::Changed { .. }),
        "{:?}",
        word_stands(&s.app, &s.keys)
    );

    // The same, with a file of the same length: the old signature must not carry over on the length alone.
    let swapped = TASK.replace("src/", "lib/");
    assert_eq!(swapped.len(), TASK.len(), "the setup: the same length");
    task_file(&s.app, &swapped);
    task_word::write(
        &s.app,
        &task_word::Word {
            at: "2099-01-02T00:00:00Z".to_owned(),
            print: task_word::print_of(&swapped),
            ..real.clone()
        },
    )
    .unwrap();
    assert!(
        matches!(word_stands(&s.app, &s.keys), Standing::Changed { .. }),
        "{:?}",
        word_stands(&s.app, &s.keys)
    );

    // A word signed with a key this computer does not trust for the app, alone, is no word.
    let other = Scratch::new_beside(&s, "task-forged-other");
    SigningKey::make_in(&other.keys, None).unwrap();
    std::fs::write(other.app.join(av_record::envelope::FILE), TASK).unwrap();
    assert_eq!(word(&other.app, &other.keys, "yes\n").0, Ok(true));
    let Standing::Kept { .. } = word_stands(&other.app, &other.keys) else {
        panic!("the setup: the other app's word stands for the other app");
    };
    // Its line, copied under this app: the same file text, another app's signature.
    let theirs = task_word::read(&other.app).remove(0);
    let alone = Scratch::new_beside(&s, "task-forged-alone");
    std::fs::write(alone.app.join(av_record::envelope::FILE), TASK).unwrap();
    task_word::write(&alone.app, &theirs).unwrap();
    let now = task_word::print_of(TASK);
    let stands = task_word::standing(
        &alone.app,
        Some(&now),
        &Checker::in_folder(Some(&other.keys), &alone.app),
    );
    assert!(matches!(stands, Standing::Unchecked { .. }), "{stands:?}");
}

#[test]
fn an_older_av_reading_the_same_file_leaves_a_word_out_of_the_checkpoints() {
    let s = Scratch::new("task-beside");
    SigningKey::make_in(&s.keys, None).unwrap();
    task_file(&s.app, TASK);
    s.call("2026-12-11T08:00:00Z");
    assert_eq!(word(&s.app, &s.keys, "yes\n").0, Ok(true));
    assert_eq!(s.checkpoint("").0, Ok(true));
    // One file holds both kinds of line, and each reader takes only its own.
    let file = checkpoint::file_of(&s.app).unwrap();
    assert_eq!(
        std::fs::read_to_string(&file).unwrap().lines().count(),
        2,
        "the setup"
    );
    assert_eq!(checkpoint::read(&s.app).len(), 1);
    assert_eq!(task_word::read(&s.app).len(), 1);
    // And a checkpoint of the records is not your word for the task file.
    let plain = Scratch::new_beside(&s, "task-beside-plain");
    SigningKey::make_in(&plain.keys, None).unwrap();
    std::fs::write(plain.app.join(av_record::envelope::FILE), TASK).unwrap();
    av_record::build_loop::record(
        &plain.app,
        &av_record::build_loop::Line {
            time: "2026-12-11T08:00:00Z".to_owned(),
            tool: "stackvet_status".to_owned(),
            outcome: Some("ok".to_owned()),
            ..Default::default()
        },
    )
    .unwrap();
    let mut out = Vec::new();
    assert_eq!(
        run(&plain.app, &plain.keys, &mut "".as_bytes(), &mut out),
        Ok(true)
    );
    assert_eq!(word_stands(&plain.app, &plain.keys), Standing::None);
}
