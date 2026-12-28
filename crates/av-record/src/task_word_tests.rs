//! Your word for a task file, as it is kept and read back (backlog 0962; ADR-159). The question at the terminal is
//! tried through `av checkpoint` (`crates/av-cli/src/checkpoint_task_file_tests.rs`); here each word is signed with
//! a key made for the test.

use crate::checkpoint;
use crate::state_home_for_tests::StateHome;
use crate::task_word::{Print, RECORD, Standing, Word, fields, print_of, read, standing, write};
use std::path::PathBuf;
use sv_check::seal::{App, Checker};
use sv_check::signed::{SigningKey, trust_here};

struct Place {
    _state: StateHome,
    app: PathBuf,
    keys: PathBuf,
    signer: SigningKey,
}

fn place(name: &str) -> Place {
    let state = StateHome::new(name);
    let app = state.root.join("app");
    let keys = state.root.join("keys");
    std::fs::create_dir_all(&app).unwrap();
    let signer = SigningKey::make_in(&keys, None).unwrap();
    trust_here(&keys, &signer, &App::of(&app).unwrap()).unwrap();
    Place {
        _state: state,
        app,
        keys,
        signer,
    }
}

impl Place {
    fn word(&self, at: &str, text: &str) -> Word {
        let print = print_of(text);
        let fields = fields(&print);
        let fields: Vec<&str> = fields.iter().map(String::as_str).collect();
        let seal = self
            .signer
            .for_app(&App::of(&self.app).unwrap())
            .seal(&fields)
            .unwrap();
        Word {
            at: at.to_owned(),
            print,
            seal,
            key: self.signer.fingerprint(),
        }
    }

    fn standing(&self, now: Option<&Print>) -> Standing {
        let checker = Checker::in_folder(Some(&self.keys), &self.app);
        standing(&self.app, now, &checker)
    }
}

#[test]
fn a_word_is_read_back_as_it_was_written_and_a_checkpoint_beside_it_is_not_one() {
    let s = place("word-kept");
    assert_eq!(read(&s.app), [], "nothing is written yet");
    let (first, second) = (s.word("T1", "one"), s.word("T2", "two"));
    write(&s.app, &first).unwrap();
    // A line of another record, with every field a word has.
    let path = checkpoint::file_of(&s.app).unwrap();
    let mut line: serde_json::Value =
        serde_json::from_str(std::fs::read_to_string(&path).unwrap().trim()).unwrap();
    assert_eq!(line["record"], RECORD, "the setup");
    line["record"] = "build-loop".into();
    crate::hook_record::append(&path, line).unwrap();
    write(&s.app, &second).unwrap();
    assert_eq!(read(&s.app), [first, second]);
}

#[test]
fn a_task_file_stands_by_the_newest_word_and_is_told_from_an_older_and_from_none() {
    let s = place("word-stands");
    let (one, two, other) = (print_of("one"), print_of("two"), print_of("other"));
    assert_eq!(s.standing(Some(&one)), Standing::None);
    write(&s.app, &s.word("T1", "one")).unwrap();
    write(&s.app, &s.word("T2", "two")).unwrap();
    assert!(
        matches!(s.standing(Some(&two)), Standing::Kept { at, .. } if at == "T2"),
        "{:?}",
        s.standing(Some(&two))
    );
    assert_eq!(
        s.standing(Some(&one)),
        Standing::Older {
            at: "T1".to_owned(),
            newest: "T2".to_owned()
        }
    );
    let changed = Standing::Changed {
        at: "T2".to_owned(),
    };
    assert_eq!(s.standing(Some(&other)), changed);
    assert_eq!(s.standing(None), changed, "the file is not there now");
}

#[test]
fn an_old_signature_under_another_file_s_print_is_not_your_word_for_it() {
    let s = place("word-forged");
    let real = s.word("T1", "one");
    write(&s.app, &real).unwrap();
    let wider = print_of("one, and more");
    let forged = Word {
        at: "T9".to_owned(),
        print: wider.clone(),
        ..real
    };
    write(&s.app, &forged).unwrap();
    assert_eq!(read(&s.app).len(), 2, "the setup: the line is there");
    assert_eq!(
        s.standing(Some(&wider)),
        Standing::Changed {
            at: "T1".to_owned()
        }
    );
}
