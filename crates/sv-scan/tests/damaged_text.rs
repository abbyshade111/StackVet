//! The reading every check starts from, given the tests' own files, damaged (backlog 0880): what the app is written in,
//! what it installs, and what it uses. None crashes, and each comes to an end.

use std::hint::black_box as done;
use sv_frameworks::damage::{self, Often::Times};
use sv_scan::{deps, ecosystems, files::Listing};

#[test]
fn no_damaged_file_crashes_the_scan() {
    let data = |name| sv_frameworks::data::file(name);
    let signatures = sv_scan::Signatures::load_all(&[
        &data("tech-signatures.json"),
        &data("claim-corroborators.json"),
    ]);
    let signatures = signatures.unwrap();
    // The tests that write a file naming packages: the others' files are read here only for what they are.
    let all: Vec<_> = (damage::samples(env!("CARGO_MANIFEST_DIR"), &["sv-scan", "sv-check"])
        .into_iter())
    .filter(|s| s.names.iter().any(|name| names_packages(name)))
    .collect();
    assert!(all.len() > 40, "the setup: {} files", all.len());
    damage::folders_hold(&all, Times(2), &[], |folder| {
        let listing = Listing::of(folder);
        done(sv_scan::scan_listing(&listing, &signatures).is_ok());
        done((deps::read_in(&listing), deps::unread_in(&listing)));
        for one in ecosystems::detect_in(&listing) {
            done(ecosystems::pinning(folder, &one));
        }
        done(ecosystems::python_declarations_in(&listing));
        done(ecosystems::unread_declarations_in(&listing));
    });
}

fn names_packages(name: &str) -> bool {
    let last = name.rsplit('/').next().unwrap_or(name);
    last.starts_with("build.gradle")
        || last.ends_with(".csproj")
        || [
            "Cargo.toml",
            "Gemfile",
            "Pipfile",
            "composer.json",
            "go.mod",
            "package.json",
            "pom.xml",
            "pyproject.toml",
            "requirements.txt",
            "setup.py",
        ]
        .contains(&last)
}
