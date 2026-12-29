//! The image that carries Semgrep and Bandit (`tools-image/`, ADR-182) is held to what its record says: Semgrep is told
//! where its rules are and never left to fetch them, every package is checked by its hash, and nothing is in it that `sv`
//! may not hand on.

use std::path::{Path, PathBuf};

fn folder() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tools-image")
}

fn read(name: &str) -> String {
    std::fs::read_to_string(folder().join(name)).unwrap()
}

/// The recipe without its comments.
fn recipe() -> String {
    let lines: Vec<String> = read("Dockerfile")
        .lines()
        .filter(|l| !l.trim_start().starts_with('#'))
        .map(str::to_owned)
        .collect();
    lines.join("\n")
}

#[test]
fn semgrep_is_told_where_its_rules_are_by_the_name_sv_reads() {
    let named = format!("{}=/semgrep-rules", sv_cli::assemble::SEMGREP_RULES);
    assert!(recipe().contains(&named), "{named} is not set");
}

/// Semgrep keeps its settings under `HOME` and does not start where it cannot write them. Docker gives a user the image
/// does not know, as `--user` on Linux does, `/`. That it starts is what `tools/image_smoke.py` shows.
#[test]
fn home_is_a_folder_any_user_can_write_to() {
    assert!(recipe().contains("HOME=/tmp"), "HOME is left to Docker");
}

#[test]
fn the_image_ends_as_an_ordinary_user() {
    let users: Vec<String> = recipe()
        .lines()
        .filter_map(|l| l.strip_prefix("USER ").map(str::to_owned))
        .collect();
    assert_eq!(users, ["root", "10001:10001"]);
}

#[test]
fn every_package_is_one_version_checked_by_its_hash_and_none_is_built_there() {
    let recipe = recipe();
    for needed in ["--require-hashes", "--only-binary :all:"] {
        assert!(recipe.contains(needed), "{needed}");
    }
    let list = read("requirements.txt");
    let packages: Vec<&str> = list
        .lines()
        .filter(|l| !l.starts_with(['#', ' ']) && !l.is_empty())
        .collect();
    assert!(packages.len() > 50, "the setup: the list was read");
    let mut left = list.as_str();
    for package in &packages {
        assert!(package.contains("=="), "{package}");
        left = &left[left.find(package).unwrap() + package.len()..];
        assert!(
            left.trim_start().starts_with("--hash=sha256:"),
            "{package} has no hash"
        );
    }
}

/// Semgrep's rules, Brakeman, and CodeQL are under licenses the owner accepted because `sv` hands none of them on.
#[test]
fn nothing_is_in_it_that_sv_may_not_hand_on() {
    let all = format!("{}\n{}", recipe(), read("requirements.txt")).to_lowercase();
    for not_ours in [
        "brakeman",
        "codeql",
        "gosec",
        "semgrep.dev",
        "semgrep-rules.git",
    ] {
        assert!(!all.contains(not_ours), "{not_ours}");
    }
    let mut here: Vec<String> = std::fs::read_dir(folder())
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    here.sort();
    let ours = [
        "Dockerfile",
        "pyproject.toml",
        "requirements.in",
        "requirements.txt",
    ];
    assert_eq!(here, ours, "only the recipe, its packages, and their rules");
}
