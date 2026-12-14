//! Every test that starts `sv`, `av`, or `cv` starts it with folders of its own in place of the person's (backlog
//! 0817): `sv` through `sv_cli::test_support::sv_command`, which also leaves out the person's own settings (backlog
//! 0816), and `av` and `cv` through `sv_frameworks::test_home::command`. A test that starts one any other way writes
//! keys, a history, and crash notes into the person's own folders: on the owner's Mac the tests had left 92 crash notes
//! in the history the dashboard reads, and most of `sv-cli`'s and `cv-cli`'s made a report key there.
//!
//! The rule is read from the tests' text, as `one_real_place.rs` reads its own: a program is named by
//! `env!("CARGO_BIN_EXE_<name>")`, sometimes held in a `const` or a `let` of its name, and a test that starts it with
//! `Command::new` from any of those is named here.

use std::path::{Path, PathBuf};

fn sources(dir: &Path, found: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            sources(&path, found);
        } else if path.extension().is_some_and(|e| e == "rs") {
            found.push(path);
        }
    }
}

/// The ways a test file starts `program` with `Command::new`, when the file names `program`'s build.
fn starts(program: &str) -> [String; 4] {
    let upper = program.to_uppercase();
    [
        format!("Command::new(env!(\"CARGO_BIN_EXE_{program}\"))"),
        format!("Command::new({upper})"),
        format!("Command::new({program})"),
        format!("Command::new(&{program})"),
    ]
}

#[test]
fn every_test_starts_sv_av_and_cv_with_a_home_of_their_own() {
    let crates = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let mut files = Vec::new();
    sources(&crates, &mut files);
    let mut naming = [0; 3];
    let mut helped = 0;
    let mut raw = Vec::new();
    for file in &files {
        // This file names the starts it looks for.
        if file.ends_with("sv_started_with_its_own_home.rs") {
            continue;
        }
        let text = std::fs::read_to_string(file).unwrap();
        helped += text.matches("sv_command(").count() + text.matches("test_home::command(").count();
        for (i, program) in ["sv", "av", "cv"].iter().enumerate() {
            if !text.contains(&format!("CARGO_BIN_EXE_{program}")) {
                continue;
            }
            naming[i] += 1;
            let starts = starts(program);
            for (n, line) in text.lines().enumerate() {
                if starts.iter().any(|start| line.contains(start.as_str())) {
                    raw.push(format!("{}:{}: {}", file.display(), n + 1, line.trim()));
                }
            }
        }
    }
    // The walk really reached the tests: the files that name each program, and the starts already moved to a helper.
    assert!(
        naming[0] > 150 && naming[1] > 20 && naming[2] > 10,
        "test files naming sv, av, cv: {naming:?}"
    );
    assert!(helped > 250, "only {helped} starts through a helper found");
    assert!(
        raw.is_empty(),
        "start sv with sv_cli::test_support::sv_command, and av or cv with sv_frameworks::test_home::command, which \
         give them a home of their own, instead:\n{}",
        raw.join("\n")
    );
}

/// The helper itself: the folders it gives are under one home of the test process's own, not the person's, and the
/// person's own settings are not passed on.
#[test]
fn the_helper_gives_sv_folders_of_its_own_and_none_of_the_persons_settings() {
    let command = sv_cli::test_support::sv_command(env!("CARGO_BIN_EXE_sv"));
    let home = sv_cli::test_support::test_home();
    let set: Vec<(String, Option<String>)> = command
        .get_envs()
        .map(|(k, v)| {
            (
                k.to_string_lossy().into_owned(),
                v.map(|v| v.to_string_lossy().into_owned()),
            )
        })
        .collect();
    for (name, sub) in sv_cli::test_support::OWN_FOLDERS {
        let given = set
            .iter()
            .find(|(k, _)| k == name)
            .and_then(|(_, v)| v.clone())
            .unwrap_or_else(|| panic!("{name} is not given"));
        assert_eq!(Path::new(&given), home.join(sub), "{name}");
        assert!(Path::new(&given).is_dir(), "{name}'s folder is made");
    }
    for name in sv_cli::test_support::OWN_SETTINGS {
        assert!(
            set.iter().any(|(k, v)| k == name && v.is_none()),
            "{name} is not removed"
        );
    }
    // Not the person's own: inside none of the folders this process would otherwise give `sv`.
    for own in [
        sv_frameworks::home::config(),
        sv_frameworks::home::data(),
        sv_frameworks::home::state(),
    ]
    .into_iter()
    .flatten()
    {
        assert!(
            !home.starts_with(&own),
            "{} is inside {}",
            home.display(),
            own.display()
        );
    }
}
