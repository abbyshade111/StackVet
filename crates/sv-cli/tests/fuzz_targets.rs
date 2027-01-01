//! Every fuzzing target there is is one Cargo knows and one the weekly run runs (backlog 0880): a target in neither
//! list would look for nothing, and nothing would say so.

use std::collections::BTreeSet;
use std::path::Path;

/// What follows `before` on each line of `text` that has it, up to a letter a target's name cannot hold.
fn named(text: &str, before: &str) -> BTreeSet<String> {
    (text.lines())
        .filter_map(|line| line.trim_start().strip_prefix(before))
        .map(|rest| {
            rest.chars()
                .take_while(|c| c.is_ascii_alphanumeric() || *c == '_')
                .collect()
        })
        .collect()
}

#[test]
fn every_fuzzing_target_is_run_each_week() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let text = |name: &str| std::fs::read_to_string(root.join(name)).unwrap();
    let files: BTreeSet<String> = std::fs::read_dir(root.join("fuzz/fuzz_targets"))
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .map(|path| path.file_stem().unwrap().to_string_lossy().into_owned())
        .collect();
    assert!(
        files.len() >= 9 && files.contains("yaml"),
        "the setup: the targets are found: {files:?}"
    );
    let manifest = text("fuzz/Cargo.toml");
    assert_eq!(named(&manifest, "path = \"fuzz_targets/"), files);
    assert_eq!(
        named(&text(".github/workflows/fuzz.yml"), "- { target: "),
        files
    );
}
