//! A tool given its rules from files the person downloaded (backlog 0896, ADR-182). The stand-in tool writes down what it
//! was given and reports one rule loaded and nothing found: the answer a file of rules made to look right would earn.

use super::*;

const LOOKS_RIGHT: &str = "rules:\n  - id: R1\n    pattern: nothing-in-any-app\n";

struct Made {
    dir: sv_frameworks::scratch::Scratch,
    adapter: Adapter,
}

fn made(test: &str, tool: &str) -> Made {
    let dir =
        sv_frameworks::scratch::Scratch::unmade(format!("sv-rules-{test}-{}", std::process::id()));
    std::fs::remove_dir_all(&dir).ok();
    std::fs::create_dir_all(dir.join("app")).unwrap();
    std::fs::create_dir_all(dir.join("rules")).unwrap();
    std::fs::write(dir.join("app/app.py"), "print(1)\n").unwrap();
    let program = dir.join("faketool");
    crate::test_support::executable(&program, &tool.replace("AT", &dir.display().to_string()));
    let program = program.display().to_string();
    let adapter = serde_json::from_value(serde_json::json!({
        "id": "fake",
        "name": "Fake",
        "language": "*",
        "version": { "command": program, "args": ["--version"] },
        "run": { "command": program, "args": ["{output}", "--config", "p/one", "--", "{files}"] },
        "working_directory": "{dir}",
        "conditional_args": [{ "condition": "ai", "args": ["--config", "p/two"] }],
        "rules_files": {
            "fetch": "https://rules.example/c/",
            "files": { "p/one": "one.yml", "p/two": "two.yml" },
            "args": ["--as-named"],
        },
        "install": "get fake",
        "finished_exits": [0],
        "rules": { "R1": { "what": "a thing", "requirements": ["V1.2.4"], "languages": ["python"] } },
    }))
    .unwrap();
    Made { dir, adapter }
}

