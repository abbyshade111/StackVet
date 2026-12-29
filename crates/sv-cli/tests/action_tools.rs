//! The GitHub Action's `tools` input (backlog 1015; ADR-182; ADR-081, Later, 29 December 2026): off unless asked for;
//! asked for, it runs the image that carries Semgrep and Bandit, checked against its signature like the other, with
//! Semgrep's rules downloaded by the runner beforehand and given to a container that still has no network.
//!
//! The Action's own scripts are run here as they are written in `action.yml`, with stand-ins for `curl`, `docker`, and
//! `gh` that write down what they were asked. That the real ones do it is the image job's trial in `rust.yml`.
#![cfg(unix)]

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::process::Command;

const TOOLS_IMAGE: &str = "ghcr.io/abbyshade111/stackvet-sv-tools";

fn read(path: &str) -> String {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    std::fs::read_to_string(root.join(path)).unwrap_or_else(|e| panic!("{path}: {e}"))
}

/// One step of the Action, from its name to the next step's.
fn step(name: &str) -> String {
    let action = read("action.yml");
    let start = action
        .find(&format!("    - name: {name}\n"))
        .unwrap_or_else(|| panic!("the Action has a step {name:?}"));
    let rest = &action[start..];
    let end = rest[1..]
        .find("\n    - name: ")
        .map_or(rest.len(), |i| i + 1);
    rest[..end].to_owned()
}

/// The script of a step: the lines under its `run: |`.
fn script(name: &str) -> String {
    let step = step(name);
    let lines: Vec<&str> = step
        .lines()
        .skip_while(|l| l.trim() != "run: |")
        .skip(1)
        .collect();
    assert!(lines.len() > 5, "the setup: {name:?} has a script");
    let script = lines.join("\n");
    assert!(
        !script.contains("${{"),
        "{name:?} has an expression in its script's text"
    );
    script
}

/// A folder with stand-ins first on `PATH`, each writing down what it was asked, one line a call.
struct Runner {
    dir: sv_frameworks::scratch::Scratch,
}

impl Runner {
    fn new(name: &str) -> Self {
        let dir = sv_frameworks::scratch::Scratch::new(format!(
            "sv-action-tools-{name}-{}",
            std::process::id()
        ));
        std::fs::create_dir(dir.path().join("bin")).unwrap();
        std::fs::create_dir(dir.path().join("temp")).unwrap();
        // Downloads anything but an address holding what `refuse` says, after writing part of it either way.
        let curl = r#"#!/bin/sh
here=$(dirname "$0")/..
echo "$*" >> "$here/curl"
out=
while [ $# -gt 0 ]; do case "$1" in -o) out=$2; shift ;; https://*) url=$1 ;; esac; shift; done
echo "rules from $url" > "$out"
[ ! -f "$here/refuse" ] || case "$url" in *"$(cat "$here/refuse")"*) exit 22 ;; esac
"#;
        let docker = r#"#!/bin/sh
echo "$*" >> "$(dirname "$0")/../docker"
case "$*" in
  "inspect "*) for last; do :; done; echo "${last%%:*}@sha256:pulled" ;;
  *"report --help"*) echo "  --no-tools   leaves the outside tools out" ;;
esac
"#;
        let gh = r#"#!/bin/sh
