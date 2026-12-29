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
            r"'^(No broken requirements found\.|semgrep [0-9.]+ has requirement (mcp==1\.29\.0|wcmatch~=8\.3),)'"
        ),
        "only those two of Semgrep's may differ, from what it asks today: {allowed}"
    );
}

/// The lines of a file that say something.
fn said(name: &str) -> Vec<String> {
    read(name)
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .map(str::to_owned)
        .collect()
}

/// Dependabot works the list out again from the three names, by the rules beside them (backlog 1017). Without the first rule
/// an update of Semgrep brings back the versions with known vulnerabilities; without the second, asking for a package Semgrep
/// does not take was answered with Semgrep 1.136. Both were seen, with the command Dependabot runs.
#[test]
fn the_list_is_made_from_three_names_by_the_rules_beside_them() {
    let names = said("requirements.in");
    assert_eq!(names, ["semgrep", "bandit", "bandit-sarif-formatter"]);
    let rules = said("pyproject.toml");
    for rule in [
        r#"override-dependencies = ["mcp>=1.30.0,<2", "wcmatch>=13.0.1,<14"]"#,
        r#"constraint-dependencies = ["semgrep>=1.189.0"]"#,
        r#"only-binary = [":all:"]"#,
    ] {
        assert!(rules.iter().any(|l| l == rule), "{rule} in {rules:?}");
    }
    assert!(pinned("semgrep") >= (1, 189), "not an older Semgrep");
    for name in names {
        pinned(&name);
    }
}

/// Dependabot reads how to make the list from the comment at its top, and from nowhere else: which Python, and for every
/// machine rather than the one it runs on.
#[test]
fn dependabot_makes_the_list_as_a_whole_and_for_the_images_python() {
    let settings = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../.github/dependabot.yml");
    let settings = std::fs::read_to_string(settings).unwrap();
    let entry = settings
        .split("- package-ecosystem: ")
        .find(|e| e.contains("directory: /tools-image\n"))
        .expect("Dependabot watches the list");
    assert!(entry.starts_with("uv\n"), "not one package at a time");
    let list = read("requirements.txt");
    let top: Vec<&str> = list.lines().take_while(|l| l.starts_with('#')).collect();
    let top = top.join("\n");
    for option in ["--universal", "--python-version 3.13"] {
        assert!(top.contains(option), "{option}");
    }
    // Words that would switch on an option nobody chose.
    for option in ["# via ", "--pre", "--no-binary", "--only-binary"] {
        assert!(!list.contains(option), "{option}");
    }
}
