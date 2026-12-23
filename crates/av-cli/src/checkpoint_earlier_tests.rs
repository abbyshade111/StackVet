//! `av checkpoint` over a record that no longer passes through a checkpoint signed before (23 December 2026). A
//! record's chain has no key, so a record rewritten whole checks out by itself. The next `av checkpoint` signed it
//! without a word, and every report after read the newest checkpoint alone and said the record stood as signed:
//! the owner's own routine signature hid the rewrite. Now the command asks, a report looks at every checkpoint,
//! and what the owner signed knowing of a change says so.

use super::tests::Scratch;
use super::*;
use av_record::checkpoint::{Checkpoint, Standing};
use sv_check::seal::{App, Checker};

fn standing(s: &Scratch) -> Standing {
    checkpoint::standing(
        &s.app,
        Kind::BuildLoop,
        &Checker::in_folder(Some(&s.keys), &s.app),
    )
}

/// Two lines signed for, then every line replaced with three of another record whose own chain holds.
fn signed_then_rewritten(name: &str) -> Scratch {
    let s = Scratch::new(name);
    SigningKey::make_in(&s.keys, None).unwrap();
    s.call("2026-11-22T10:00:00Z");
    s.call("2026-11-22T10:01:00Z");
    let (done, said) = s.checkpoint("");
    assert_eq!(
        done,
        Ok(true),
        "the setup: the first checkpoint is made: {said}"
    );
    assert!(
        said.contains("No checkpoint of the build-loop record is on this computer yet."),
        "a first checkpoint is said to be the first: {said}"
    );
    std::fs::remove_file(checkpoint::record_path(&s.app, Kind::BuildLoop).unwrap()).unwrap();
    for time in [
        "2026-11-22T09:00:00Z",
        "2026-11-22T09:01:00Z",
        "2026-11-22T09:02:00Z",
    ] {
        s.call(time);
    }
    let seen = av_record::build_loop::read(&s.app);
    assert_eq!(
        (seen.chained, seen.chain_broken_at),
        (3, None),
        "the setup: the rewritten record's own chain holds"
    );
    assert!(
        matches!(standing(&s), Standing::NotKept { lines: 2, .. }),
        "the setup: the checkpoint shows the rewrite"
    );
    s
}

#[test]
fn a_rewritten_record_is_not_signed_again_without_the_owners_typed_word() {
    let s = signed_then_rewritten("asks");
    for typed in ["", "\n", "yes\n", "y\n", "sign\n"] {
        let (done, said) = s.checkpoint(typed);
        assert_eq!(done, Ok(false), "{typed:?}: {said}");
        assert!(
            said.contains("the build-loop record: CHANGED since your checkpoint of"),
            "{typed:?}: {said}"
        );
        assert!(
            said.contains("Of the 2 lines you signed for then"),
            "{said}"
        );
        assert!(said.contains("type `sign anyway`"), "{said}");
        assert!(
            said.contains("Not signed: the build-loop record."),
            "{said}"
        );
        assert!(!said.contains("Signed:"), "{said}");
    }
    assert_eq!(checkpoint::read(&s.app).len(), 1, "no checkpoint was added");
    assert!(matches!(standing(&s), Standing::NotKept { lines: 2, .. }));
}

#[test]
fn typed_sign_anyway_it_is_signed_and_every_report_after_says_what_was_known() {
    let s = signed_then_rewritten("anyway");
    let (done, said) = s.checkpoint("sign anyway\n");
    assert_eq!(done, Ok(true), "{said}");
    assert!(
        said.contains("Signed: the build-loop record, as it stands at 3 lines, changed since an earlier checkpoint"),
        "{said}"
    );
    let Standing::Kept { lines, signed, .. } = standing(&s) else {
        panic!("it stands as signed: {:?}", standing(&s));
    };
    assert_eq!(lines, 3);
    assert!(signed.contains(checkpoint::OVER_A_CHANGE), "{signed}");
    // The next one, over the same record with a line more, is an ordinary checkpoint: nothing is asked.
    s.call("2026-11-22T09:03:00Z");
    let (done, said) = s.checkpoint("");
    assert_eq!(done, Ok(true), "{said}");
    assert!(!said.contains("CHANGED"), "{said}");
    let Standing::Kept { lines, signed, .. } = standing(&s) else {
        panic!("it stands as signed: {:?}", standing(&s));
    };
    assert_eq!(lines, 4);
    assert!(!signed.contains(checkpoint::OVER_A_CHANGE), "{signed}");
}

/// A checkpoint of the record as it stands, made as `av checkpoint` made one before it looked at earlier ones.
fn signed_without_looking(s: &Scratch) {
    let Some(Stored::Ready(key)) = SigningKey::load_from(&s.keys).unwrap() else {
        panic!("the setup: a key with no passphrase");
    };
    let head = checkpoint::head(&s.app, Kind::BuildLoop).unwrap();
    let fields = checkpoint::fields(Kind::BuildLoop, &head, false);
    let fields: Vec<&str> = fields.iter().map(String::as_str).collect();
    let seal = key
        .for_app(&App::of(&s.app).unwrap())
        .seal(&fields)
        .unwrap();
    checkpoint::write(
        &s.app,
        &Checkpoint {
            at: "2026-11-23T00:00:00Z".to_owned(),
            kind: Kind::BuildLoop,
            head,
            seal,
            key: key.fingerprint(),
            over_change: false,
        },
    )
    .unwrap();
}

#[test]
fn a_checkpoint_signed_over_a_rewrite_before_av_looked_does_not_hide_the_earlier_one() {
    let s = signed_then_rewritten("laundered");
    signed_without_looking(&s);
    // The newest checkpoint holds. Until now that was all a report said.
    let Standing::EarlierNotKept {
        lines,
        earlier_lines,
        at,
        earlier_at,
        ..
    } = standing(&s)
    else {
        panic!("the earlier checkpoint is looked at: {:?}", standing(&s));
    };
    assert_eq!((lines, earlier_lines), (3, 2));
    assert_eq!(at, "2026-11-23T00:00:00Z");
    assert_ne!(earlier_at, at);
    // And the command still asks, until the owner has said they know.
    let (done, said) = s.checkpoint("");
    assert_eq!(done, Ok(false), "{said}");
    assert!(said.contains("CHANGED since your checkpoint of"), "{said}");
    let (done, said) = s.checkpoint("sign anyway\n");
    assert_eq!(done, Ok(true), "{said}");
    assert!(matches!(standing(&s), Standing::Kept { lines: 3, .. }));
}

#[test]
fn the_mark_of_a_checkpoint_signed_knowingly_cannot_be_written_onto_another() {
    let s = signed_then_rewritten("forged-mark");
    signed_without_looking(&s);
    // The file of checkpoints is a plain file: whoever rewrote the record can write to it too.
    let path = checkpoint::file_of(&s.app).unwrap();
    let text = std::fs::read_to_string(&path).unwrap();
    let mut lines: Vec<serde_json::Value> = text
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    assert_eq!(lines.len(), 2, "the setup: two checkpoints");
    lines[1]["over_change"] = serde_json::json!(true);
    let forged: String = lines.iter().map(|line| format!("{line}\n")).collect();
    std::fs::write(&path, forged).unwrap();
    assert!(
        checkpoint::read(&s.app)[1].over_change,
        "the setup: the mark is read"
    );
    // Its signature was over other words, so it is no longer the owner's, and the earlier one speaks.
    assert!(
        matches!(standing(&s), Standing::NotKept { lines: 2, .. }),
        "{:?}",
        standing(&s)
    );
}