here=$(dirname "$0")/..
echo "$*" >> "$here/gh"
[ ! -f "$here/unsigned" ]
"#;
        for (name, text) in [("curl", curl), ("docker", docker), ("gh", gh)] {
            sv_check::test_support::executable(&dir.path().join("bin").join(name), text);
        }
        Runner { dir }
    }

    fn set(&self, file: &str, text: &str) {
        std::fs::write(self.dir.path().join(file), text).unwrap();
    }

    fn asked(&self, program: &str) -> String {
        std::fs::read_to_string(self.dir.path().join(program)).unwrap_or_default()
    }

    /// Runs a step's script as GitHub's `shell: bash` does: its exit status, what it printed, and its outputs.
    fn run(&self, step: &str, env: &[(&str, &str)]) -> (i32, String, BTreeMap<String, String>) {
        let at = self.dir.path();
        std::fs::write(at.join("output"), "").unwrap();
        let out = Command::new("bash")
            .args([
                "--noprofile",
                "--norc",
                "-eo",
                "pipefail",
                "-c",
                &script(step),
            ])
            .env(
                "PATH",
                format!(
                    "{}:{}",
                    at.join("bin").display(),
                    std::env::var("PATH").unwrap_or_default()
                ),
            )
            .env("RUNNER_TEMP", at.join("temp"))
            .env("GITHUB_OUTPUT", at.join("output"))
            .env("GITHUB_WORKSPACE", "/work")
            .env("GITHUB_RUN_ATTEMPT", "1")
            .envs(env.iter().copied())
            .current_dir(at)
            .output()
            .expect("bash runs");
        let said = format!(
            "{}{}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        );
        let outputs = std::fs::read_to_string(at.join("output"))
            .unwrap()
            .lines()
            .filter_map(|l| l.split_once('='))
            .map(|(k, v)| (k.to_owned(), v.to_owned()))
            .collect();
        (out.status.code().unwrap_or(-1), said, outputs)
    }

    /// The `docker run` that ran the report, once the report's step has been run.
    fn report(&self, tools: &str) -> String {
        let (code, said, _) = self.run(
            "Run sv report",
            &[
                ("APP", "/work/app"),
                ("REF", "an-image"),
                ("FAIL_ON", ""),
                ("OSCAL", "false"),
                ("TOOLS", tools),
                ("RULES", if tools == "true" { "/the/rules" } else { "" }),
            ],
        );
        assert_eq!(code, 0, "{said}");
        let asked = self.asked("docker");
        let runs: Vec<&str> = asked
            .lines()
            .filter(|l| l.contains("report /work/app"))
            .collect();
        assert_eq!(runs.len(), 1, "the setup: one report was run: {asked}");
        runs[0].to_owned()
    }
}

/// What `data/adapters.json` says Semgrep's rules are saved as, and the address of each.
fn semgreps_files() -> BTreeMap<String, String> {
    let adapters: serde_json::Value = serde_json::from_str(&read("data/adapters.json")).unwrap();
    let with: Vec<&serde_json::Value> = adapters["adapters"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|a| a.get("rules_files"))
        .collect();
    assert_eq!(with.len(), 1, "the setup: one tool reads rules from files");
    let fetch = with[0]["fetch"].as_str().unwrap();
    let files: BTreeMap<String, String> = with[0]["files"]
        .as_object()
        .unwrap()
        .iter()
        .map(|(pack, file)| (file.as_str().unwrap().to_owned(), format!("{fetch}{pack}")))
        .collect();
    assert_eq!(files.len(), 3, "the setup: {files:?}");
    files
}

#[test]
fn the_tools_are_off_unless_asked_for() {
    let action = read("action.yml");
    let input = &action[action.find("\n  tools:\n").expect("a tools input")..];
    let input = &input[..input.find("\n  image:\n").expect("the next input")];
    assert!(input.contains("default: 'false'"), "{input}");
    assert!(
        step("Download Semgrep's rules").contains("\n      if: inputs.tools == 'true'\n"),
        "the rules are downloaded without being asked for"
    );
    let command = Runner::new("off").report("false");
    assert!(command.ends_with(" --no-tools"), "{command}");
    assert!(!command.contains("semgrep"), "{command}");
}

#[test]
fn asked_for_they_run_with_the_rules_read_only_and_still_no_network() {
    let command = Runner::new("on").report("true");
    for needed in [
        "--network none",
        "-v /work:/work:ro",
        "-v /the/rules:/semgrep-rules:ro",
        "-e SV_SEMGREP_RULES=/semgrep-rules",
    ] {
        assert!(command.contains(needed), "no `{needed}`: {command}");
    }
    assert!(!command.contains("--no-tools"), "{command}");
}

#[test]
fn the_rules_are_the_files_sv_reads_from_where_it_says_they_are() {
    let runner = Runner::new("rules");
    let (code, said, outputs) = runner.run("Download Semgrep's rules", &[]);
    assert_eq!(code, 0, "{said}");
    assert!(!said.contains("::warning"), "{said}");
    let folder = PathBuf::from(&outputs["dir"]);
    // Made new for the run, in the runner's own temporary folder and not the repository.
    assert!(folder.starts_with(runner.dir.path().join("temp")));
    let got: BTreeMap<String, String> = std::fs::read_dir(&folder)
        .unwrap()
        .map(|e| {
            let e = e.unwrap();
            let text = std::fs::read_to_string(e.path()).unwrap();
            let from = text.trim().strip_prefix("rules from ").unwrap().to_owned();
            (e.file_name().into_string().unwrap(), from)
        })
        .collect();
    assert_eq!(got, semgreps_files());
    for call in runner.asked("curl").lines() {
        // `-q` first, so no settings file of curl's is read; https only, a redirect's address too.
        assert!(call.starts_with("-q --fail "), "{call}");
        assert!(
            call.contains("--proto =https --proto-redir =https"),
            "{call}"
        );
    }
}

