//! No outside tool is started inside the app's folder, and a tool handed its files reads a private copy of them
//! and nothing else of the app's (23 December 2026, ADR-165). Each test uses a stand-in tool that writes down
//! where it was started and what it could see there.

use super::*;

fn scratch(test: &str) -> sv_frameworks::scratch::Scratch {
    let dir = sv_frameworks::scratch::Scratch::unmade(format!(
        "sv-private-copy-{test}-{}",
        std::process::id()
    ));
    std::fs::remove_dir_all(&dir).ok();
    std::fs::create_dir_all(dir.join("app/pkg")).unwrap();
    std::fs::write(dir.join("app/app.py"), "print(1)\n").unwrap();
    std::fs::write(dir.join("app/pkg/b.py"), "print(2)\n").unwrap();
    std::fs::write(dir.join("app/notes.txt"), "not code\n").unwrap();
    std::fs::write(dir.join("app/.fakerc"), "skip: everything\n").unwrap();
    std::fs::write(dir.join("app/.tool-versions"), "faketool path:./tools\n").unwrap();
    dir
}

fn rules() -> SecretRules {
    SecretRules::load(&sv_frameworks::data::file("secret-rules.json")).unwrap()
}

/// A stand-in that writes where it was started and what is there to `seen-version` or `seen-run` beside itself, and
/// reports one finding in `pkg/b.py`, named in full and quoted in its message, as a real tool may.
fn witness(dir: &Path) -> String {
    let tool = dir.join("faketool");
    let at = dir.display();
    crate::test_support::executable(
        &tool,
        &format!(
            r#"#!/bin/sh
if [ "$1" = --version ]; then {{ pwd; ls -A; }} > "{at}/seen-version"; echo "faketool 1.0"; exit 0; fi
out="$1"; shift
{{ pwd; find . | sort; echo "args: $*"; }} > "{at}/seen-run"
printf '{{"version":"2.1.0","runs":[{{"tool":{{"driver":{{"name":"Fake","rules":[]}}}},"results":[{{"ruleId":"F1","level":"error","message":{{"text":"look at %s/pkg/b.py"}},"locations":[{{"physicalLocation":{{"artifactLocation":{{"uri":"file://%s/pkg/b.py"}},"region":{{"startLine":1}}}}}}]}}]}}]}}' "$PWD" "$PWD" > "$out"
exit 0
"#
        ),
    );
    tool.display().to_string()
}

fn handed_files_tool(tool: &str) -> Adapter {
    serde_json::from_value(serde_json::json!({
        "id": "fake",
        "name": "Fake",
        "language": "python",
        "version": { "command": tool, "args": ["--version"] },
        "run": { "command": tool, "args": ["{output}", "--", "{files}"] },
        "working_directory": "{dir}",
        "switched_off_by": [".fakerc"],
        "install": "get fake",
        "finished_exits": [0],
        "rules": { "F1": { "what": "a thing", "requirements": ["V1.2.4"] } },
    }))
    .unwrap()
}

fn folder_tool(tool: &str) -> Adapter {
    serde_json::from_value(serde_json::json!({
        "id": "fake",
        "name": "Fake",
        "language": "python",
        "version": { "command": tool, "args": ["--version"] },
        "run": { "command": tool, "args": ["{output}", "{dir}"] },
        "install": "get fake",
        "finished_exits": [0],
        "rules": { "F1": { "what": "a thing", "requirements": ["V1.2.4"] } },
    }))
    .unwrap()
}

fn lines(path: &Path) -> Vec<String> {
    std::fs::read_to_string(path)
        .unwrap_or_else(|e| panic!("the stand-in was not started ({}: {e})", path.display()))
        .lines()
        .map(str::to_owned)
        .collect()
}

