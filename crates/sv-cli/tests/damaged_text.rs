//! `sv`'s readers given their own tests' files and text, damaged (backlog 0880): none crashes, and each comes to an
//! end.

use std::hint::black_box as done;
use std::path::Path;
use sv_frameworks::damage::{self, Often};

const MANIFEST: &str = include_str!("../../../examples/flask-booking/stackvet.toml");

/// The whole of `sv report --no-tools`, over folders of a test file's names and texts. A check that crashes on the way
/// is found too, though the report goes on without it.
#[test]
fn no_damaged_file_crashes_a_report() {
    let loaded = sv_cli::Loaded::load().unwrap();
    let all = damage::samples(env!("CARGO_MANIFEST_DIR"), &["sv-check", "sv-scan"]);
    damage::folders_hold(
        &all,
        Often::OneIn(40),
        &[("stackvet.toml", MANIFEST)],
        |folder| {
            let options = sv_cli::ReportOptions::reading_only("a test");
            if let Ok(report) = sv_cli::assemble_report(folder, &options, &loaded) {
                done(sv_report::json::to_value(&report));
            }
        },
    );
}

/// What another program wrote: a test run's result, an outside tool's report and its log, and a person's own notes.
#[test]
fn no_damaged_output_of_another_program_crashes_its_reader() {
    use sv_check::{adapters, cvss, cvss4, junit, notes, secrets, suite, test_report};
    let adapters = adapters::Adapters::load(&sv_cli::adapters_path()).unwrap();
    let notes = notes::Catalog::load(&sv_cli::notes_path()).unwrap();
    let rules = sv_cli::Loaded::load().unwrap().secret_rules;
    let all: Vec<_> = (damage::samples(env!("CARGO_MANIFEST_DIR"), &["sv-check", "sv-report"])
        .into_iter())
    .filter(|s| READ.iter().any(|one| s.file.contains(one)))
    .collect();
    assert!(all.len() > 20, "the setup: {} files", all.len());
    damage::texts_hold(&all, Often::Times(8), |text| {
        done(junit::parse(text).is_ok());
        done(test_report::parse(text).is_ok());
        done(adapters::loaded_rules(text));
        done(adapters::looked_away(text));
        done(adapters::did_not_finish(rules, text, Path::new("/app")));
        for one in adapters.all() {
            done(adapters::parse_sarif(one, text).is_ok());
            done(adapters::unfinished(one, text));
        }
        done(notes::tool_answer(text).is_ok());
        done(notes::read_answers(&notes, text));
        done(suite::requirement_ids_in(text));
        done(secrets::redact_text(rules, text));
        done((cvss::base_score(text), cvss4::score(text)));
        done(sv_report::visible(text));
        done(sv_report::pdf::read::blocks(text));
        done(sv_report::pdf::read::spans(text));
    });
}

/// The test files whose text is another program's output or a person's notes, by a part of their names.
const READ: [&str; 10] = [
    "adapters",
    "cvss",
    "junit",
    "notes",
    "pdf",
    "sarif",
    "suite",
    "test_report",
    "tests_run",
    "tool_",
];
