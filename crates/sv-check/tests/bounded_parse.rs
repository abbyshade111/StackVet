//! Every reader in `sv-check` parses through `bounded::parse`, which does not read a tree deeper than 1,000 levels
//! (23 December 2026, ADR-164). A reader that parses some other way would bring back the crash the depth ends.

use std::path::Path;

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

#[test]
fn no_reader_parses_a_tree_any_other_way() {
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut files = Vec::new();
    rust_files(&src, &mut files);
    assert!(files.len() > 100, "the setup: the crate's files were found");
    let mut through = 0;
    let mut around = Vec::new();
    for file in files {
        let name = file
            .strip_prefix(&src)
            .unwrap()
            .to_string_lossy()
            .replace('\\', "/");
        // Test files parse small trees of their own making; this file and the helper name the call itself.
        if name.ends_with("tests.rs") || name.contains("/tests/") || name == "bounded.rs" {
            continue;
        }
        let text = std::fs::read_to_string(&file).unwrap();
        through += text.matches("bounded::parse").count();
        for (n, line) in text.lines().enumerate() {
            let code = line.split("//").next().unwrap_or(line);
            if code.contains(".parse(") && code.contains(", None)") {
                around.push(format!("{name} line {}", n + 1));
            }
        }
    }
    assert!(
        through >= 10,
        "the setup: the readers that parse were found ({through})"
    );
    assert!(
        around.is_empty(),
        "these parse a tree without the depth limit; use `crate::bounded::parse`: {around:?}"
    );
}
