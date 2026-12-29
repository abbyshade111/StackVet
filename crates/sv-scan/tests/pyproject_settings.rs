//! A `pyproject.toml` with settings for tools and no package to install is not a project of its own when another list of
//! packages speaks for its folder (backlog 1028). It was one, so `sv` said nothing gives Python's versions beside a
//! `requirements.txt` that gives every one.

use sv_frameworks::scratch::Scratch;

const SETTINGS: &str = "[tool.uv]\noverride-dependencies = [\"a>=1\"]\nconstraint-dependencies = [\"b>=1\"]\n[tool.uv.pip]\nonly-binary = [\":all:\"]\n";

fn manifests(label: &str, files: &[(&str, &str)]) -> Vec<String> {
    let dir = Scratch::unmade(format!("sv-pyproject-{label}-{}", std::process::id()));
    std::fs::remove_dir_all(&dir).ok();
    std::fs::create_dir_all(&dir).unwrap();
    for (name, text) in files {
        std::fs::write(dir.join(name), text).unwrap();
    }
    let found = sv_scan::ecosystems::detect(&dir);
    std::fs::remove_dir_all(&dir).ok();
    found.into_iter().map(|e| e.manifest).collect()
}

#[test]
fn settings_beside_a_list_of_packages_are_not_a_project() {
    for list in ["requirements.txt", "Pipfile"] {
        assert_eq!(
            manifests("beside", &[("pyproject.toml", SETTINGS), (list, "")]),
            [list]
        );
    }
}

/// ADR-169: passed over here, the one sign that the folder is Python would be gone, and the list would look whole.
#[test]
fn settings_alone_still_say_the_folder_is_python() {
    assert_eq!(
        manifests("alone", &[("pyproject.toml", SETTINGS)]),
        ["pyproject.toml"]
    );
    // Another language's list says nothing of Python.
    assert_eq!(
        manifests(
            "node",
            &[("pyproject.toml", SETTINGS), ("package.json", "{}")]
        ),
        ["package.json", "pyproject.toml"]
    );
}

/// ADR-169: each asks for packages, or may, in a file that is otherwise settings.
#[test]
fn a_file_that_may_ask_for_packages_is_a_project() {
    for (label, text) in [
        ("project", "[project]\nname = \"a\"\n"),
        ("build", "[build-system]\nrequires = [\"hatchling\"]\n"),
        ("groups", "[dependency-groups]\ndev = [\"a\"]\n"),
        ("poetry", "[tool.poetry]\nname = \"a\"\n"),
        ("flit", "[tool.flit.metadata]\nmodule = \"a\"\n"),
        ("uv-dev", "[tool.uv]\ndev-dependencies = [\"a\"]\n"),
        (
            "hatch",
            "[tool.hatch.envs.test]\nextra-dependencies = [\"a\"]\n",
        ),
        ("tox", "[tool.tox]\nrequires = [\"a\"]\n"),
        ("in-a-list", "[[tool.x.env]]\ndependencies = [\"a\"]\n"),
        ("workspace", "[tool.uv.workspace]\nmembers = [\"a\"]\n"),
        ("not-toml", "[tool.uv\n"),
    ] {
        let found = manifests(label, &[("pyproject.toml", text), ("requirements.txt", "")]);
        assert_eq!(found, ["requirements.txt", "pyproject.toml"], "{label}");
    }
}

#[test]
fn settings_with_a_lockfile_beside_them_are_read_with_it() {
    let found = manifests(
        "locked",
        &[
            ("pyproject.toml", SETTINGS),
            ("requirements.txt", ""),
            ("uv.lock", "version = 1\n"),
        ],
    );
    assert_eq!(found, ["requirements.txt", "pyproject.toml"]);
}
