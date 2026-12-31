//! Backlog 0876: every place a check reads a listed file directly, each with why a file it cannot read there is not
//! lost without a word. A check that goes through `Missed` is not here: it says so itself.
//!
//! Each was read on 25 December 2026. A read added to a file changes its count and this test fails, which is the
//! point: read the new one, and either read through `Missed` and say what was not read, or add it to the count with
//! a reason that is true of every read in the file. What this does not hold: a file read by its name
//! (`sv_frameworks::plain`), which was read in the same sweep and is not counted here.

use std::collections::BTreeMap;
use std::path::Path;

/// The file, how many times its program code reads a listed file directly, and why none of them is a silent gap.
const DIRECT: &[(&str, usize, &str)] = &[
    (
        "adapters.rs",
        1,
        "the line an outside tool's finding points at: a line not read keeps the finding as it is",
    ),
    (
        "ai_actions.rs",
        1,
        "finds only, in code files alone: a code file not read is named by the code scan",
    ),
    (
        "ai_bom.rs",
        1,
        "each code file not read is named in the list, which then says it is known not to be whole",
    ),
    (
        "ai_tool.rs",
        2,
        "each file not read is named, in the list of AI tool files not read or in a not-assessed line",
    ),
    (
        "ast.rs",
        4,
        "three name the file as not opened and hold back every rule that reads its language; the fourth reads \
         Python files a second time, after the first has already named any it could not read",
    ),
    (
        "cert_checks.rs",
        1,
        "a file over 2 MB is read in pieces, and any other not read is named in a not-assessed line",
    ),
    (
        "client_tech.rs",
        2,
        "finds only: a page not read is said by the code scan, which reads the same pages, and a package.json not \
         read is said by the package list",
    ),
    (
        "crypto_bom.rs",
        1,
        "each code file not read is named in the list, which then says it is known not to be whole",
    ),
    (
        "crypto_inventory.rs",
        1,
        "a list for a person to read, of code files only: a code file not read is named by the code scan",
    ),
    (
        "hosted_rules/buckets.rs",
        1,
        "finds only, in code files alone: a code file not read is named by the code scan",
    ),
    (
        "key_in_history.rs",
        1,
        "asks only whether a key from the history is in a file still: a file not read is named by the credential scan, \
         and the finding says it speaks of the files `sv` read",
    ),
    (
        "last_resort.rs",
        1,
        "credits only what it finds, so a file not read credits nothing",
    ),
    (
        "launch.rs",
        3,
        "each names the file in a not-assessed line: a Dockerfile or a Procfile not read, twice, and the \
         package.json a start script is written in",
    ),
    (
        "level_hints.rs",
        1,
        "suggests a level from words it finds, and concludes nothing from finding none",
    ),
    (
        "locate.rs",
        1,
        "names places in code files for a person to look: a code file not read is named by the code scan",
    ),
    (
        "look_away.rs",
        1,
        "each file not read is named in its own list of files not read",
    ),
    (
        "missed.rs",
        1,
        "the one read every other check here goes through",
    ),
    (
        "personal_fields.rs",
        1,
        "a list for a person to read, of code files only: a code file not read is named by the code scan",
    ),
    (
        "public_key_files.rs",
        1,
        "only gathers keys to try in one check that credits nothing, so a file not read leaves less to try and claims \
         nothing",
    ),
    (
        "public_keys.rs",
        1,
        "a file over 2 MB is read in pieces; any other not read is one the credential scan names, which reads \
         every file this does",
    ),
    (
        "rich_text.rs",
        2,
        "one finds the line a finding points at and falls back to the package list's first line; the other looks \
         for a sanitizer, and one not found in a file not read is a finding, never a pass",
    ),
    (
        "route_guards/pages.rs",
        3,
        "a list for a person to read: a page whose file is not read is listed all the same, and a code file or a \
         package.json not read is named by the scan",
    ),
    (
        "route_guards/removable.rs",
        1,
        "a file not read is named in what `sv weaken` says it passes over (`Found::unread`)",
    ),
    (
        "route_guards.rs",
        1,
        "a list for a person to read, of code files only: a code file not read is named by the code scan",
    ),
    (
        "running.rs",
        1,
        "picks private files to ask a running app for: one not read is not asked for, and the credit names how \
         many were",
    ),
    (
        "service_list.rs",
        1,
        "each code file not read is named in the list, which then says it is known not to be whole",
    ),
    (
        "session_settings.rs",
        1,
        "a list for a person to read, of code files only: a code file not read is named by the code scan",
    ),
    (
        "sign_in_paths.rs",
        1,
        "a list for a person to read, of code files only: a code file not read is named by the code scan",
    ),
    (
        "suite.rs",
        1,
        "credits only the tests it finds, so a test file not read credits nothing",
    ),
    (
        "weak_key_exchange.rs",
        1,
        "finds only, in code files only: a code file not read is named by the code scan",
    ),
    (
        "weak_keys.rs",
        1,
        "finds only, in code files only: a code file not read is named by the code scan",
    ),
];

