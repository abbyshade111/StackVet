//! An image named with no digest is a finding, one named by a digest is credited in part, and one that cannot be read is
//! not assessed (backlog 0820).

use super::*;
use crate::defaults::Table;
use crate::{Checked, check, dockerfile};
use sv_core::Severity;

fn digest() -> String {
    format!("sha256:{}", "0123456789abcdef".repeat(4))
}

fn run(test: &str, files: &[(&str, &str)]) -> Checked {
    let root = sv_frameworks::scratch::Scratch::unmade(format!(
        "cv-rules-images-{test}-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    for (name, text) in files {
        std::fs::write(root.join(name), text).unwrap();
    }
    let checked = check(&root, &Table::load().expect("the table of defaults loads"));
    let _ = std::fs::remove_dir_all(&root);
    for (name, _) in files {
        let read = checked.read.iter().any(|(_, file)| file == name);
        assert!(read, "the setup: {name} was read: {:?}", checked.unread);
    }
    checked
}

fn said(checked: &Checked) -> Vec<(&str, &Outcome)> {
    checked
        .assessed
        .iter()
        .filter(|a| a.rule_id == rules::IMAGE_NO_DIGEST.id)
        .map(|a| (a.unit.as_str(), &a.outcome))
        .collect()
}

/// The one line for a Dockerfile holding `text`.
fn of(text: &str) -> Option<Outcome> {
    let checked = run("dockerfile", &[("Dockerfile", text)]);
    let said = said(&checked);
    assert!(said.len() < 2, "{said:?}");
    said.first().map(|(_, outcome)| (*outcome).clone())
}

#[test]
fn a_dockerfile_that_names_images_by_tag_is_one_low_finding_naming_each() {
    let text = format!(
        "FROM node:24 AS build\nRUN npm ci\nFROM golang@{0} AS tools\nFROM nginx\nCOPY --from=build /app /srv\nCOPY \
         --from=busybox:1.38 /bin/sh /sh\nRUN --mount=type=bind,from=alpine:3.25,target=/a true\n",
        digest()
    );
    let checked = run("tags", &[("Dockerfile", &text)]);
    let finding = checked
        .evidence
        .findings
        .iter()
        .find(|f| f.rule_id == rules::IMAGE_NO_DIGEST.id)
        .expect("a finding");
    assert_eq!(finding.severity, Severity::Low);
    assert!(finding.requirement_ids.is_empty());
    assert_eq!(
        (finding.location.file.as_str(), finding.location.line),
        ("Dockerfile", 1)
    );
    assert!(
        finding
            .description
            .contains("node:24, nginx, busybox:1.38, alpine:3.25"),
        "{}",
        finding.description
    );
}

#[test]
fn a_dockerfile_whose_every_image_has_a_digest_is_credited_in_part() {
    let text = format!(
        "FROM --platform=linux/amd64 node:24@{0} AS Build\nFROM scratch\nCOPY --from=build /app /\nCOPY --from=0 /b /\n",
        digest()
    );
    assert!(
        matches!(of(&text), Some(Outcome::SetSafe { .. })),
        "{:?}",
        of(&text)
    );
    // Whatever fills in the registry's name, the digest decides what is fetched.
    let text = format!("ARG REGISTRY\nFROM ${{REGISTRY}}/node:24@{}\n", digest());
    assert!(
        matches!(of(&text), Some(Outcome::SetSafe { .. })),
        "{:?}",
        of(&text)
    );
    // Nothing is fetched, so there is nothing to say.
    assert_eq!(of("FROM scratch\nCOPY app /\n"), None);
}

/// Names made to look as if they held a digest (ADR-169).
#[test]
fn what_only_looks_like_a_digest_is_never_credited() {
    let whole = digest();
    for (text, finding) in [
        (format!("FROM node:24 # @{whole}\n"), true),
        (format!("# node:24@{whole}\nFROM node:24\n"), true),
        ("FROM node:24-sha256\n".to_owned(), true),
        (format!("FROM node:{}\n", whole.replace(':', "-")), true),
        // One image without a digest, behind one with it, or behind a later stage.
        (
            format!("FROM node@{whole}\nCOPY --from=nginx:1.27 / /\n"),
            true,
        ),
        (format!("FROM node:24 AS later\nFROM node@{whole}\n"), true),
        // A stage that is named only further down is an image here.
        (format!("FROM base\nFROM node@{whole} AS base\n"), true),
        (format!("FROM node@{}\n", &whole[..60]), false),
        (format!("FROM node@{whole}0\n"), false),
        // One image that cannot be read, beside one with a digest.
        (
            format!("ARG BASE\nFROM node@{whole} AS build\nFROM ${{BASE}}\n"),
            false,
        ),
        ("FROM node@latest\n".to_owned(), false),
        (format!("ARG AT=@{whole}\nFROM node:24$AT\n"), false),
        ("FROM node:24@${DIGEST}\n".to_owned(), false),
        (format!("FROM {whole}\n"), false),
    ] {
        match of(&text) {
            Some(Outcome::SetUnsafe { .. }) => assert!(finding, "{text}"),
            Some(Outcome::Unknown { .. }) => assert!(!finding, "{text}"),
            other => panic!("{text}: {other:?}"),
        }
    }
}

#[test]
fn a_compose_service_is_asked_of_the_image_it_fetches_and_not_of_one_built_here() {
    let compose = format!(
        "services:\n  web:\n    build: .\n    image: shop/web\n  worker:\n    image: shop/web:latest\n  db:\n    user: \
         \"70\"\n    image: postgres:18\n  cache:\n    image: redis:8@{}\n  queue:\n    image: ${{QUEUE}}\n",
        digest()
    );
    let checked = run("compose", &[("compose.yaml", &compose)]);
    let said = said(&checked);
    let units: Vec<&str> = said.iter().map(|(unit, _)| *unit).collect();
    assert_eq!(
        units,
        [
            "compose service `db` in compose.yaml",
            "compose service `cache` in compose.yaml",
            "compose service `queue` in compose.yaml"
        ]
    );
    let Outcome::SetUnsafe { value, at } = said[0].1 else {
        panic!("{:?}", said[0]);
    };
    assert_eq!((value.as_str(), at.line), ("postgres:18", 9));
    assert!(
        matches!(said[1].1, Outcome::SetSafe { .. }),
        "{:?}",
        said[1]
    );
    assert!(
        matches!(said[2].1, Outcome::Unknown { .. }),
        "{:?}",
        said[2]
    );
}

#[test]
fn a_stage_is_known_by_its_name_in_any_capitals() {
    let stages = dockerfile::parse(
        "FROM a:1 AS Tools\nFROM TOOLS AS b\nFROM b\nCOPY --from=\"tools\" x y\n",
    )
    .unwrap();
    assert_eq!(from_outside(&stages), [("a:1".to_owned(), 1)]);
}
