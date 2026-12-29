//! A crate the app has at two versions is tied to the one `Cargo.lock` gives the crate the code is in, and to neither
//! when that is not settled (backlog 1028).

use super::super::library_tests::{listed, provides};
use serde_json::Value;

const SOURCE: &str = "use sha2::{Digest, Sha256};\nfn a() { Sha256::digest(b); }\n";
const OLD: &str = "pkg:cargo/sha2@0.10.9";
const NEW: &str = "pkg:cargo/sha2@0.11.3";
const OPEN: &str = "pkg:cargo/sha2";

fn crate_named(name: &str) -> String {
    format!("[package]\nname = \"{name}\"\nversion = \"0.1.0\"\n[dependencies]\nsha2 = \"0.10\"\n")
}

/// A `Cargo.lock` with `sha2` at two versions, and `ours` given as each crate's name, `source` line, and dependencies.
fn lock(ours: &[(&str, &str, &str)]) -> String {
    let registry = "source = \"registry+https://github.com/rust-lang/crates.io-index\"\n";
    let mut out = "version = 4\n".to_owned();
    for version in ["0.10.9", "0.11.3"] {
        out.push_str(&format!(
            "\n[[package]]\nname = \"sha2\"\nversion = \"{version}\"\n{registry}"
        ));
    }
    for (name, source, uses) in ours {
        out.push_str(&format!(
            "\n[[package]]\nname = \"{name}\"\nversion = \"0.1.0\"\n{source}dependencies = [{uses}]\n"
        ));
    }
    out
}

fn versions_of(list: &Value) -> Vec<&str> {
    (list["components"].as_array().unwrap().iter())
        .filter(|c| c["name"] == "sha2")
        .map(|c| c["bom-ref"].as_str().unwrap())
        .collect()
}

#[test]
fn the_version_the_crate_is_built_with_is_the_one_and_there_is_one_entry() {
    // The other version is there for a package the app brings in.
    let locked = lock(&[
        ("app", "", "\"sha2 0.11.3\""),
        ("other", "source = \"registry+x\"\n", "\"sha2 0.10.9\""),
    ]);
    let list = listed(
        &[
            ("src/main.rs", SOURCE),
            ("Cargo.toml", &crate_named("app")),
            ("Cargo.lock", &locked),
        ],
        "locked-one",
    );
    assert_eq!(provides(&list, NEW), ["crypto:algorithm:SHA-256"]);
    assert!(list.to_string().contains("From sha2 0.11.3."), "{list:#}");
    // One known for cryptography stays listed at each version the app has: only the third entry is gone.
    assert_eq!(versions_of(&list), [OLD, NEW]);
}

#[test]
fn each_crate_of_a_workspace_has_its_own() {
    let locked = lock(&[
        ("a", "", "\"sha2 0.10.9\""),
        ("b", "", "\"sha2 0.11.3 (registry+x)\""),
    ]);
    let list = listed(
        &[
            ("Cargo.toml", "[workspace]\nmembers = [\"a\", \"a/b\"]\n"),
            ("Cargo.lock", &locked),
            ("a/Cargo.toml", &crate_named("a")),
            ("a/src/lib.rs", SOURCE),
            // Inside the other's folder, and still its own.
            ("a/b/Cargo.toml", &crate_named("b")),
            ("a/b/src/lib.rs", SOURCE),
        ],
        "locked-workspace",
    );
    let places = list["components"][0]["evidence"]["occurrences"]
        .as_array()
        .unwrap();
    let said: Vec<(&str, &str)> = (places.iter())
        .map(|p| {
            (
                p["location"].as_str().unwrap(),
                p["additionalContext"].as_str().unwrap(),
            )
        })
        .collect();
    assert_eq!(
        said,
        [
            ("a/b/src/lib.rs", "From sha2 0.11.3."),
            ("a/src/lib.rs", "From sha2 0.10.9.")
        ]
    );
}

