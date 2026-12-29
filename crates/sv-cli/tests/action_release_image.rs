//! Which image the GitHub Action runs when none is asked for, and how a release's image gets its own tag (backlog
//! 0917; ADR-081, Later, 25 December 2026). Used at a release (`@v0.5.0`) the Action runs that release's own image;
//! used anywhere else it runs the newest from `main`, as it always did. The release workflow gives the released
//! commit's image the version's tag once, by copying a tag, and never moves it or `latest`.
//!
//! Both scripts are run here as they are written in their files, with a stand-in for `docker` that keeps tags in a
//! folder, so what is tested is the script a runner would run and not a description of it.
#![cfg(unix)]

use std::path::{Path, PathBuf};
use std::process::Command;

const PUBLISHED: &str = "ghcr.io/abbyshade111/stackvet-sv";
const SHA: &str = "0123456789abcdef0123456789abcdef01234567";

fn repo() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn read(path: &str) -> String {
    std::fs::read_to_string(repo().join(path)).unwrap_or_else(|e| panic!("{path}: {e}"))
}

/// The Action's lines between its two marks: the part that chooses the image.
fn choosing() -> String {
    let action = read("action.yml");
    let begin = action
        .find("# choose-the-image: begin")
        .expect("the Action marks where it chooses the image");
    let end = action
        .find("# choose-the-image: end")
        .expect("the Action marks where choosing ends");
    assert!(begin < end, "the setup: the marks are in order");
    action[begin..end].to_owned()
}

/// The script of the release workflow's step that tags the image: the lines under its `run: |`.
fn tagging() -> String {
    let workflow = read(".github/workflows/release.yml");
    let job = workflow
        .split("\n  image:\n")
        .nth(1)
        .expect("the release workflow has an image job");
    let step = &job[job
        .find("- name: Give the released commit's image the version's tag")
        .expect("the image job has its tagging step")..];
    let mut lines = step.lines().skip_while(|l| l.trim() != "run: |");
    let run = lines.next().expect("the tagging step runs a script");
    let indent = run.len() - run.trim_start().len();
    let script: Vec<&str> = lines
        .take_while(|l| l.trim().is_empty() || l.len() - l.trim_start().len() > indent)
        .collect();
    assert!(script.len() > 10, "the setup: the script was found whole");
    script.join("\n")
}

/// A folder holding a stand-in `docker` and `jq`, and the tags the stand-in registry has: one file a tag, holding
/// the digest it names. Every `docker` call is written to `calls`.
struct Registry {
    dir: sv_frameworks::scratch::Scratch,
}

impl Registry {
    fn new() -> Self {
        static MADE: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
        let dir = sv_frameworks::scratch::Scratch::new(format!(
            "sv-release-image-{}-{}",
            std::process::id(),
            MADE.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
        ));
        std::fs::create_dir(dir.path().join("tags")).unwrap();
        std::fs::create_dir(dir.path().join("bin")).unwrap();
        let docker = r#"#!/bin/sh
here=$(dirname "$0")/..
echo "$*" >> "$here/calls"
file() { printf '%s/tags/%s' "$here" "$(printf '%s' "$1" | tr '/:' '__')"; }
case "$1 $2 $3" in
  "login "*) cat > /dev/null; exit 0 ;;
  "logout "*) exit 0 ;;
  "pull "*) for last; do :; done; [ -f "$(file "$last")" ] ;;
  "buildx imagetools inspect") [ -f "$(file "$4")" ] || exit 1; printf '{"digest":"%s"}\n' "$(cat "$(file "$4")")" ;;
  "buildx imagetools create") cp "$(file "$6")" "$(file "$5")" ;;
  *) echo "stand-in docker: not expected: $*" >&2; exit 64 ;;
