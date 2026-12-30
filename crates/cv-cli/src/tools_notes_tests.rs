//! The comments that tell Trivy to leave a finding out (backlog 1034), each as Trivy 0.74.0 took it on 29 December 2026,
//! over a Dockerfile whose image is tagged `latest` (DS-0001).

use super::*;

#[test]
fn every_comment_trivy_was_seen_to_obey_is_found() {
    for comment in [
        "#trivy:ignore:DS-0001",
        "# trivy:ignore:DS-0001",
        "#trivy:ignore:ds-0001",
        "#trivy:ignore:AVD-DS-0001",
        "#trivy:ignore:use-specific-tags",
        "#trivy:ignore:*",
        "#trivy:ignore:DS-*",
        "##trivy:ignore:DS-0001",
        "# because trivy:ignore:DS-0001",
        "#trivy:ignore:DS-0001 because",
        "#trivy:ignore:DS-0001[a=b]",
        "#trivy:ignore:DS-0001:exp:2030-01-01",
        "#tfsec:ignore:DS-0001",
        // The pieces come in any order, and Trivy does not mind one it does not know: a search for
        // `trivy:ignore` alone finds none of these.
        "#trivy:exp:2030-01-01:ignore:DS-0001",
        "#trivy:ws:default:ignore:DS-0001",
        "#trivy:foo:bar:ignore:DS-0001",
        "#tfsec:exp:2030-01-01:ignore:DS-0001",
    ] {
        let text = format!("# a shop\n{comment}\r\nFROM ubuntu:latest\n");
        assert_eq!(
            trivy_ignore(&text).map(|(line, _)| line),
            Some(2),
            "{comment}"
        );
    }
}

#[test]
fn a_file_that_only_names_trivy_is_not_called_partial() {
    for line in [
        "FROM aquasec/trivy:0.74.0",
        "RUN trivy config --ignorefile .trivyignore .",
        "# trivy: ignore this image, it is small",
        "# checkov:skip=CKV_DOCKER_2:none needed",
        "# hadolint ignore=DL3007",
    ] {
        assert_eq!(trivy_ignore(line), None, "{line}");
    }
}

/// What such a file holds is not known, so the tool's run is not vouched for.
#[test]
fn a_file_that_cannot_be_read_again_is_named_for_both_tools() {
    let root = sv_frameworks::scratch::Scratch::new_canonical(format!(
        "cv-notes-unread-{}",
        std::process::id()
    ));
    std::fs::write(root.join("plain"), "FROM node:24\n").unwrap();
    std::fs::write(root.join("not-text"), [0xff, 0xfe, 0x00, 0xd8]).unwrap();
    let files = ["plain", "not-text", "gone"].map(str::to_owned);
    let adapters = load().unwrap();
    for id in ["trivy", "kube-linter"] {
        let adapter = adapters.all().iter().find(|a| a.id == id).unwrap();
        assert_eq!(
            left_out_by_a_note(adapter, &root, &files[..1]),
            None,
            "the setup: a plain file is read, and says nothing: {id}"
        );
        let said = left_out_by_a_note(adapter, &root, &files).expect("the run is partial");
        for file in ["not-text", "gone"] {
            assert!(
                said.contains(&format!("{file} (cv could not read it again")),
                "{id}: {said}"
            );
        }
        assert!(!said.contains("plain ("), "{id}: {said}");
    }
}