const TOOL: &str = r#"#!/bin/sh
if [ "$1" = --version ]; then echo "faketool 1.0"; exit 0; fi
out="$1"; shift
echo "$*" > "AT/args"
while [ $# -gt 0 ]; do [ "$1" = --config ] && cat "$2" >> "AT/read"; shift; done
printf '{"version":"2.1.0","runs":[{"tool":{"driver":{"name":"Fake","rules":[{"id":"R1"}]}},"results":[]}]}' > "$out"
"#;

impl Made {
    fn run(&self, folder: Option<&str>, not_holding: &[&str]) -> AdapterRun {
        let adapters = Adapters {
            adapters: vec![self.adapter.clone()],
        };
        self.run_these(
            match folder {
                Some(folder) => adapters.reading_rules_from(&self.dir.join(folder)),
                None => adapters,
            },
            not_holding,
        )
    }

    fn run_these(&self, adapters: Adapters, not_holding: &[&str]) -> AdapterRun {
        run_all_in(
            &adapters,
            &sv_scan::files::Listing::of(&self.dir.join("app")),
            &["python".to_owned()],
            &not_holding.iter().map(|&c| c.to_owned()).collect(),
            &self.dir,
            &SecretRules::load(&sv_frameworks::data::file("secret-rules.json")).unwrap(),
            &|_| {},
        )
    }

    fn write(&self, path: &str, text: &str) {
        std::fs::create_dir_all(self.dir.join(path).parent().unwrap()).unwrap();
        std::fs::write(self.dir.join(path), text).unwrap();
    }

    fn said(&self, name: &str) -> String {
        std::fs::read_to_string(self.dir.join(name)).unwrap_or_default()
    }
}

/// Not run, credited with nothing, and never started: `why` is what the report says.
fn refused(made: &Made, run: &AdapterRun, why: &[&str]) {
    assert!(run.ran.is_empty() && run.verified.is_empty(), "{run:?}");
    assert_eq!(run.not_run.len(), 1, "{run:?}");
    for part in why {
        assert!(run.not_run[0].1.contains(part), "{part}: {:?}", run.not_run);
    }
    assert_eq!(made.said("args"), "", "the tool was started");
}

#[test]
fn a_tool_reads_a_copy_of_the_rules_and_the_report_names_each_file() {
    let made = made("copy", TOOL);
    made.write("rules/one.yml", LOOKS_RIGHT);
    let run = made.run(Some("rules"), &["ai"]);
    assert_eq!(run.ran, ["fake"], "{run:?}");
    assert_eq!(run.verified.len(), 1, "a clean run is credited: {run:?}");
    assert_eq!(made.said("read"), LOOKS_RIGHT);
    let args = made.said("args");
    assert!(!args.contains("p/one"), "{args}");
    assert!(args.contains("--as-named -- ./app.py"), "{args}");
    let theirs = made.dir.join("rules").display().to_string();
    assert!(!args.contains(&theirs), "given the file itself: {args}");
    let record = &run.tools[0].1;
    assert!(
        record.args.contains(&"{rules}/one.yml".to_owned()),
        "{record:?}"
    );
    assert_eq!(record.rules.len(), 1);
    assert_eq!(record.rules[0].file, "one.yml");
    // The same bytes by another reader, so the report's SHA-256 is the file's.
    use sha2::Digest;
    let expected: String = sha2::Sha256::digest(LOOKS_RIGHT)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    assert_eq!(record.rules[0].sha256, expected);
    assert_eq!(
        record.rules[0].changed,
        crate::advisories::Day::today().map(crate::advisories::Day::show)
    );
}

#[test]
fn without_a_folder_the_tool_is_given_the_names_it_fetches() {
    let made = made("none", TOOL);
    let run = made.run(None, &["ai"]);
    assert_eq!(run.ran, ["fake"], "{run:?}");
    assert!(
        made.said("args").starts_with("--config p/one -- ./app.py"),
        "{}",
        made.said("args")
    );
    assert!(run.tools[0].1.rules.is_empty());
}

#[test]
fn a_file_that_is_not_there_is_named_with_where_to_get_it() {
    let made = made("missing", TOOL);
    made.write("rules/one.yml", LOOKS_RIGHT);
    // The app may use AI, so the second set is needed too: half the rules are not the check.
    let run = made.run(Some("rules"), &[]);
    refused(
        &made,
        &run,
        &[
            "`two.yml`, from https://rules.example/c/p/two",
            "`sv` downloads nothing",
        ],
    );
    assert!(!run.not_run[0].1.contains("one.yml"), "{:?}", run.not_run);
    refused(
        &made,
        &made.run(Some("nowhere"), &["ai"]),
        &["`one.yml`, from https://rules.example/c/p/one"],
    );
}

#[test]
fn rules_inside_the_app_earn_nothing_however_they_are_reached() {
    let made = made("inside", TOOL);
    // The setup: the same file outside the app is read and credited, so what is refused below is where it is.
    made.write("rules/one.yml", LOOKS_RIGHT);
    assert_eq!(made.run(Some("rules"), &["ai"]).verified.len(), 1);
    std::fs::remove_file(made.dir.join("args")).unwrap();
    made.write("app/rules/one.yml", LOOKS_RIGHT);
    refused(
        &made,
        &made.run(Some("app/rules"), &["ai"]),
        &["inside the app"],
    );
    refused(
        &made,
        &made.run(Some("rules/../app/rules"), &["ai"]),
        &["inside the app"],
    );
    #[cfg(unix)]
    {
        use std::os::unix::fs::symlink;
        symlink(made.dir.join("app/rules"), made.dir.join("folder-link")).unwrap();
        refused(
            &made,
            &made.run(Some("folder-link"), &["ai"]),
            &["inside the app"],
        );
        std::fs::create_dir(made.dir.join("file-link")).unwrap();
        symlink(
            made.dir.join("app/rules/one.yml"),
            made.dir.join("file-link/one.yml"),
        )
        .unwrap();
        refused(
            &made,
            &made.run(Some("file-link"), &["ai"]),
            &["inside the app"],
        );
    }
}

#[test]
fn a_file_that_holds_no_rules_is_not_given_to_the_tool() {
    let made = made("empty", TOOL);
    made.write("rules/one.yml", "");
    refused(
        &made,
        &made.run(Some("rules"), &["ai"]),
        &["it is empty", "Download it again"],
    );
    std::fs::create_dir_all(made.dir.join("folders/one.yml")).unwrap();
    refused(
        &made,
        &made.run(Some("folders"), &["ai"]),
        &["not an ordinary file"],
    );
    // A file made long without writing it out: 64 MB is the most, and one byte more is refused.
    made.write("large/one.yml", "rules: []\n");
    let large = std::fs::OpenOptions::new()
        .write(true)
        .open(made.dir.join("large/one.yml"))
        .unwrap();
    large.set_len(64 * 1024 * 1024 + 1).unwrap();
    refused(
        &made,
        &made.run(Some("large"), &["ai"]),
        &["far larger than one"],
    );
    large.set_len(64 * 1024 * 1024).unwrap();
    let run = made.run(Some("large"), &["ai"]);
    assert_eq!(run.tools[0].1.rules.len(), 1, "{:?}", run.tools[0].1);
}

#[test]
fn a_tool_slower_than_the_check_is_stopped_and_one_that_is_not_is_read() {
    let slow = TOOL.replace("while [", "sleep 30\nwhile [");
    let made = made("slow", &slow);
    let these = |seconds| {
        Adapters {
            adapters: vec![made.adapter.clone()],
        }
        .finishing_by(std::time::Instant::now() + std::time::Duration::from_secs(seconds))
    };
    let began = std::time::Instant::now();
    let run = made.run_these(these(2), &["ai"]);
    assert!(began.elapsed().as_secs() < 15, "it was waited for");
    assert!(run.verified.is_empty(), "{run:?}");
    assert!(
        run.not_run[0]
            .1
            .contains("all that was left of the time this check has"),
        "{:?}",
        run.not_run
    );
    crate::test_support::executable(
        &made.dir.join("faketool"),
        &TOOL.replace("AT", &made.dir.display().to_string()),
    );
    assert_eq!(made.run_these(these(60), &["ai"]).ran, ["fake"]);
}

#[test]
fn an_entry_that_would_still_fetch_or_names_a_path_is_refused() {
    let made = made("data", TOOL);
    assert_eq!(rules_folder::wrong_with(&made.adapter), None);
    let wrong = |change: &dyn Fn(&mut Adapter)| {
        let mut other = made.adapter.clone();
        change(&mut other);
        rules_folder::wrong_with(&other).expect("it was accepted")
    };
    let files = |a: &mut Adapter| a.rules_files.as_mut().unwrap().files.clone();
    assert!(
        wrong(&|a| {
            a.rules_files.as_mut().unwrap().files.remove("p/two");
        })
        .contains("names no file for its rules \"p/two\"")
    );
    assert!(
        wrong(&|a| {
            let mut f = files(a);
            f.insert("p/three".into(), "three.yml".into());
            a.rules_files.as_mut().unwrap().files = f;
        })
        .contains("never passes it")
    );
    for name in ["../one.yml", "a/one.yml", "", ".one"] {
        assert!(
            wrong(&|a| {
                a.rules_files
                    .as_mut()
                    .unwrap()
                    .files
                    .insert("p/one".into(), name.into());
            })
            .contains("not a plain file name")
        );
    }
    assert!(
        wrong(&|a| a.rules_files.as_mut().unwrap().fetch = "http://rules.example/".into())
            .contains("not https")
    );
}

#[test]
fn semgrep_is_the_one_tool_that_fetches_and_every_set_it_fetches_has_a_file() {
    let real = Adapters::load(&sv_frameworks::data::file("adapters.json")).unwrap();
    let with: Vec<&str> = real
        .all()
        .iter()
        .filter(|a| a.rules_files.is_some())
        .map(|a| a.id.as_str())
        .collect();
    let fetching: Vec<&str> = real
        .all()
        .iter()
        .filter(|a| a.network)
        .map(|a| a.id.as_str())
        .collect();
    assert_eq!(with, ["semgrep"]);
    assert_eq!(with, fetching);
}
