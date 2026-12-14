//! `sv` has no way to a transcript (ADR-122; ADR-159, decision 7; backlog 0768, "Held to"): reading the words an AI
//! coding tool wrote, from a transcript the owner names, is `av`'s alone. `sv report` does not know the option, and
//! nothing in `sv`'s own source reaches the reader in `av-record`.

use std::path::{Path, PathBuf};
use std::process::Command;

fn copy(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    for entry in std::fs::read_dir(from).unwrap() {
        let entry = entry.unwrap();
        let target = to.join(entry.file_name());
        if entry.file_type().unwrap().is_dir() {
            copy(&entry.path(), &target);
        } else {
            std::fs::copy(entry.path(), target).unwrap();
        }
    }
}

#[test]
fn sv_report_does_not_know_the_option_and_reads_nothing() {
    let scratch =
        sv_frameworks::scratch::Scratch::unmade(format!("sv-no-transcript-{}", std::process::id()));
    std::fs::remove_dir_all(&scratch).ok();
    let (app, home) = (scratch.join("app"), scratch.join("home"));
    copy(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../examples/flask-booking"),
        &app,
    );
    std::fs::create_dir_all(&home).unwrap();
    let transcript = home.join("session.jsonl");
    std::fs::write(
        &transcript,
        r#"{"type":"assistant","message":{"role":"assistant","content":[{"type":"text","text":"SPOKEN-WORDS"}]}}"#,
    )
    .unwrap();
    let run = |args: &[&str]| {
        Command::new(env!("CARGO_BIN_EXE_sv"))
            .args(args)
            .current_dir(&app)
            .env("HOME", &home)
            .env("XDG_STATE_HOME", home.join("state"))
            .env("XDG_CONFIG_HOME", home.join("config"))
            .output()
            .expect("sv runs")
    };
    // The setup: without the option, the same command makes a report of this app.
    let plain = run(&["report", "--no-tools"]);
    assert!(
        plain.status.code().is_some_and(|c| c <= 2),
        "{}",
        String::from_utf8_lossy(&plain.stderr)
    );
    assert!(app.join("stackvet-report/report.json").is_file());
    std::fs::remove_dir_all(app.join("stackvet-report")).unwrap();

    let out = run(&[
        "report",
        "--no-tools",
        "--transcript",
        transcript.to_str().unwrap(),
    ]);
    assert_eq!(out.status.code(), Some(3), "sv took the option");
    let said = format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(said.contains("--transcript"), "{said}");
    assert!(!said.contains("SPOKEN-WORDS"), "{said}");
    assert!(
        !app.join("stackvet-report").exists(),
        "a report was written"
    );
    std::fs::remove_dir_all(&scratch).ok();
}

/// Every Rust file below `dir`.
fn sources(dir: &Path, into: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(dir).unwrap().flatten() {
        let path = entry.path();
        if path.is_dir() {
            sources(&path, into);
        } else if path.extension().is_some_and(|e| e == "rs") {
            into.push(path);
        }
    }
}

#[test]
fn nothing_in_sv_s_own_source_reaches_the_transcript_reader() {
    let crates = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("..");
    // The setup: the reader is where this test thinks it is, under the name it looks for.
    let reader = std::fs::read_to_string(crates.join("av-record/src/transcript.rs"))
        .expect("the reader is in av-record");
    assert!(reader.contains("pub fn read("), "the reader's name changed");
    let lib = std::fs::read_to_string(crates.join("av-record/src/lib.rs")).unwrap();
    assert!(
        lib.contains("pub mod transcript;"),
        "the module's name changed"
    );

    // `sv`'s command, and the crates beneath it that `av-record` itself is built on: none may name the module.
    let mut files = Vec::new();
    for sv_crate in [
        "sv-cli/src",
        "sv-report/src",
        "sv-check/src",
        "sv-run/src",
        "sv-scan/src",
    ] {
        sources(&crates.join(sv_crate), &mut files);
    }
    assert!(
        files.len() > 50,
        "the source was not found: {}",
        files.len()
    );
    for file in files {
        let text = std::fs::read_to_string(&file).unwrap();
        for name in [
            "av_record::transcript",
            "av_record::{transcript",
            "transcript::read",
            // The claims found in one, and what they are set against (backlog 0768, part 3).
            "av_record::claims",
            "av_record::{claims",
            "claims::judge",
            "claims::find",
        ] {
            assert!(
                !text.contains(name),
                "{} names {name}: a transcript is av's alone to read",
                file.display()
            );
        }
    }
    // And `sv` gives none of `av-record` out whole, which would give the reader with it.
    let sv_lib = std::fs::read_to_string(crates.join("sv-cli/src/lib.rs")).unwrap();
    assert!(
        !sv_lib.contains("pub use av_record;"),
        "sv gives out all of av-record"
    );
    assert!(
        !sv_lib.contains("pub use av_record::*"),
        "sv gives out all of av-record"
    );
}
