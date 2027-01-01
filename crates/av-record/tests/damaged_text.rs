//! `av`'s readers given their own tests' commands, sentences, and records, damaged (backlog 0880): none crashes, and
//! each comes to an end.

use av_record::{
    build_loop, claims, hook_record, passthrough, prose, proxy_seen, tool_behavior, transcript,
};
use std::hint::black_box as done;
use sv_frameworks::{damage, scratch::Scratch};

fn rules() -> sv_check::secrets::SecretRules {
    let rules = sv_frameworks::data::file("secret-rules.json");
    sv_check::secrets::SecretRules::load(&rules).unwrap()
}

/// A command the AI tool ran, a sentence it wrote, or a message to or from a tool's server.
#[test]
fn no_damaged_command_sentence_or_message_crashes_av() {
    let rules = rules();
    let all = damage::samples(env!("CARGO_MANIFEST_DIR"), &["av-record", "av-cli"]);
    damage::texts_hold(&all, damage::Often::Times(6), |text| {
        done(hook_record::Runs::of_command(text));
        done(hook_record::TestRun::of_command(text));
        done(hook_record::claims_in(text));
        done(hook_record::kinds_in(text));
        done(hook_record::runs_tests(text));
        done(hook_record::hides_tests_result(text));
        for what in ["commit", "push"] {
            done(hook_record::hides_git_result(text, what));
            done(claims::runs_git(text, what));
        }
        done(tool_behavior::risky(text));
        done(tool_behavior::installed(text));
        done(claims::find(text));
        done(prose::cut_keys(&rules, text));
        done(transcript::no_closing_quote(text));
        done(passthrough::calls_in(text.as_bytes(), &rules));
        done(passthrough::answers_in(text.as_bytes()));
    });
}

/// A whole record: the AI tool's own account of a session, the hook's, and the pass-through's. The lines of the
/// example sessions, several to a record.
#[test]
fn no_damaged_record_crashes_av() {
    let rules = rules();
    let sessions =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../av-cli/tests/sessions");
    let mut all = Vec::new();
    for session in std::fs::read_dir(sessions).unwrap().flatten() {
        let mut texts = Vec::new();
        for file in std::fs::read_dir(session.path())
            .into_iter()
            .flatten()
            .flatten()
        {
            // A record past a few lines is cut, since most damage would land where nothing new is read.
            if file.file_name().to_string_lossy().ends_with(".jsonl") {
                let text = std::fs::read_to_string(file.path()).unwrap();
                let lines: Vec<&str> = text.lines().collect();
                texts.extend(lines.chunks(6).map(|some| some.join("\n")));
            }
        }
        if texts.is_empty() {
            continue;
        }
        texts.sort();
        let texts = texts.into_iter().map(|text| damage::Text {
            text,
            name: None,
            function: damage::Function {
                number: 0,
                is_test: true,
            },
        });
        all.push(damage::Samples {
            file: session.file_name().to_string_lossy().into_owned(),
            names: Vec::new(),
            texts: texts.collect(),
        });
    }
    all.sort_by(|a, b| a.file.cmp(&b.file));
    assert!(all.len() > 20, "the setup: {} sessions", all.len());
    damage::texts_hold(&all, damage::Often::Times(4), |text| {
        let root = Scratch::new("av-damaged");
        let record = root.join("session.jsonl");
        std::fs::write(&record, text).unwrap();
        done(transcript::read_with_marks(&record, &root, &rules));
        done(transcript::read_helper(&record, &root, &rules, "a1"));
        done(proxy_seen::read(&record, None));
        done(hook_record::read(&record, None));
        done(hook_record::tip_in(text.as_bytes()));
        done(build_loop::summarize(text.as_bytes()));
        done(build_loop::check_chain(text.as_bytes()));
        done(claims::record_at(&record));
    });
}
