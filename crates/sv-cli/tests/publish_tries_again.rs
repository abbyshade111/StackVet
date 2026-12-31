//! A request GitHub's registry refuses is asked again before the publish of the image fails (backlog 1069; ADR-080,
//! Later, 31 December 2026). Now and then the registry says "not found" of a tag pushed two seconds before, "blob
//! unknown" at the end of a push, or 400 to a signature, and `main` went red with every test passing.
//!
//! The scripts are run as they are written in `rust.yml`, with a stand-in `docker` that keeps tags in a folder and
//! refuses the calls it is told to. `jq` is the real one, since its exit status is part of what is tested. The
//! signing is an action, which cannot run here, so its steps are held by reading them.
#![cfg(unix)]

use std::path::PathBuf;
use std::process::Command;

use sv_check::test_support::{Scratch, executable, scratch};

const IMAGE: &str = "ghcr.io/abbyshade111/stackvet-sv";
const SHA: &str = "0123456789abcdef0123456789abcdef01234567";
const OLDER: &str = "89abcdef0123456789abcdef0123456789abcdef";
const REFUSED_ALWAYS: &str = "1-99";
const EVERY_WAIT: &str = "5\n15\n30\n60\n";

const AGAIN: &str = "Write down how a refused request is tried again";
const PUBLISH: &str = "Publish them, as one image for both platforms";
const CHECK: &str = "Check that the image and each platform's image it names are signed";
const LATEST: &str = "Point latest at the newest image published from main";

fn publish_job() -> String {
    let text = std::fs::read_to_string(
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../.github/workflows/rust.yml"),
    )
    .unwrap();
    let start = text
        .find("\n  publish:\n")
        .expect("the setup: the publish job");
    text[start..].to_owned()
}

/// Each step of the job, from its `- name:` line to the next one's.
fn steps() -> Vec<String> {
    let steps: Vec<String> = publish_job()
        .split("\n      - name: ")
        .skip(1)
        .map(str::to_owned)
        .collect();
    assert!(steps.len() > 8, "the setup: the job's steps were found");
    steps
}

/// The script of the step named `name`, with GitHub's own `${{ … }}` filled in as a run would.
fn script_of(name: &str) -> String {
    let step = steps()
        .into_iter()
        .find(|s| s.lines().next() == Some(name))
        .unwrap_or_else(|| panic!("the setup: no step named {name:?}"));
    let script: Vec<&str> = step
        .lines()
        .skip_while(|l| l.trim() != "run: |")
        .skip(1)
        .take_while(|l| l.trim().is_empty() || l.starts_with("          "))
        .map(|l| l.get(10..).unwrap_or(""))
        .collect();
    let script = script
        .join("\n")
        .replace("${{ github.sha }}", SHA)
        .replace("${{ steps.publish.outputs.digest }}", "sha256:both");
    assert!(
        script.lines().count() > 5 && !script.contains("${{"),
        "the setup: the script was found whole and filled in: {script}"
    );
    script
}

struct Registry {
    dir: Scratch,
}

/// What a script came to: whether it passed, what it printed, the outputs it set, and how long it would have waited.
struct Ran {
    passed: bool,
    said: String,
    outputs: String,
    waits: String,
}