/// ADR-169: each looks as if it settles the version, and does not.
#[test]
fn what_does_not_settle_the_version_leaves_it_open() {
    let registry = "source = \"registry+x\"\n";
    let app = crate_named("app");
    for (label, manifest, locked) in [
        (
            // Two versions, each under a name of the crate's own.
            "both",
            app.as_str(),
            lock(&[("app", "", "\"sha2 0.10.9\", \"sha2 0.11.3\"")]),
        ),
        (
            // A published package with the app's own name.
            "namesake",
            app.as_str(),
            lock(&[("app", registry, "\"sha2 0.10.9\"")]),
        ),
        (
            "two-of-the-name",
            app.as_str(),
            lock(&[
                ("app", "", "\"sha2 0.10.9\""),
                ("app", "", "\"sha2 0.11.3\""),
            ]),
        ),
        (
            // A version no list of the app's has.
            "not-listed",
            app.as_str(),
            lock(&[("app", "", "\"sha2 0.9.0\"")]),
        ),
        ("not-there", app.as_str(), lock(&[])),
        (
            "no-name",
            "[package]\nversion = \"0.1.0\"\n",
            lock(&[("app", "", "\"sha2 0.10.9\"")]),
        ),
    ] {
        let list = listed(
            &[
                ("src/main.rs", SOURCE),
                ("Cargo.toml", manifest),
                ("Cargo.lock", &locked),
            ],
            &format!("locked-{label}"),
        );
        assert_eq!(
            provides(&list, OPEN),
            ["crypto:algorithm:SHA-256"],
            "{label}"
        );
        assert_eq!(versions_of(&list), [OPEN, OLD, NEW], "{label}");
    }
}

#[test]
fn a_crate_with_no_lockfile_is_not_taken_for_the_one_around_it() {
    let list = listed(
        &[
            ("Cargo.toml", &crate_named("app")),
            ("Cargo.lock", &lock(&[("app", "", "\"sha2 0.11.3\"")])),
            ("src/main.rs", "fn main() {}\n"),
            // No workspace lists it, so nothing says what it is built with.
            ("apart/Cargo.toml", &crate_named("apart")),
            ("apart/src/lib.rs", SOURCE),
        ],
        "locked-apart",
    );
    assert_eq!(provides(&list, OPEN), ["crypto:algorithm:SHA-256"]);
}

#[test]
fn a_package_not_known_for_cryptography_is_listed_only_at_the_version_in_use() {
    let locked = lock(&[("app", "", "\"getrandom 0.11.3\"")]).replace("\"sha2\"", "\"getrandom\"");
    let list = listed(
        &[
            ("src/main.rs", "fn a() { getrandom::fill(&mut b); }\n"),
            (
                "Cargo.toml",
                &crate_named("app").replace("sha2", "getrandom"),
            ),
            ("Cargo.lock", &locked),
        ],
        "locked-random",
    );
    let all: Vec<&str> = (list["components"].as_array().unwrap().iter())
        .map(|c| c["bom-ref"].as_str().unwrap())
        .collect();
    assert_eq!(
        all,
        ["crypto:random:system", "pkg:cargo/getrandom@0.11.3"],
        "{list:#}"
    );
}

#[test]
fn a_folder_whose_name_starts_with_a_crate_s_is_not_in_that_crate() {
    let locked = lock(&[("app", "", "\"sha2 0.10.9\""), ("a", "", "\"sha2 0.11.3\"")]);
    let list = listed(
        &[
            ("Cargo.toml", &crate_named("app")),
            ("Cargo.lock", &locked),
            ("a/Cargo.toml", &crate_named("a")),
            ("a/src/lib.rs", "fn a() {}\n"),
            ("ab/hash.rs", SOURCE),
        ],
        "locked-prefix",
    );
    assert_eq!(provides(&list, OLD), ["crypto:algorithm:SHA-256"]);
}
