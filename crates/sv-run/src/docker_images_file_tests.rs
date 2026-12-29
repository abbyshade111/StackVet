//! The helper images are named in one file, `images/Dockerfile`, which the code compiles in, CI fetches from, and
//! Dependabot moves (backlog 0317). These hold the three readers to the same file.

use super::*;

const WORKFLOW: &str = include_str!("../../../.github/workflows/rust.yml");

#[test]
fn a_line_is_read_only_when_it_is_from_an_image_as_that_stage() {
    let image = |line: &str, stage: &str| {
        image_of_line(line.as_bytes(), stage.as_bytes())
            .map(|i| String::from_utf8(i.to_vec()).unwrap())
    };
    assert_eq!(
        image("FROM a:1@sha256:00 AS probe", "probe").as_deref(),
        Some("a:1@sha256:00")
    );
    assert_eq!(
        image("FROM a:1 AS probe\r", "probe").as_deref(),
        Some("a:1")
    );
    assert_eq!(
        image("FROM a:1 AS probe  ", "probe").as_deref(),
        Some("a:1")
    );
    // Another stage, a stage that only starts the same, no stage, a comment, and no image.
    assert_eq!(image("FROM a:1 AS mail", "probe"), None);
    assert_eq!(image("FROM a:1 AS probes", "probe"), None);
    assert_eq!(image("FROM a:1 AS pro", "probe"), None);
    assert_eq!(image("FROM a:1", "probe"), None);
    assert_eq!(image("# FROM a:1 AS probe", "probe"), None);
    assert_eq!(image("FROM  AS probe", "probe"), None);
}

/// Every `FROM` line of the file, by the same reading CI's `awk '/^FROM/ {print $2}'` does.
fn listed() -> Vec<&'static str> {
    IMAGES
        .lines()
        .filter(|line| line.starts_with("FROM"))
        .filter_map(|line| line.split_whitespace().nth(1))
        .collect()
}

#[test]
fn the_file_lists_the_helper_images_and_nothing_else() {
    let mut listed = listed();
    let mut helpers = HELPER_IMAGES.to_vec();
    // The setup: the file was read, and each helper was found in it by its own stage.
    assert_eq!(listed.len(), 9, "{listed:?}");
    assert_eq!(PROBE_IMAGE, helper_image("probe"));
    assert!(
        PROBE_IMAGE.starts_with("docker.io/library/busybox:"),
        "{PROBE_IMAGE}"
    );
    assert!(
        MAIL_IMAGE.starts_with("docker.io/axllent/mailpit:"),
        "{MAIL_IMAGE}"
    );
    assert!(
        PROVIDER_IMAGE.starts_with("docker.io/library/node:"),
        "{PROVIDER_IMAGE}"
    );
    assert!(
        BROWSER_IMAGE.starts_with("docker.io/chromedp/headless-shell:"),
        "{BROWSER_IMAGE}"
    );
    // The databases are Docker's own official images, not a namesake's (ADR-177).
    for service in crate::services::Service::ALL {
        // But pgvector, which has none of Docker's own: its own project's, on the same PostgreSQL as the plain one.
        if service == crate::services::Service::Pgvector {
            let version = |image: &str, before: &str| {
                let rest = image.split_once(before).expect("its version").1;
                rest.chars()
                    .take_while(char::is_ascii_digit)
                    .collect::<String>()
            };
            assert_eq!(
                version(service.image(), "docker.io/pgvector/pgvector:pg"),
                version(POSTGRES_IMAGE, "docker.io/library/postgres:")
            );
            continue;
        }
        // MongoDB's is called `mongo` there.
        let called = service.name().trim_end_matches("db");
        let official = format!("docker.io/library/{called}:");
        assert!(service.image().starts_with(&official), "{service:?}");
    }
    listed.sort_unstable();
    helpers.sort_unstable();
    assert_eq!(
        listed, helpers,
        "CI would fetch a different list than sv runs"
    );
}

#[test]
fn ci_fetches_the_helper_images_from_the_file_and_names_none_by_tag() {
    let fetches = WORKFLOW
        .matches("$(awk '/^FROM/ {print $2}' crates/sv-run/images/Dockerfile)")
        .count();
    // Once through the mirror, and once more signed in for what the mirror missed.
    assert_eq!(
        fetches, 2,
        "the suite's fetches no longer read images/Dockerfile"
    );
    for image in HELPER_IMAGES {
        let name = image.split(':').next().unwrap();
        // busybox and node are also the apps' own images in the tests, named there by tag; the two only sv starts
        // are named nowhere else in the workflow.
        if name == "busybox" || name == "node" {
            continue;
        }
        assert!(
            !WORKFLOW.contains(name),
            "rust.yml names {name} itself rather than reading it from images/Dockerfile"
        );
    }
}

/// Backlog 0519: each helper image is written in full, its registry first. Docker reads a short name as Docker Hub's
/// without saying so; Podman resolves one only through its own alias list or a search registry, and did not find the
/// browser's in the measurement of 0508.
#[test]
fn every_helper_image_names_its_registry() {
    assert_eq!(HELPER_IMAGES.len(), 9);
    for image in HELPER_IMAGES {
        let host = image.split('/').next().unwrap_or_default();
        assert!(
            image.contains('/') && host.contains('.'),
            "{image} does not start with the registry it comes from"
        );
        // The fingerprint stays, so a moved tag still cannot change what runs (ADR-019).
        assert!(image.contains("@sha256:"), "{image}");
    }
}
