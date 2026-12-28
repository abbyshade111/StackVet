//! The checkpoints as they are kept and read back, and how a record stands against several of them (backlog 0953,
//! from the first weekly run of changed lines). The signing itself is tried through `av checkpoint`
//! (`crates/av-cli/src/checkpoint_tests.rs`); here each is signed with a key made for the test.

use super::*;
use crate::build_loop::{Line, record};
use crate::state_home_for_tests::StateHome;
use sv_check::seal::App;
use sv_check::signed::{SigningKey, trust_here};

struct Place {
    state: StateHome,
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
        state,
        app,
        keys,
        signer,
    }
}

impl Place {
    fn call(&self, time: &str) {
        let line = Line {
            time: time.to_owned(),
            tool: "stackvet_status".to_owned(),
            ..Line::default()
        };
        record(&self.app, &line).unwrap();
    }

    fn rewritten(&self, times: &[&str]) {
        std::fs::remove_file(record_path(&self.app, Kind::BuildLoop).unwrap()).unwrap();
        for time in times {
            self.call(time);
        }
    }

    /// The build-loop record signed for as it stands, at `at`.
    fn sign(&self, at: &str, over_change: bool) {
        let head = head(&self.app, Kind::BuildLoop).expect("the setup: a record to sign for");
        let fields = fields(Kind::BuildLoop, &head, over_change);
        let fields: Vec<&str> = fields.iter().map(String::as_str).collect();
        let seal = self
            .signer
            .for_app(&App::of(&self.app).unwrap())
            .seal(&fields)
            .unwrap();
        let checkpoint = Checkpoint {
            at: at.to_owned(),
            kind: Kind::BuildLoop,
            head,
            seal,
            key: self.signer.fingerprint(),
            over_change,
        };
        write(&self.app, &checkpoint).unwrap();
        assert_eq!(read(&self.app).last(), Some(&checkpoint), "the setup");
    }

    fn standing(&self, kind: Kind) -> Standing {
        standing(
            &self.app,
            kind,
            &Checker::in_folder(Some(&self.keys), &self.app),
        )
    }
}

fn unsigned(at: &str, kind: Kind, over_change: bool) -> Checkpoint {
    Checkpoint {
        at: at.to_owned(),
        kind,
        head: Head {
            lines: 7,
            chain: "c".repeat(64),
        },
        seal: "a seal".to_owned(),
        key: "a key".to_owned(),
        over_change,
    }
}

#[test]
fn a_checkpoint_of_each_record_is_read_back_as_it_was_written_in_order() {
    let place = place("checkpoint-kept");
    assert_eq!(read(&place.app), Vec::new());
    let written = [
        unsigned("T1", Kind::Proxy, false),
        unsigned("T2", Kind::BuildLoop, true),
        unsigned("T3", Kind::Hook, false),
    ];
    for checkpoint in &written {
        write(&place.app, checkpoint).unwrap();
    }
    assert_eq!(read(&place.app), written);
    // Kept in a folder of their own beside the hook's records, under a name that tells nothing of the app.
    let file = file_of(&place.app).expect("the setup: the state folder is set");
    let hooks = crate::hook_record::folder().unwrap();
    assert_eq!(
        file.parent(),
        Some(hooks.parent().unwrap().join("checkpoints").as_path())
    );
    assert!(file.starts_with(place.state.root.join("state")));
    assert_eq!(
        file.file_name(),
        crate::hook_record::record_of(&place.app)
            .unwrap()
            .file_name()
    );
    // Another app has none of them.
    assert_eq!(read(&place.state.root.join("another")), Vec::new());
    // A line that is not a checkpoint, or is one of a record of no known kind, is left out.
    let whole = std::fs::read_to_string(&file).unwrap();
    let odd = whole
        .lines()
        .next()
        .unwrap()
        .replace("\"proxy\"", "\"diary\"");
    assert!(odd.contains("diary"), "the setup: {odd}");
    std::fs::write(&file, format!("not a line\n{odd}\n{{}}\n{whole}")).unwrap();
    assert_eq!(read(&place.app), written);
}

#[cfg(unix)]
#[test]
fn checkpoints_behind_a_link_are_not_read() {
    let place = place("checkpoint-link");
    write(&place.app, &unsigned("T1", Kind::Hook, false)).unwrap();
    let file = file_of(&place.app).unwrap();
    let moved = place.state.root.join("moved.jsonl");
    std::fs::rename(&file, &moved).unwrap();
    std::os::unix::fs::symlink(&moved, &file).unwrap();
    assert!(std::fs::read_to_string(&file).unwrap().contains("T1"));
    assert_eq!(read(&place.app), Vec::new());
}