esac
"#;
        let jq = "#!/bin/sh\nsed -n 's/.*\"digest\":\"\\([^\"]*\\)\".*/\\1/p'\n";
        for (name, text) in [("docker", docker), ("jq", jq)] {
            let path = dir.path().join("bin").join(name);
            // Written by a child process, never by this one: a program written here is open for writing for a
            // moment, and a test that starts a program in that moment can make this one fail to run.
            sv_check::test_support::executable(&path, text);
        }
        Registry { dir }
    }

    fn tag_file(&self, tag: &str) -> PathBuf {
        let name = format!("{PUBLISHED}:{tag}").replace(['/', ':'], "_");
        self.dir.path().join("tags").join(name)
    }

    fn publish(&self, tag: &str, digest: &str) {
        std::fs::write(self.tag_file(tag), digest).unwrap();
    }

    fn digest(&self, tag: &str) -> Option<String> {
        std::fs::read_to_string(self.tag_file(tag)).ok()
    }

    fn calls(&self) -> String {
        std::fs::read_to_string(self.dir.path().join("calls")).unwrap_or_default()
    }

    /// Runs a script with the stand-ins first on `PATH`: its exit status, and what it printed.
    fn run(&self, script: &str, env: &[(&str, &str)]) -> (i32, String) {
        let path = format!(
            "{}:{}",
            self.dir.path().join("bin").display(),
            std::env::var("PATH").unwrap_or_default()
        );
        let out = Command::new("bash")
            .args(["-c", script])
            .env("PATH", path)
            .envs(env.iter().copied())
            .current_dir(self.dir.path())
            .output()
            .expect("bash runs");
        let said = format!(
            "{}{}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        );
        (out.status.code().unwrap_or(-1), said)
    }
}

/// The image the Action would run, used at `action_ref` and asked for `image`, with these tags published.
fn chosen(registry: &Registry, image: &str, action_ref: &str) -> (String, String) {
    let script = format!("set -e\n{}\nprintf 'CHOSEN=%s\\n' \"$IMAGE\"", choosing());
    let (code, said) = registry.run(&script, &[("IMAGE", image), ("ACTION_REF", action_ref)]);
    assert_eq!(code, 0, "the setup: the choosing script ran: {said}");
    let image = said
        .lines()
        .find_map(|l| l.strip_prefix("CHOSEN="))
        .unwrap_or_else(|| panic!("the setup: the script printed what it chose: {said}"))
        .to_owned();
    (image, said)
}

fn stand_in_works(registry: &Registry) {
    // The setup: the stand-in answers as a registry does, or every case below would pass for the wrong reason.
    registry.publish("setup", "sha256:setup");
    let (code, said) = registry.run(
        &format!("docker buildx imagetools inspect {PUBLISHED}:setup | jq -r .digest"),
        &[],
    );
    assert_eq!((code, said.trim()), (0, "sha256:setup"), "the setup");
    let (code, _) = registry.run(
        &format!("docker buildx imagetools inspect {PUBLISHED}:absent"),
        &[],
    );
    assert_ne!(code, 0, "the setup: a tag that is not there is not found");
}

#[test]
fn used_at_a_release_the_action_runs_that_releases_image() {
    let registry = Registry::new();
    stand_in_works(&registry);
    registry.publish("latest", "sha256:newest");
    registry.publish("v0.5.0", "sha256:released");
    let (image, said) = chosen(&registry, "", "v0.5.0");
    assert_eq!(image, format!("{PUBLISHED}:v0.5.0"));
    assert!(
        said.contains("::notice") && said.contains("v0.5.0"),
        "{said}"
    );
}

