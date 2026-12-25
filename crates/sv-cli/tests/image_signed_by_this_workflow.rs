//! Every check of the published image's signature names this repository and the workflow that signs it, and the
//! release's notes name the release workflow and the tag (the deep review of 23 December 2026).
//!
//! `--owner abbyshade111` took an image that any repository of the owner's had signed, from any workflow there. The
//! Action already named both; the README and the publish job did not. `image_signed_from_main.rs` holds the branch.

use std::path::{Path, PathBuf};

fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// Each `gh attestation verify` command in `text` to its end: a `\` continues it onto the next line, and so does a
/// comment's next line that starts with an option.
fn checks(text: &str) -> Vec<&str> {
    text.match_indices("gh attestation verify")
        .map(|(at, _)| {
            let rest = &text[at..];
            let end = rest
                .match_indices('\n')
                .map(|(i, _)| i)
                .find(|&i| {
                    !rest[..i].trim_end().ends_with('\\')
                        && !rest[i + 1..].trim_start().starts_with("# --")
                })
                .unwrap_or(rest.len());
            &rest[..end]
        })
        .collect()
}

#[test]
fn every_image_signature_check_names_the_repository_and_the_workflow() {
    let mut seen = 0;
    for file in ["action.yml", "README.md", ".github/workflows/rust.yml"] {
        let text = std::fs::read_to_string(repo().join(file)).unwrap();
        let of_the_image: Vec<&str> = checks(&text)
            .into_iter()
            .filter(|c| c.contains("oci://"))
            .collect();
        assert!(
            !of_the_image.is_empty(),
            "the setup: {file} checks no image"
        );
        for command in of_the_image {
            seen += 1;
            for needed in [
                "--repo abbyshade111/StackVet",
                "--signer-workflow abbyshade111/StackVet/.github/workflows/rust.yml",
            ] {
                assert!(
                    command.contains(needed),
                    "{file}: no {needed} in: {command}"
                );
            }
            assert!(!command.contains("--owner"), "{file}: {command}");
        }
    }
    // The Action's, the README's, and the publish job's two: its comment and the check it runs.
    assert!(seen >= 4, "only {seen} checks read");
}

#[test]
fn the_release_notes_check_names_the_release_workflow_and_the_tag() {
    let text = std::fs::read_to_string(repo().join(".github/workflows/release.yml")).unwrap();
    let in_the_notes: Vec<&str> = checks(&text)
        .into_iter()
        .filter(|c| c.contains("$NAME.zip"))
        .collect();
    assert_eq!(in_the_notes.len(), 1, "the setup: the notes give one check");
    for needed in [
        "--repo $GITHUB_REPOSITORY",
        "--signer-workflow $GITHUB_REPOSITORY/.github/workflows/release.yml",
        "--source-ref refs/tags/$TAG",
    ] {
        assert!(
            in_the_notes[0].contains(needed),
            "no {needed} in: {}",
            in_the_notes[0]
        );
    }
}
