//! The two packages in the tools image that are newer than Semgrep asks for (backlog 1019, ADR-182): the versions it asks
//! for have known vulnerabilities. The list keeps the fixed ones, and the recipe, which has to tell pip not to compare the
//! list with what each package asks for, looks for itself and lets nothing else through.

use std::path::Path;

fn read(name: &str) -> String {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tools-image");
    std::fs::read_to_string(folder.join(name)).unwrap()
}

/// The version the list pins a package to, as its first two numbers.
fn pinned(package: &str) -> (u32, u32) {
    let list = read("requirements.txt");
    let version = list
        .lines()
        .find_map(|l| l.strip_prefix(&format!("{package}==")))
        .unwrap_or_else(|| panic!("{package} is in the list"));
    let mut parts = version
        .split_whitespace()
        .next()
        .unwrap()
        .split('.')
        .map(|n| n.parse::<u32>().unwrap());
    (parts.next().unwrap(), parts.next().unwrap())
}

/// `mcp` below 1.30 has five known vulnerabilities, and Semgrep does not start with 2 or later. `wcmatch` below 13 has two.
#[test]
fn the_list_keeps_the_versions_without_the_known_vulnerabilities() {
    let mcp = pinned("mcp");
    assert!(((1, 30)..(2, 0)).contains(&mcp), "mcp {mcp:?}");
    let wcmatch = pinned("wcmatch");
    assert!(wcmatch >= (13, 0), "wcmatch {wcmatch:?}");
}

/// Told `--no-deps`, pip installs a list with a package missing without a word, so the recipe has to ask afterwards.
#[test]
fn what_pip_is_told_not_to_compare_the_recipe_compares_itself() {
    let recipe = read("Dockerfile");
    let installed = recipe.find("--no-deps -r ").expect("the list is installed");
    let checked = recipe
        .find("&& ! /opt/outside-tools/venv/bin/pip check")
        .expect("and then checked");
    assert!(installed < checked, "checked once it is installed");
    let allowed = recipe[checked..]
        .lines()
        .find(|l| l.contains("grep -vE"))
        .expect("what the check may say");
    assert!(
        allowed.contains(
            r"'^(No broken requirements found\.|semgrep [0-9.]+ has requirement (mcp|wcmatch)[=~])'"
        ),
        "only those two of Semgrep's may differ: {allowed}"
    );
}