#[test]
fn used_anywhere_else_it_runs_the_newest_from_main() {
    let registry = Registry::new();
    registry.publish("latest", "sha256:newest");
    // `v1` is the branch v1 is archived on; a tag like it is published here so only the script's own reading of the
    // name keeps it out. The rest are not a release's name: a branch, a commit, nothing (a local `uses: ./`), a
    // pre-release, and a name with a command in it.
    registry.publish("v1", "sha256:not-a-release");
    registry.publish("main", "sha256:not-a-release");
    registry.publish("v0.5.0-rc1", "sha256:not-a-release");
    for action_ref in [
        "main",
        "v1",
        "",
        SHA,
        "v0.5.0-rc1",
        "v0.5",
        "0.5.0",
        "v0.5.0; touch broke",
        "v0.5.0\nv0.6.0",
    ] {
        let (image, said) = chosen(&registry, "", action_ref);
        assert_eq!(
            image,
            format!("{PUBLISHED}:latest"),
            "used at {action_ref:?}: {said}"
        );
        assert!(said.contains("::notice"), "used at {action_ref:?}: {said}");
    }
    assert!(
        !registry.dir.path().join("broke").exists(),
        "the name the Action is used at was run as a command"
    );
}

#[test]
fn a_release_with_no_image_of_its_own_says_so_and_runs_the_newest() {
    // v0.4.0 and earlier: released before a release's image had a tag.
    let registry = Registry::new();
    registry.publish("latest", "sha256:newest");
    let (image, said) = chosen(&registry, "", "v0.4.0");
    assert_eq!(image, format!("{PUBLISHED}:latest"));
    assert!(
        said.contains("::warning") && said.contains("v0.4.0"),
        "a release whose image is not there is run as the newest without a warning: {said}"
    );
}

#[test]
fn an_image_that_is_asked_for_is_the_one_run() {
    let registry = Registry::new();
    registry.publish("v0.5.0", "sha256:released");
    for image in ["stackvet/sv", "ghcr.io/abbyshade111/stackvet-sv:latest"] {
        let (got, said) = chosen(&registry, image, "v0.5.0");
        assert_eq!(got, image, "{said}");
    }
    assert_eq!(
        registry.calls(),
        "",
        "choosing looked at the registry though an image was asked for"
    );
}

#[test]
fn the_action_names_no_image_by_default_and_checks_the_one_it_chose() {
    let action = read("action.yml");
    let input = &action[action
        .find("\n  image:\n")
        .expect("the Action has an image input")..];
    let input = &input[..input.find("\noutputs:").expect("outputs follow the inputs")];
    assert!(
        input.contains("default: ''"),
        "the image input has a default of its own, so the Action cannot tell it was not asked for: {input}"
    );
    // The choice is made before the signature is checked, in the same step, so what was chosen is what is checked.
    let choose = action.find("# choose-the-image: end").unwrap();
    // The command itself, not the comment at the top of the file that names it.
    let verify = action.find("gh attestation verify \"oci://").unwrap();
    let run = action.find("docker run --rm").unwrap();
    assert!(choose < verify && verify < run);
    assert!(choosing().contains(&format!("published={PUBLISHED}\n")));
}

fn tag_the_release(registry: &Registry, tag: &str) -> (i32, String) {
    registry.run(
        &format!("set -e\n{}", tagging()),
        &[
            ("IMAGE", PUBLISHED),
            ("TAG", tag),
            ("SHA", SHA),
            ("GHCR_TOKEN", "not-a-token"),
            ("GHCR_USER", "someone"),
        ],
    )
}

#[test]
fn a_release_gives_its_commits_image_the_versions_tag_and_leaves_latest_alone() {
    let registry = Registry::new();
    stand_in_works(&registry);
    registry.publish(SHA, "sha256:released");
    registry.publish("latest", "sha256:newer-than-the-release");
    let (code, said) = tag_the_release(&registry, "v0.5.0");
    assert_eq!(code, 0, "{said}");
    assert_eq!(
        registry.digest("v0.5.0").as_deref(),
        Some("sha256:released"),
        "{said}"
    );
    assert_eq!(
        registry.digest("latest").as_deref(),
        Some("sha256:newer-than-the-release"),
        "a release moved latest"
    );
    // Run again for the same release, it finds the tag in place and makes nothing.
    let before = registry.calls().matches("imagetools create").count();
    let (code, said) = tag_the_release(&registry, "v0.5.0");
    assert_eq!(code, 0, "{said}");
    assert_eq!(
        registry.calls().matches("imagetools create").count(),
        before
    );
}