/// A file's program code: what comes before its first test module, without its comment lines.
fn program(text: &str) -> impl Iterator<Item = &str> {
    text.lines()
        .take_while(|line| !line.starts_with("#[cfg(test)]"))
        .filter(|line| !line.trim_start().starts_with("//"))
}

/// Each program file under `dir` that reads a listed file directly, by its path from `root`, with how many times.
fn direct_reads(root: &Path, dir: &Path, into: &mut BTreeMap<String, usize>, seen: &mut usize) {
    let mut entries: Vec<_> = std::fs::read_dir(dir)
        .unwrap_or_else(|e| panic!("{}: {e}", dir.display()))
        .map(|entry| entry.expect("an entry of the source folder").path())
        .collect();
    entries.sort();
    for path in entries {
        let name = path.file_name().unwrap().to_string_lossy().into_owned();
        if path.is_dir() {
            if name != "test_support" {
                direct_reads(root, &path, into, seen);
            }
            continue;
        }
        if !name.ends_with(".rs") || name.ends_with("tests.rs") || name == "test_support.rs" {
            continue;
        }
        *seen += 1;
        let text = std::fs::read_to_string(&path).unwrap();
        let count: usize = program(&text)
            .map(|line| line.matches(".read_text()").count())
            .sum();
        if count > 0 {
            let relative = path
                .strip_prefix(root)
                .unwrap()
                .to_string_lossy()
                .replace('\\', "/");
            into.insert(relative, count);
        }
    }
}

#[test]
fn every_direct_read_of_a_listed_file_is_counted_here_with_its_reason() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut found = BTreeMap::new();
    let mut seen = 0;
    direct_reads(&root, &root, &mut found, &mut seen);
    // The setup: the walk read this crate's source, and saw the one read `Missed` itself makes.
    assert!(
        seen > 150,
        "{seen} program files read under {}",
        root.display()
    );
    assert_eq!(found.get("missed.rs"), Some(&1), "{found:?}");

    let listed: BTreeMap<String, usize> = DIRECT
        .iter()
        .map(|(file, count, _)| ((*file).to_owned(), *count))
        .collect();
    assert_eq!(listed.len(), DIRECT.len(), "a file is listed twice");
    for (file, _, why) in DIRECT {
        assert!(why.len() > 20, "{file} has a reason");
    }
    let mut wrong = Vec::new();
    for (file, count) in &found {
        match listed.get(file) {
            Some(listed) if listed == count => {}
            Some(listed) => wrong.push(format!("{file}: {count} direct reads, {listed} listed")),
            None => wrong.push(format!("{file}: {count} direct reads, not listed")),
        }
    }
    for file in listed.keys().filter(|file| !found.contains_key(*file)) {
        wrong.push(format!("{file}: listed, and it has no direct read now"));
    }
    assert!(
        wrong.is_empty(),
        "a check here reads a listed file with `.read_text()` where the list in this test does not say so:\n  {}\n\
         A file that is there and cannot be read must not be passed over without a word (backlog 0876). Read it \
         through `crate::missed::Missed` and say what was not read, or count it here with a reason that is true \
         of every read in that file.",
        wrong.join("\n  ")
    );
}

#[test]
fn the_count_leaves_out_comments_and_test_modules() {
    let text = "fn a() {\n    x.read_text();\n    // y.read_text() was here\n}\n#[cfg(test)]\nmod tests {\n    \
                fn b() { z.read_text(); }\n}\n";
    let count: usize = program(text)
        .map(|line| line.matches(".read_text()").count())
        .sum();
    assert_eq!(count, 1);
}
