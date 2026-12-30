//! Backlog 1047: whether an app has infrastructure files is answered from every name a Dockerfile goes by. The claim is
//! one whose absence is an answer (ADR-015), so a name not looked for agreed with an owner who said there are none.

use std::path::PathBuf;
use sv_frameworks::Condition;
use sv_scan::files::Listing;
use sv_scan::{Evidence, Signatures, scan_listing_app};

const APP: (&str, &str) = (
    "server.js",
    "require('http').createServer((q, s) => s.end('ok')).listen(3000);\n",
);
const IMAGE: &str = "FROM node:22\nCOPY . .\n";

/// The file that shows the app has infrastructure files, or `None` for the answer that it has none.
fn shown_by(files: &[(&str, &str)]) -> Option<String> {
    let files: Vec<(&str, &[u8])> = files.iter().map(|(p, t)| (*p, t.as_bytes())).collect();
    shown_beside(&files, &[])
}

/// The same, with the folders `stackvet.toml` says are not the app.
fn shown_beside(files: &[(&str, &[u8])], not_the_app: &[String]) -> Option<String> {
    let dir = sv_frameworks::scratch::Scratch::new("sv-dockerfile-names");
    for (path, contents) in [(APP.0, APP.1.as_bytes())].iter().chain(files) {
        let path = dir.join(path);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, contents).unwrap();
    }
    let data = |file: &str| {
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../data")
            .join(file)
    };
    let sigs = Signatures::load(&data("claim-corroborators.json")).expect("signatures load");
    let listing = Listing::of(&dir);
    for (path, _) in files {
        assert!(listing.all_paths().contains(*path), "{path} was not listed");
    }
    let report = scan_listing_app(&listing, &sigs, not_the_app).expect("scan");
    // It speaks to this claim alone: an app with a Dockerfile has not thereby shown sign-in, or CI.
    for other in report
        .answers
        .iter()
        .filter(|a| a.condition != Condition::Iac)
    {
        assert_ne!(other.value, Some(true), "{other:?}");
    }
    let answer = report
        .answers
        .iter()
        .find(|a| a.condition == Condition::Iac)
        .expect("answered");
    match (&answer.value, &answer.evidence) {
        (Some(true), Evidence::File { path }) => Some(path.clone()),
        (Some(false), Evidence::NothingFound { .. }) => None,
        other => panic!("{files:?} answered {other:?}"),
    }
}

#[test]
fn every_name_shows_infrastructure_files() {
    for path in [
        "Dockerfile",
        "deploy/Containerfile",
        "Dockerfile.prod",
        "deploy/api.Dockerfile",
        "Containerfile.prod",
        "api.containerfile",
        "Dockerfile-prod",
        "Dockerfile_prod",
    ] {
        assert_eq!(shown_by(&[(path, IMAGE)]).as_deref(), Some(path));
    }
    // The plain name is enough by itself, as it was.
    assert_eq!(
        shown_by(&[("Dockerfile", "")]).as_deref(),
        Some("Dockerfile")
    );
}

/// Each made to look like one: a claim must not be borne out by it.
#[test]
fn a_file_only_named_like_one_shows_nothing() {
    for (path, contents) in [
        ("dockerfile-lint", "#!/bin/sh\nexit 0\n"),
        (
            "Dockerfile.md",
            "# Our image\n\nFrom here on, read the wiki.\n",
        ),
        ("Dockerfile.dockerignore", "FROM node\n"),
        ("docs/MyDockerfile", IMAGE),
        ("dockerfile_parser.txt", IMAGE),
    ] {
        assert_eq!(shown_by(&[(path, contents)]), None, "{path}");
    }
}

/// The scan would rather ask too much than call a file it could not read absent.
#[test]
fn one_that_cannot_be_read_counts() {
    let not_text: &[u8] = &[0, 159, 146, 150, 0, 1, 2, 3];
    let dir = sv_frameworks::scratch::Scratch::new("sv-dockerfile-unread");
    std::fs::write(dir.join("Dockerfile-prod"), not_text).unwrap();
    let listing = Listing::of(&dir);
    let entry = listing.app_files().next().expect("listed");
    assert!(entry.read_text().is_err(), "the setup: it cannot be read");
    assert_eq!(
        shown_beside(&[("Dockerfile-prod", not_text)], &[]).as_deref(),
        Some("Dockerfile-prod")
    );
}

#[test]
fn one_in_a_folder_that_is_not_the_app_shows_nothing_and_the_first_by_path_is_named() {
    let image = IMAGE.as_bytes();
    let samples = ("samples/Dockerfile.prod", image);
    assert_eq!(
        shown_beside(&[samples], &["samples".to_owned()]),
        None,
        "it is set apart"
    );
    assert_eq!(
        shown_beside(&[samples], &[]).as_deref(),
        Some("samples/Dockerfile.prod"),
        "the control"
    );
    assert_eq!(
        shown_beside(&[samples, ("api.Dockerfile", image)], &[]).as_deref(),
        Some("api.Dockerfile")
    );
}