impl Registry {
    fn new() -> Self {
        let dir = scratch("sv-publish-again");
        for folder in ["bin", "tags", "temp"] {
            std::fs::create_dir(dir.path().join(folder)).unwrap();
        }
        // `REFUSE_push=2-3` refuses the second and third push, and `REFUSE_answer` gives an answer that names no
        // image. A tag's file holds the name of the image it is at.
        let docker = r#"#!/bin/bash
here=$(cd "$(dirname "$0")/.." && pwd)
file() { printf '%s/tags/%s' "$here" "$(printf '%s' "$1" | tr '/:' '__')"; }
refused() {
  echo x >> "$here/asked-$1"
  n=$(wc -l < "$here/asked-$1")
  eval "range=\$REFUSE_$1"
  [ -n "$range" ] && [ "$n" -ge "${range%-*}" ] && [ "$n" -le "${range#*-}" ]
}
case "$1 $2 $3" in
  "login "*) cat > /dev/null ;;
  "push "*)
    refused push && { echo "error from registry: blob unknown to registry" >&2; exit 1; }
    printf '%s' "${2##*-}" > "$(file "$2")" ;;
  "buildx imagetools create")
    refused create && { echo "ERROR: $6: not found" >&2; exit 1; }
    [ -f "$(file "$6")" ] || { echo "ERROR: $6: not found" >&2; exit 1; }
    if [ -n "$7" ]; then printf both > "$(file "$5")"
    elif [ -z "$LATEST_STAYS" ]; then cp "$(file "$6")" "$(file "$5")"; fi ;;
  "buildx imagetools inspect")
    refused inspect && { echo "ERROR: $4: not found" >&2; exit 1; }
    [ -f "$(file "$4")" ] || { echo "ERROR: $4: not found" >&2; exit 1; }
    refused answer && { echo '{"manifests":[]}'; exit 0; }
    at=$(cat "$(file "$4")")
    case "$4" in *:latest) refused stale && at=before ;; esac
    printf '{"digest":"sha256:%s","manifests":[' "$at"
    printf '{"digest":"sha256:amd64-inside","platform":{"os":"linux","architecture":"amd64"}},'
    printf '{"digest":"sha256:arm64","platform":{"os":"linux","architecture":"arm64"}},'
    printf '{"digest":"sha256:record","platform":{"os":"unknown","architecture":"unknown"}}]}\n' ;;
  *) echo "stand-in docker: not expected: $*" >&2; exit 64 ;;
esac
"#;
        let sleep = "#!/bin/sh\necho \"$1\" >> \"$(dirname \"$0\")/../waits\"\n";
        let gh = "#!/bin/sh\necho \"$3\" >> \"$(dirname \"$0\")/../verified\"\n";
        let git = format!(
            "#!/bin/sh\ncase \"$1\" in fetch) ;; rev-list) printf '%s\\n' {SHA} {OLDER} ;; *) exit 64 ;; esac\n"
        );
        for (name, text) in [
            ("docker", docker),
            ("sleep", sleep),
            ("gh", gh),
            ("git", git.as_str()),
        ] {
            executable(&dir.path().join("bin").join(name), text);
        }
        let registry = Registry { dir };
        let written = registry.run(AGAIN, &[]);
        assert!(
            written.passed && registry.dir.path().join("temp/again.sh").is_file(),
            "the setup: the file the steps read was written: {}",
            written.said
        );
        registry
    }

    /// A registry that already has this commit's images, as the later steps find it.
    fn published() -> Self {
        let registry = Self::new();
        registry.tag(SHA, "both");
        registry
    }

    fn tag_file(&self, tag: &str) -> PathBuf {
        let name = format!("{IMAGE}:{tag}").replace(['/', ':'], "_");
        self.dir.path().join("tags").join(name)
    }

    fn tag(&self, tag: &str, at: &str) {
        std::fs::write(self.tag_file(tag), at).unwrap();
    }

    fn read(&self, name: &str) -> String {
        std::fs::read_to_string(self.dir.path().join(name)).unwrap_or_default()
    }

    /// Runs one step as GitHub does, `bash -e` on a file holding its script.
    fn run(&self, step: &str, env: &[(&str, &str)]) -> Ran {
        let dir = self.dir.path();
        let script = dir.join("step.sh");
        std::fs::write(&script, script_of(step)).unwrap();
        let path = format!(
            "{}:{}",
            dir.join("bin").display(),
            std::env::var("PATH").unwrap_or_default()
        );
        let out = Command::new("bash")
            .arg("-e")
            .arg(&script)
            .env("PATH", path)
            .env("RUNNER_TEMP", dir.join("temp"))
            .env("GITHUB_OUTPUT", dir.join("outputs"))
            .env("IMAGE", IMAGE)
            .env("GHCR_TOKEN", "none")
            .env("GHCR_USER", "nobody")
            .envs(env.iter().copied())
            .current_dir(dir)
            .output()
            .expect("the setup: bash runs");
        Ran {
            passed: out.status.success(),
            said: format!(
                "{}{}",
                String::from_utf8_lossy(&out.stdout),
                String::from_utf8_lossy(&out.stderr)
            ),
            outputs: self.read("outputs"),
            waits: self.read("waits"),
        }
    }
}

const OUTPUTS: &str =
    "digest=sha256:both\namd64=sha256:amd64-inside\narm64=sha256:arm64\namd64_tag=sha256:amd64\n";

