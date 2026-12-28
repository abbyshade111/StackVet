//! The note kept outside the app's folder is written only by a program that turned notes on (backlog 0962; ADR-159).
//! In a test program of its own, since the switch is the whole process's: turned on beside the crate's other tests,
//! it would have each that writes a record write a note too.

use av_record::build_loop::{Line, record};
use av_record::outside_note::{MAX_BYTES, ON, read};
use std::sync::atomic::Ordering;

#[test]
fn a_record_s_place_is_noted_only_once_notes_are_turned_on() {
    let root = sv_frameworks::scratch::Scratch::new_canonical(format!(
        "av-note-on-{}",
        std::process::id()
    ));
    let app = root.join("app");
    std::fs::create_dir_all(&app).unwrap();
    // SAFETY: this program's one test, and nothing else in it reads the setting.
    unsafe { std::env::set_var("XDG_STATE_HOME", root.join("state")) };
    let call = |time: &str| {
        let line = Line {
            time: time.to_owned(),
            tool: "stackvet_status".to_owned(),
            ..Line::default()
        };
        record(&app, &line).unwrap();
        read(&app).iter().map(|n| n.at.clone()).collect::<Vec<_>>()
    };
    assert!(!ON.load(Ordering::Relaxed), "off until a program says so");
    assert_eq!(call("T1"), Vec::<String>::new());
    ON.store(true, Ordering::Relaxed);
    assert_eq!(call("T2"), ["T2"]);
    assert_eq!(MAX_BYTES, 4_194_304, "4 MB");
}