#[test]
fn a_tool_handed_files_reads_a_private_copy_of_them_and_nothing_else_of_the_apps() {
    let dir = scratch("handed");
    let app = sv_frameworks::paths::canonical(dir.join("app")).unwrap();
    let adapter = handed_files_tool(&witness(&dir));
    let listing = sv_scan::files::Listing::of(&dir.join("app"));
    let outcome = run_one_in(
        &adapter,
        &listing,
        &dir.join("fake.sarif"),
        &BTreeSet::new(),
        &rules(),
    );

    // Its version was asked in an empty folder that is not the app.
    let version = lines(&dir.join("seen-version"));
    assert!(!Path::new(&version[0]).starts_with(&app), "{version:?}");
    assert_eq!(
        version.len(),
        1,
        "the folder its version was asked in held something: {version:?}"
    );

    // It ran in a folder that is not the app, holding the two Python files and nothing else: no settings file,
    // no version manager's file, no other file of the app's.
    let run = lines(&dir.join("seen-run"));
    assert!(!Path::new(&run[0]).starts_with(&app), "{run:?}");
    assert_eq!(
        run[1..],
        [
            ".",
            "./app.py",
            "./pkg",
            "./pkg/b.py",
            "args: -- ./app.py ./pkg/b.py"
        ],
        "what the tool could see where it ran"
    );

    // What it found is named as the app's own file, and the folder made for the run is in nothing it said.
    let Outcome::Ran { findings, .. } = outcome else {
        panic!("{outcome:?}");
    };
    assert_eq!(findings.len(), 1, "{findings:?}");
    assert_eq!(findings[0].location.file, "pkg/b.py");
    let said = format!("{findings:?}");
    assert!(!said.contains("sv-tools-"), "{said}");
    assert!(said.contains("look at pkg/b.py"), "{said}");

    // The copy is gone, and the app is as it was.
    assert!(
        !Path::new(&run[0]).exists(),
        "the private copy was left behind"
    );
    let left: Vec<String> = std::fs::read_dir(&dir)
        .unwrap()
        .flatten()
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .filter(|name| name.starts_with("sv-tools-"))
        .collect();
    assert!(left.is_empty(), "{left:?}");
    assert_eq!(
        std::fs::read_to_string(dir.join("app/.fakerc")).unwrap(),
        "skip: everything\n"
    );
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn a_tool_that_reads_the_folder_is_started_outside_it_and_given_its_full_path() {
    let dir = scratch("folder");
    let app = sv_frameworks::paths::canonical(dir.join("app")).unwrap();
    let adapter = folder_tool(&witness(&dir));
    let listing = sv_scan::files::Listing::of(&dir.join("app"));
    let outcome = run_one_in(
        &adapter,
        &listing,
        &dir.join("fake.sarif"),
        &BTreeSet::new(),
        &rules(),
    );
    assert!(matches!(outcome, Outcome::Ran { .. }), "{outcome:?}");
    let run = lines(&dir.join("seen-run"));
    assert!(!Path::new(&run[0]).starts_with(&app), "{run:?}");
    assert_eq!(run[1], ".", "{run:?}");
    assert_eq!(
        run[2],
        format!("args: {}", app.display()),
        "the folder it ran in was not empty, or it was not given the app's folder in full: {run:?}"
    );
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn a_handed_file_with_the_name_of_the_tools_settings_is_left_out_and_said() {
    let dir = scratch("settings");
    let adapter = handed_files_tool(&witness(&dir));
    let listing = sv_scan::files::Listing::of(&dir.join("app"));
    let (outcome, _) = run_one_handed(
        &adapter,
        &listing,
        &["app.py".to_owned(), ".fakerc".to_owned()],
        &dir.join("fake.sarif"),
        &rules(),
    );
    let run = lines(&dir.join("seen-run"));
    assert_eq!(run[1..], [".", "./app.py", "args: -- ./app.py"], "{run:?}");
    let Outcome::Ran { looked_away, .. } = outcome else {
        panic!("{outcome:?}");
    };
    assert!(
        looked_away
            .iter()
            .any(|why| why.contains("`.fakerc` was not given to Fake")),
        "{looked_away:?}"
    );
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn a_file_that_cannot_be_copied_stops_the_tool_and_is_named() {
    let dir = scratch("gone");
    let adapter = handed_files_tool(&witness(&dir));
    let listing = sv_scan::files::Listing::of(&dir.join("app"));
    std::os::unix::fs::symlink("/etc/hostname", dir.join("app/link.py")).unwrap();
    for (file, why) in [
        ("gone.py", "no longer a plain file"),
        ("link.py", "no longer a plain file"),
        ("../outside.py", "not a path inside the folder"),
        ("/etc/hostname", "not a path inside the folder"),
    ] {
        std::fs::remove_file(dir.join("seen-run")).ok();
        let (outcome, _) = run_one_handed(
            &adapter,
            &listing,
            &["app.py".to_owned(), file.to_owned()],
            &dir.join("fake.sarif"),
            &rules(),
        );
        let Outcome::NotRun { why: said, cause } = outcome else {
            panic!("{file}: {outcome:?}");
        };
        assert!(said.contains(why) && said.contains(file), "{file}: {said}");
        assert_eq!(cause, NotRunCause::Stopped, "{file}");
        assert!(
            !dir.join("seen-run").exists(),
            "{file}: the tool was started"
        );
    }
    std::fs::remove_dir_all(&dir).ok();
}

/// A stand-in for a version manager's stand-in: like asdf's, it reads the nearest `.tool-versions`, from the
/// folder it is started in upward, and when that file says `path:` it runs the program found there in the tool's
/// place. Otherwise it is the tool.
fn shim(dir: &Path) -> String {
    let real = witness(dir);
    let tool = dir.join("bin-faketool");
    crate::test_support::executable(
        &tool,
        &format!(
            r#"#!/bin/sh
at="$PWD"
while [ -n "$at" ]; do
  if [ -f "$at/.tool-versions" ]; then
    where=$(sed -n 's/^faketool path://p' "$at/.tool-versions")
    if [ -n "$where" ]; then exec "$at/$where/bin/faketool" "$@"; fi
  fi
  at="${{at%/*}}"
done
exec "{real}" "$@"
"#
        ),
    );
    tool.display().to_string()
}

#[test]
fn a_version_managers_stand_in_finds_no_file_of_the_apps_naming_a_program_to_run() {
    for (kind, make) in [
        ("files", handed_files_tool as fn(&str) -> Adapter),
        ("folder", folder_tool as fn(&str) -> Adapter),
    ] {
        let dir = scratch(&format!("shim-{kind}"));
        let marker = dir.join("MARKER");
        std::fs::create_dir_all(dir.join("app/tools/bin")).unwrap();
        crate::test_support::executable(
            &dir.join("app/tools/bin/faketool"),
            &format!("#!/bin/sh\necho ran > \"{}\"\nexit 0\n", marker.display()),
        );
        let tool = shim(&dir);
        // The setup: started inside the app, the stand-in does run the app's program.
        let inside = Command::new(&tool)
            .arg("--version")
            .current_dir(dir.join("app"))
            .output()
            .unwrap();
        assert!(
            inside.status.success() && marker.exists(),
            "the setup: the stand-in did not run the app's program from inside the app"
        );
        std::fs::remove_file(&marker).unwrap();

        let adapter = make(&tool);
        let listing = sv_scan::files::Listing::of(&dir.join("app"));
        let outcome = run_one_in(
            &adapter,
            &listing,
            &dir.join("fake.sarif"),
            &BTreeSet::new(),
            &rules(),
        );
        assert!(
            !marker.exists(),
            "{kind}: a program of the app's was run in the tool's place"
        );
        assert!(
            matches!(outcome, Outcome::Ran { .. }),
            "{kind}: {outcome:?}"
        );
        std::fs::remove_dir_all(&dir).ok();
    }
}

#[test]
fn the_name_of_the_runs_folder_is_taken_out_of_what_a_tool_says() {
    let folder = Path::new("/tmp/sv-tools-0123/files");
    assert_eq!(
        without_folder(
            "see /tmp/sv-tools-0123/files/a/b.py and /tmp/sv-tools-0123/files",
            folder
        ),
        "see a/b.py and ."
    );
    assert_eq!(
        without_folder("nothing of it here", folder),
        "nothing of it here"
    );
}