#[test]
fn a_versions_tag_that_is_there_is_never_moved() {
    let registry = Registry::new();
    registry.publish(SHA, "sha256:released");
    registry.publish("v0.5.0", "sha256:another-image");
    let (code, said) = tag_the_release(&registry, "v0.5.0");
    assert_ne!(
        code, 0,
        "a version's tag naming another image was passed over: {said}"
    );
    assert!(said.contains("::error"), "{said}");
    assert_eq!(
        registry.digest("v0.5.0").as_deref(),
        Some("sha256:another-image"),
        "a version's tag was moved"
    );
}

#[test]
fn a_release_whose_commit_has_no_image_fails_and_tags_nothing() {
    let registry = Registry::new();
    registry.publish("latest", "sha256:newest");
    let (code, said) = tag_the_release(&registry, "v0.5.0");
    assert_ne!(code, 0, "{said}");
    assert!(said.contains("::error") && said.contains(SHA), "{said}");
    assert_eq!(registry.digest("v0.5.0"), None);
}

#[test]
fn a_tag_that_is_not_three_plain_numbers_gets_no_image_tag() {
    let registry = Registry::new();
    registry.publish(SHA, "sha256:released");
    for tag in ["v0.5.0-rc1", "v1", "v0.5", "vnext"] {
        let (code, said) = tag_the_release(&registry, tag);
        assert_eq!(code, 0, "{tag}: {said}");
        assert_eq!(registry.digest(tag), None, "{tag} got an image tag");
    }
    assert_eq!(
        registry.calls(),
        "",
        "the registry was reached for a tag that gets no image"
    );
}

/// Each image `main` publishes gets the version's tag, the one with Semgrep and Bandit too (ADR-182): the Action used at
/// a release with `tools` runs that release's, and one left out would be run as the newest, with only a warning.
#[test]
fn a_release_tags_every_image_that_main_publishes() {
    let images = |workflow: &str, job: &str, before: &str| -> Vec<String> {
        read(workflow)
            .split(&format!("\n  {job}:\n"))
            .nth(1)
            .unwrap_or_else(|| panic!("{workflow} has a {job} job"))
            .lines()
            .filter_map(|l| l.trim().strip_prefix(before))
            .filter(|l| l.starts_with("ghcr.io/"))
            .map(str::to_owned)
            .collect()
    };
    let published = images(".github/workflows/rust.yml", "publish", "- image: ");
    assert_eq!(published.len(), 2, "the setup: {published:?}");
    let tagged = images(".github/workflows/release.yml", "image", "- ");
    assert_eq!(tagged, published);
}

#[test]
fn only_the_image_job_may_write_packages_and_it_builds_nothing() {
    let workflow = read(".github/workflows/release.yml");
    assert_eq!(
        workflow.matches("packages: write").count(),
        1,
        "more than one job of the release workflow may write packages"
    );
    let job = workflow.split("\n  image:\n").nth(1).unwrap();
    let code: String = job
        .lines()
        .filter(|l| !l.trim_start().starts_with('#'))
        .collect::<Vec<_>>()
        .join("\n");
    for needed in [
        "needs: release",
        "environment: release",
        "if: github.event_name == 'push'",
        "packages: write",
        "contents: read",
    ] {
        assert!(code.contains(needed), "the image job lacks `{needed}`");
    }
    for never in [
        "docker build ",
        "docker push",
        ":latest",
        "id-token",
        "contents: write",
    ] {
        assert!(!code.contains(never), "the image job has `{never}`");
    }
    // The token reaches the script through the environment, never as its text (backlog 0318).
    let script = tagging();
    assert!(
        !script.contains("${{"),
        "the script has an expression in its text"
    );
    assert!(Path::new(&repo().join("action.yml")).exists());
}