#[test]
fn with_nothing_refused_it_publishes_and_never_waits() {
    let jq = Command::new("jq").arg("--version").output();
    assert!(
        jq.is_ok_and(|o| o.status.success()),
        "the setup: these tests run the workflow's scripts, which need `jq`"
    );
    let ran = Registry::new().run(PUBLISH, &[]);
    assert!(ran.passed, "{}", ran.said);
    assert_eq!(ran.outputs, OUTPUTS);
    assert_eq!(ran.waits, "");
}

#[test]
fn a_request_refused_now_and_then_is_asked_again_and_the_same_is_published() {
    // The first push, the second one, the joining, and each of the five answers read back, each refused twice.
    let mut cases = vec![
        ("REFUSE_push", "1-2".to_owned()),
        ("REFUSE_push", "2-3".to_owned()),
        ("REFUSE_create", "1-2".to_owned()),
    ];
    for n in 1..=5 {
        cases.push(("REFUSE_inspect", format!("{n}-{}", n + 1)));
    }
    for (what, which) in cases {
        let ran = Registry::new().run(PUBLISH, &[(what, &which)]);
        assert!(ran.passed, "{what} {which}: {}", ran.said);
        assert_eq!(ran.outputs, OUTPUTS, "{what} {which}");
        assert_eq!(ran.waits, "5\n15\n", "{what} {which}");
        assert!(
            ran.said
                .contains("::warning::refused, so asked again in 5 seconds"),
            "{what} {which}: the run does not say it asked again: {}",
            ran.said
        );
    }
}

#[test]
fn a_request_refused_every_time_still_fails_the_publish() {
    for what in ["REFUSE_push", "REFUSE_create", "REFUSE_inspect"] {
        let ran = Registry::new().run(PUBLISH, &[(what, REFUSED_ALWAYS)]);
        assert!(
            !ran.passed,
            "{what}: refused every time, and passed: {}",
            ran.said
        );
        assert_eq!(ran.outputs, "", "{what}: an output was set");
        assert_eq!(ran.waits, EVERY_WAIT, "{what}");
        assert!(ran.said.contains("::error::refused five times"), "{what}");
    }
    // Refused from the second, third, fourth, or fifth answer on: no later read lets it through either.
    for from in 2..=5 {
        let which = format!("{from}-99");
        let ran = Registry::new().run(PUBLISH, &[("REFUSE_inspect", &which)]);
        assert!(!ran.passed, "inspect {which}: {}", ran.said);
        assert!(
            ran.outputs
                .lines()
                .all(|l| l.split_once('=').is_some_and(|(_, v)| !v.is_empty())),
            "inspect {which}: an empty output: {}",
            ran.outputs
        );
    }
}

#[test]
fn an_answer_that_names_no_image_is_never_taken_for_one() {
    for from in 1..=5 {
        let which = format!("{from}-99");
        let ran = Registry::new().run(PUBLISH, &[("REFUSE_answer", &which)]);
        assert!(!ran.passed, "publish, answer {which}: {}", ran.said);
        assert!(
            !ran.outputs.contains("null") && !ran.outputs.contains("=\n"),
            "publish, answer {which}: {}",
            ran.outputs
        );
        // The last answer says which platforms the image names: one that names neither fails there and then.
        let waited = if from < 5 { EVERY_WAIT } else { "" };
        assert_eq!(ran.waits, waited, "publish, answer {which}");
    }
    for step in [CHECK, LATEST] {
        let registry = Registry::published();
        registry.tag("latest", "older");
        let ran = registry.run(step, &[("REFUSE_answer", REFUSED_ALWAYS)]);
        assert!(!ran.passed, "{step}: {}", ran.said);
    }
}

#[test]
fn the_check_of_the_signatures_covers_each_platform_or_fails() {
    let all = format!(
        "oci://{IMAGE}@sha256:both\noci://{IMAGE}@sha256:amd64-inside\noci://{IMAGE}@sha256:arm64\n"
    );
    for refused in ["", "1-2"] {
        let registry = Registry::published();
        let ran = registry.run(CHECK, &[("REFUSE_inspect", refused)]);
        assert!(ran.passed, "{refused:?}: {}", ran.said);
        assert_eq!(registry.read("verified"), all, "{refused:?}");
    }
    let registry = Registry::published();
    let ran = registry.run(CHECK, &[("REFUSE_inspect", REFUSED_ALWAYS)]);
    assert!(
        !ran.passed,
        "the platforms could not be read, and the check passed: {}",
        ran.said
    );
}