#[test]
fn the_hook_s_record_has_a_head_once_it_holds_a_chained_line() {
    let place = place("checkpoint-hook-head");
    assert_eq!(head(&place.app, Kind::Hook), Err(NoHead::Nothing));
    let path = record_path(&place.app, Kind::Hook).unwrap();
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    // A record with nothing in it: nothing to sign for. One whose line carries no link is not one the hook wrote.
    std::fs::write(&path, "").unwrap();
    assert_eq!(head(&place.app, Kind::Hook), Err(NoHead::Nothing));
    std::fs::write(&path, "{\"at\":\"T0\",\"event\":\"Stop\"}\n").unwrap();
    assert_eq!(head(&place.app, Kind::Hook), Err(NoHead::Broken { at: 1 }));
    std::fs::remove_file(&path).unwrap();
    for at in ["T1", "T2"] {
        crate::hook_record::append(&path, json!({ "at": at, "event": "Stop", "session": "s" }))
            .unwrap();
    }
    let last = std::fs::read_to_string(&path).unwrap();
    let last: Value = serde_json::from_str(last.lines().last().unwrap()).unwrap();
    assert_eq!(
        head(&place.app, Kind::Hook),
        Ok(Head {
            lines: 2,
            chain: last["chain"].as_str().unwrap().to_owned()
        })
    );
}

#[test]
fn the_last_line_signed_for_changed_with_its_link_kept_no_longer_passes() {
    let place = place("checkpoint-last-line");
    place.call("2026-12-28T10:00:00Z");
    place.call("2026-12-28T10:01:00Z");
    let signed = head(&place.app, Kind::BuildLoop).unwrap();
    place.call("2026-12-28T10:02:00Z");
    let path = record_path(&place.app, Kind::BuildLoop).unwrap();
    let whole = std::fs::read_to_string(&path).unwrap();
    // The line signed for says another time and still carries the link that was signed.
    let changed = whole.replace("10:01:00Z", "10:09:00Z");
    assert!(
        changed != whole && changed.contains(&signed.chain),
        "the setup"
    );
    std::fs::write(&path, changed).unwrap();
    assert_eq!(
        still_passes(&place.app, Kind::BuildLoop, &signed),
        Some(false)
    );
    // A line after it changed: what was signed for still stands.
    let changed = whole.replace("10:02:00Z", "10:09:00Z");
    assert!(changed != whole, "the setup");
    std::fs::write(&path, changed).unwrap();
    assert_eq!(
        crate::build_loop::read(&place.app).chain_broken_at,
        Some(3),
        "the setup"
    );
    assert_eq!(
        still_passes(&place.app, Kind::BuildLoop, &signed),
        Some(true)
    );
}

#[test]
fn a_record_stands_by_its_own_checkpoints_and_not_by_another_record_s() {
    let place = place("checkpoint-own");
    place.call("2026-12-28T10:00:00Z");
    assert_eq!(place.standing(Kind::BuildLoop), Standing::None);
    place.sign("T1", false);
    let Standing::Kept { at, lines, .. } = place.standing(Kind::BuildLoop) else {
        panic!("{:?}", place.standing(Kind::BuildLoop));
    };
    assert_eq!((at.as_str(), lines), ("T1", 1));
    assert_eq!(place.standing(Kind::Hook), Standing::None);
    assert_eq!(place.standing(Kind::Proxy), Standing::None);
}

#[test]
fn an_earlier_checkpoint_is_looked_at_until_one_the_owner_signed_knowing_of_a_change() {
    let place = place("checkpoint-earlier");
    place.call("2026-12-28T10:00:00Z");
    place.call("2026-12-28T10:01:00Z");
    place.sign("T1", false);
    place.rewritten(&["2026-12-28T09:00:00Z"]);
    assert_eq!(
        place.standing(Kind::BuildLoop),
        Standing::NotKept {
            at: "T1".to_owned(),
            lines: 2
        },
        "the setup: the checkpoint shows the rewrite"
    );
    // Signed twice over the rewritten record with nothing said of the change: two that hold do not hide the first.
    place.sign("T2", false);
    place.call("2026-12-28T09:01:00Z");
    place.sign("T3", false);
    let Standing::EarlierNotKept {
        at,
        lines,
        earlier_at,
        earlier_lines,
        ..
    } = place.standing(Kind::BuildLoop)
    else {
        panic!("{:?}", place.standing(Kind::BuildLoop));
    };
    assert_eq!((at.as_str(), lines), ("T3", 2));
    assert_eq!((earlier_at.as_str(), earlier_lines), ("T1", 2));
    // Signed knowing of it, and then an ordinary one: what came before is settled.
    place.sign("T4", true);
    place.call("2026-12-28T09:02:00Z");
    place.sign("T5", false);
    let Standing::Kept { at, lines, signed } = place.standing(Kind::BuildLoop) else {
        panic!("{:?}", place.standing(Kind::BuildLoop));
    };
    assert_eq!((at.as_str(), lines), ("T5", 3));
    assert!(!signed.contains(OVER_A_CHANGE), "{signed}");
}
