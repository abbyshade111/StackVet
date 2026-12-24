//! One reading of a command line, not one for each question (the review of 23 December 2026). Five places each split
//! a command at `&`, `|`, and `;` in their own way, and a fault mended in one lived on in the others. This reads the
//! source of `av-record` and `av-cli` and fails when a split at one of those characters appears that is not listed
//! here with why it is not a command being split.

use std::path::Path;

/// Each split at `&`, `|`, or `;` outside `shell.rs` and the tests: the file, the words of the line, and why it is
/// not a command line being split into its commands.
const NOT_A_COMMAND_SPLIT: [(&str, &str, &str); 3] = [
    (
        "av-record/src/tool_behavior.rs",
        ".split(['=', '<', '>', '!', '~', ';', '[', '@'])",
        "a package's name cut from the version and markers after it",
    ),
    (
        "av-record/src/tool_behavior.rs",
        "let after = command.rsplit('|').next().unwrap_or_default();",
        "what a download is piped into, in the list of commands worth a look (backlog 0867 has moving it)",
    ),
    (
        "av-cli/src/proxy_http.rs",
        "let size = size.split(';').next().unwrap_or_default().trim();",
        "an HTTP chunk's size, cut from the extensions after it",
    ),
];

fn rust_files(dir: &Path, out: &mut Vec<std::path::PathBuf>) {
    for entry in std::fs::read_dir(dir).unwrap().flatten() {
        let path = entry.path();
        if path.is_dir() {
            rust_files(&path, out);
        } else if path.extension().is_some_and(|e| e == "rs") {
            out.push(path);
        }
    }
}

/// Each line of `av-record`'s and `av-cli`'s own code, tests left out, that splits text at `&`, `|`, or `;`.
fn splits() -> Vec<(String, String)> {
    let crates = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
    let mut files = Vec::new();
    for name in ["av-record", "av-cli"] {
        rust_files(&crates.join(name).join("src"), &mut files);
    }
    assert!(
        files.iter().any(|f| f.ends_with("av-record/src/shell.rs"))
            && files.iter().any(|f| f.ends_with("av-cli/src/main.rs")),
        "the setup: both crates' code is found"
    );
    let mut out = Vec::new();
    for file in files {
        let name = file
            .strip_prefix(crates)
            .unwrap()
            .to_string_lossy()
            .replace('\\', "/");
        if name.ends_with("tests.rs") || name.contains("/tests/") || name.ends_with("/shell.rs") {
            continue;
        }
        for line in std::fs::read_to_string(&file).unwrap().lines() {
            let splits = ["split(", "split_once(", "rsplit(", "split_terminator("]
                .iter()
                .any(|s| line.contains(s));
            if splits && ["'&'", "'|'", "';'"].iter().any(|c| line.contains(c)) {
                out.push((name.clone(), line.trim().to_owned()));
            }
        }
    }
    out
}

#[test]
fn no_code_outside_the_shell_reader_splits_a_command_line_itself() {
    let found = splits();
    for (file, line) in &found {
        assert!(
            NOT_A_COMMAND_SPLIT
                .iter()
                .any(|(f, l, _)| f == file && l == line),
            "{file} splits text at a shell operator: `{line}`. Read a command with `shell::parts`; if this is not a \
             command line, add it to NOT_A_COMMAND_SPLIT with why."
        );
    }
    // And the list holds nothing that is no longer there.
    for (file, line, _) in NOT_A_COMMAND_SPLIT {
        assert!(
            found.iter().any(|(f, l)| f == file && l == line),
            "{file} no longer holds `{line}`: take it off the list"
        );
    }
}