#[test]
fn latest_names_this_runs_image_though_the_registry_is_behind() {
    // Nothing refused; the first reads refused, which once left `latest` on the older image; the move refused; and
    // the old answer still given for `latest` after the move.
    for env in [
        ("REFUSE_inspect", ""),
        ("REFUSE_inspect", "1-2"),
        ("REFUSE_create", "1-2"),
        ("REFUSE_stale", "1-2"),
    ] {
        let registry = Registry::published();
        registry.tag(OLDER, "older");
        registry.tag("latest", "older");
        let ran = registry.run(LATEST, &[env]);
        assert!(ran.passed, "{env:?}: {}", ran.said);
        assert_eq!(
            std::fs::read_to_string(registry.tag_file("latest")).unwrap(),
            "both",
            "{env:?}: {}",
            ran.said
        );
        assert!(
            ran.said.contains(&format!("latest is the image of {SHA}")),
            "{env:?}"
        );
    }
}

#[test]
fn latest_that_cannot_be_moved_or_read_back_fails() {
    for env in [
        ("REFUSE_create", REFUSED_ALWAYS),
        ("REFUSE_inspect", REFUSED_ALWAYS),
        ("REFUSE_stale", REFUSED_ALWAYS),
        ("LATEST_STAYS", "1"),
    ] {
        let registry = Registry::published();
        registry.tag("latest", "older");
        let ran = registry.run(LATEST, &[env]);
        assert!(!ran.passed, "{env:?}: {}", ran.said);
        assert!(!ran.said.contains("latest is the image of"), "{env:?}");
    }
}

#[test]
fn each_signature_is_tried_three_times_and_only_the_last_refusal_is_final() {
    let steps = steps();
    let signs: Vec<&String> = steps
        .iter()
        .filter(|s| s.contains("uses: actions/attest@"))
        .collect();
    let of = |s: &str, key: &str| {
        s.lines()
            .find_map(|l| l.trim().strip_prefix(key).map(|v| v.trim().to_owned()))
    };
    let mut seen = 0;
    for digest in ["digest", "amd64", "arm64", "amd64_tag"] {
        let subject = format!("${{{{ steps.publish.outputs.{digest} }}}}");
        let tries: Vec<&&String> = signs
            .iter()
            .filter(|s| of(s, "subject-digest:").as_deref() == Some(&subject))
            .collect();
        assert_eq!(
            tries.len(),
            3,
            "{digest} is not signed three times when refused"
        );
        seen += tries.len();
        for (n, step) in tries.iter().enumerate() {
            assert_eq!(
                of(step, "push-to-registry:").as_deref(),
                Some("true"),
                "{digest}"
            );
            assert_eq!(
                of(step, "subject-name:").as_deref(),
                Some("${{ env.IMAGE }}"),
                "{digest}"
            );
            // The last one's refusal ends the publish; an earlier one's is let go on, to the next try.
            assert_eq!(
                of(step, "continue-on-error:").as_deref(),
                (n < 2).then_some("true"),
                "{digest}, try {}",
                n + 1
            );
            if n > 0 {
                let before = of(tries[n - 1], "id:").expect("a try that can be refused has an id");
                let refused = format!("steps.{before}.outcome == 'failure'");
                assert_eq!(
                    of(step, "if:"),
                    Some(refused.clone()),
                    "{digest}, try {}",
                    n + 1
                );
                // A wait stands between the two, and runs when this one was refused.
                let at = |x: &String| steps.iter().position(|s| s == x).unwrap();
                assert!(
                    steps[at(tries[n - 1])..at(step)]
                        .iter()
                        .any(|s| s.contains("run: sleep ") && s.contains(&refused)),
                    "{digest}: try {} comes with no wait",
                    n + 1
                );
            }
        }
    }
    assert_eq!(seen, signs.len(), "a signing step this test does not know");
    // All of it before the check, and before `latest` moves.
    let at = |name: &str| steps.iter().position(|s| s.starts_with(name)).unwrap();
    let last = steps
        .iter()
        .rposition(|s| s.contains("uses: actions/attest@"))
        .unwrap();
    assert!(last < at(CHECK) && at(CHECK) < at(LATEST));
}
