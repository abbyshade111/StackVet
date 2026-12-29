//! What the list of packages says of a `pyproject.toml` that asks for none (backlog 1028).

use super::*;
use sv_frameworks::scratch::Scratch;

fn sbom_of(label: &str, files: &[(&str, &str)]) -> Sbom {
    let dir = Scratch::unmade(format!("sv-settings-only-{label}-{}", std::process::id()));
    std::fs::remove_dir_all(&dir).ok();
    for (name, text) in files {
        let path = dir.join(name);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }
    let sbom = build(&dir);
    std::fs::remove_dir_all(&dir).ok();
    sbom
}

const SETTINGS: &str = "[tool.uv.pip]\nonly-binary = [\":all:\"]\n";

#[test]
fn a_list_that_was_read_is_not_said_to_be_missing() {
    let pinned = format!("flask==3.0.0 --hash=sha256:{}\n", "a".repeat(64));
    let sbom = sbom_of(
        "read",
        &[
            ("image/pyproject.toml", SETTINGS),
            ("image/requirements.txt", &pinned),
        ],
    );
    assert_eq!(sbom.components.len(), 1);
    assert_eq!(sbom.unread, []);
    assert!(sbom.is_complete());
}

/// ADR-169: the file passed over must not make a list that is not whole look whole.
#[test]
fn a_list_beside_it_that_gives_no_versions_is_still_said_to_be_missing() {
    let sbom = sbom_of(
        "loose",
        &[
            ("pyproject.toml", SETTINGS),
            ("requirements.txt", "flask>=3\n"),
        ],
    );
    assert!(!sbom.is_complete(), "{sbom:?}");
    assert!(sbom.unread[0].1.contains("requirements.txt"), "{sbom:?}");
}

#[test]
fn the_note_names_the_file_it_is_about_and_no_more() {
    let pinned = format!("flask==3.0.0 --hash=sha256:{}\n", "a".repeat(64));
    let sbom = sbom_of(
        "named",
        &[
            ("api/requirements.txt", &pinned),
            ("jobs/pyproject.toml", "[project]\nname = \"jobs\"\n"),
        ],
    );
    assert_eq!(sbom.components.len(), 1, "one Python package is listed");
    assert_eq!(
        sbom.unread[0].1,
        "Python is in use but nothing readable says which versions are installed for `jobs/pyproject.toml`, so none of \
         the packages it asks for are listed"
    );
}

/// A folder's name can hold a line break, and what follows it would read as a line of `sv`'s own.
#[cfg(unix)]
#[test]
fn a_folder_s_name_starts_no_line_of_its_own_in_a_note() {
    let sbom = sbom_of(
        "forged",
        &[(
            "a\nEverything was read/package.json",
            "{\"dependencies\": {\"a\": \"1\"}}\n",
        )],
    );
    let why = &sbom.unread[0].1;
    assert!(why.contains("a\\u{000A}Everything was read"), "{why}");
    assert!(!why.contains('\n'), "{why}");
}
