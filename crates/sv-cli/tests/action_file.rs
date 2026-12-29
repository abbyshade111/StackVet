//! The GitHub Action (`action.yml`, ADR-081) held to what the owner decided for it on 9 October 2026: the image the
//! publish job pushes, checked against its signature (ADR-080) before it runs; no network, the repository read-only,
//! never `--run`, and the outside tools only when its `tools` input asks (ADR-182); every action it uses pinned to a commit, as the workflows' are. Each is one line of a
//! file nobody runs on their own computer, so a test is the only thing that reads them before an app's workflow does.

use std::path::{Path, PathBuf};

fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// Read with `\n` line endings, as a Windows checkout gives `\r\n`.
fn read(path: &str) -> String {
    std::fs::read_to_string(repo().join(path))
        .unwrap_or_else(|e| panic!("{path}: {e}"))
        .replace("\r\n", "\n")
}

/// The images the publishing job pushes, one run of the job for each: `sv` alone, and `sv` with Semgrep and Bandit.
fn published_images() -> Vec<String> {
    let workflow = read(".github/workflows/rust.yml");
    let publish = workflow
        .split("\n  publish:\n")
        .nth(1)
        .expect("the workflow has a publish job");
    assert!(
        publish.contains("IMAGE: ${{ matrix.image }}\n"),
        "the setup: the publish job pushes the images it lists"
    );
    publish
        .lines()
        .filter_map(|l| l.trim().strip_prefix("- image: "))
        .map(str::to_owned)
        .collect()
}

/// The `docker run` command of the step that runs `sv`, joined across its continued lines.
fn docker_run(action: &str) -> String {
    // The one that runs the report: since ADR-111 the Action first asks the image's own help whether it knows
    // `--no-tools`, which is another `docker run`.
    action
        .match_indices("docker run ")
        .map(|(start, _)| {
            let mut command = String::new();
            for line in action[start..].lines() {
                let line = line.trim();
                command.push_str(line.trim_end_matches('\\'));
                command.push(' ');
                if !line.ends_with('\\') {
                    break;
                }
            }
            command
        })
        .find(|command| command.contains("\"${args[@]}\""))
        .expect("the Action runs the image with sv's arguments")
}

#[test]
fn the_action_runs_the_published_image_and_checks_its_signature_first() {
    let action = read("action.yml");
    let images = published_images();
    let image = "ghcr.io/abbyshade111/stackvet-sv";
    let with_tools = "ghcr.io/abbyshade111/stackvet-sv-tools";
    assert_eq!(images, [image, with_tools], "the setup");
    // With no image asked for it chooses between a release's and the newest, both of the one the publish job pushes
    // (`action_release_image.rs` runs the choosing; backlog 0917).
    assert!(
        action.contains(&format!("published={image}\n"))
            && action.contains("IMAGE=\"$published:latest\""),
        "the image the Action runs by default is not the one the publish job pushes ({image})"
    );
    assert!(
        action.contains(&format!("published={with_tools}; fi\n")),
        "the image the Action runs with `tools` is not the one the publish job pushes ({with_tools})"
    );
    let verify = action
        .find("gh attestation verify")
        .expect("the Action checks the image's signature");
    let run = action
        .find("docker run ")
        .expect("the Action runs the image");
    assert!(
        verify < run,
        "the signature is checked after the image has run"
    );
    assert!(
        action.contains("--signer-workflow abbyshade111/StackVet/.github/workflows/rust.yml"),
        "the signature check does not require this repository's own workflow to have signed it"
    );
    assert!(
        action.contains("--source-ref refs/heads/main"),
        "the signature check does not require the image to have been signed from main (backlog 0711)"
    );
}

#[test]
fn the_image_runs_without_a_network_or_write_access_to_the_code() {
    let action = read("action.yml");
    let command = docker_run(&action);
    assert!(command.contains("docker run"), "the setup: {command}");
    assert!(
        command.contains("--network none"),
        "no --network none: {command}"
    );
    assert!(
        command.contains("\"$GITHUB_WORKSPACE:$GITHUB_WORKSPACE:ro\""),
        "the repository is not mounted read-only: {command}"
    );
    assert!(
        command.contains("--user \"$(id -u):$(id -g)\""),
        "the image runs as root, not as the runner's user: {command}"
    );
}

#[test]
fn the_action_never_starts_the_app_or_runs_other_tools() {
    let action = read("action.yml");
    // Only the lines that run something; the comments say why these are left out.
    let code: String = action
        .lines()
        .filter(|l| !l.trim_start().starts_with('#'))
        .collect::<Vec<_>>()
        .join("\n");
    assert!(
        code.contains("args=(report "),
        "the setup: the Action builds sv's arguments"
    );
    // Word by word: `--no-tools` holds `--tools`.
    let words: Vec<&str> = code
        .split(|c: char| c.is_whitespace() || "()'\"".contains(c))
        .collect();
    for flag in ["--run", "--tools", "--slow"] {
        assert!(!words.contains(&flag), "the Action passes {flag}");
    }
    // The tools run by default since ADR-111, so leaving them out is something it now says, unless `tools` asks for them
    // (`action_tools.rs` runs both).
    assert!(
        code.contains("args+=(--no-tools)"),
        "the Action does not pass --no-tools"
    );
}

#[test]
fn every_action_it_uses_is_pinned_to_a_commit() {
    let action = read("action.yml");
    let uses: Vec<&str> = action
        .lines()
        .filter_map(|l| l.trim().strip_prefix("uses: "))
        .collect();
    assert!(
        uses.len() >= 2,
        "the setup: only {} uses: lines found",
        uses.len()
    );
    for line in uses {
        let reference = line.split_whitespace().next().unwrap_or("");
        let commit = reference.rsplit_once('@').map_or("", |(_, c)| c);
        assert!(
            commit.len() == 40 && commit.chars().all(|c| c.is_ascii_hexdigit()),
            "not pinned to a commit: {line}"
        );
    }
}

#[test]
fn the_readme_uses_the_action_from_main_or_a_release_not_the_archived_v1_branch() {
    // `v1` is the branch SecureVibe v1 is archived on: `@v1` would load the old app, which has no Action (ADR-081).
    let readme = read("README.md");
    let uses: Vec<&str> = readme
        .lines()
        .filter_map(|l| l.trim().strip_prefix("- uses: abbyshade111/StackVet@"))
        .collect();
    assert!(
        !uses.is_empty(),
        "the setup: the README shows no workflow using the Action"
    );
    for reference in uses {
        // At `main`, or at a release, three plain numbers (backlog 0917): never `v1`.
        let reference = reference.trim();
        let numbers: Vec<&str> = reference
            .strip_prefix('v')
            .unwrap_or("")
            .split('.')
            .collect();
        let release = numbers.len() == 3
            && numbers
                .iter()
                .all(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()));
        assert!(
            reference == "main" || release,
            "the README uses the Action at @{reference}"
        );
    }
}