/// Part of a file under the file's own name would be taken by `sv` for the rules.
#[test]
fn a_file_that_did_not_arrive_whole_is_not_there_and_is_said() {
    let runner = Runner::new("cut");
    runner.set("refuse", "p/default");
    let (code, said, outputs) = runner.run("Download Semgrep's rules", &[]);
    // The report says Semgrep did not run; the rest of it is still worth having.
    assert_eq!(code, 0, "{said}");
    assert!(
        said.contains("::warning") && said.contains("missing: p-default.yml)"),
        "{said}"
    );
    let mut left: Vec<String> = std::fs::read_dir(&outputs["dir"])
        .unwrap()
        .map(|e| e.unwrap().file_name().into_string().unwrap())
        .collect();
    left.sort();
    assert_eq!(left, ["p-ai-best-practices.yml", "p-security-audit.yml"]);
}

#[test]
fn the_rules_are_downloaded_before_sv_reads_the_app() {
    let action = read("action.yml");
    let at = |name: &str| action.find(&format!("    - name: {name}\n")).unwrap();
    assert!(at("Check the image's signature") < at("Download Semgrep's rules"));
    assert!(at("Download Semgrep's rules") < at("Run sv report"));
}

fn choose(runner: &Runner, image: &str, at: &str, tools: &str) -> (i32, String, Option<String>) {
    let env = [("IMAGE", image), ("ACTION_REF", at), ("TOOLS", tools)];
    let (code, said, outputs) = runner.run("Check the image's signature", &env);
    (code, said, outputs.get("ref").cloned())
}

#[test]
fn the_image_with_the_tools_is_run_only_when_asked_for_and_once_its_signature_is_checked() {
    let runner = Runner::new("chosen");
    for (at, tag) in [("main", "latest"), ("v0.5.0", "v0.5.0")] {
        let (code, said, image) = choose(&runner, "", at, "true");
        assert_eq!(code, 0, "{said}");
        assert_eq!(
            image.as_deref(),
            Some(&*format!("{TOOLS_IMAGE}@sha256:pulled"))
        );
        let pulled = runner.asked("docker");
        assert!(
            pulled.contains(&format!("pull --quiet {TOOLS_IMAGE}:{tag}\n")),
            "{pulled}"
        );
    }
    let checks = runner.asked("gh");
    assert_eq!(checks.lines().count(), 2, "{checks}");
    for check in checks.lines() {
        assert_eq!(
            check,
            format!(
                "attestation verify oci://{TOOLS_IMAGE}@sha256:pulled --repo abbyshade111/StackVet \
                 --signer-workflow abbyshade111/StackVet/.github/workflows/rust.yml --source-ref refs/heads/main"
            )
        );
    }
    let (_, _, image) = choose(&runner, "", "main", "false");
    assert_eq!(
        image.as_deref(),
        Some("ghcr.io/abbyshade111/stackvet-sv@sha256:pulled")
    );
}

/// An image under the published name that this repository's workflow did not sign, however it is asked for.
#[test]
fn an_unsigned_image_under_the_tools_images_name_is_refused() {
    let runner = Runner::new("unsigned");
    runner.set("unsigned", "");
    for image in [
        String::new(),
        TOOLS_IMAGE.to_owned(),
        format!("{TOOLS_IMAGE}:latest"),
        format!("{TOOLS_IMAGE}@sha256:abc"),
    ] {
        let before = runner.asked("gh").lines().count();
        let (code, said, chosen) = choose(&runner, &image, "main", "true");
        assert_eq!(
            runner.asked("gh").lines().count(),
            before + 1,
            "{image:?} was not checked: {said}"
        );
        assert_ne!(code, 0, "{image:?}: {said}");
        assert_eq!(chosen, None, "{image:?}");
    }
}

#[test]
fn anything_but_true_or_false_is_refused() {
    let runner = Runner::new("neither");
    for tools in ["yes", "True", "", "true "] {
        let (code, said, image) = choose(&runner, "", "main", tools);
        assert_eq!((code, image), (3, None), "{tools:?}: {said}");
        assert!(said.contains("tools is true or false"), "{said}");
    }
    assert_eq!(runner.asked("docker"), "", "an image was fetched first");
}
