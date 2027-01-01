//! The script `docs/PIPELINES.md` gives for a pipeline that is not GitHub's, run with the real `sv` and with ones made to
//! fail (backlog 1000).
#![cfg(unix)]

use serde_json::Value;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use sv_frameworks::scratch::Scratch;

struct Place {
    root: Scratch,
    /// The folder of the `sv` the script finds.
    sv: PathBuf,
}

impl Place {
    fn new(label: &str) -> Self {
        let root = Scratch::unmade(format!("sv-pipeline-{label}-{}", std::process::id()));
        std::fs::remove_dir_all(&root).ok();
        for folder in ["app", "tmp"] {
            std::fs::create_dir_all(root.join(folder)).unwrap();
        }
        std::fs::write(root.join("app/app.py"), "print('hello')\n").unwrap();
        let manifest =
            "manifest-version = 1\n[app]\nname = \"Example\"\n[data]\ncategories = [\"contact\"]\n";
        std::fs::write(root.join("app/stackvet.toml"), manifest).unwrap();
        let sv = Path::new(env!("CARGO_BIN_EXE_sv"))
            .parent()
            .unwrap()
            .to_path_buf();
        Self { root, sv }
    }

    /// The same, with an `sv` that does only what `script` says.
    fn with_sv(label: &str, script: &str) -> Self {
        let mut place = Self::new(label);
        place.sv = place.root.join("bin");
        std::fs::create_dir_all(&place.sv).unwrap();
        let text = format!("#!/bin/sh\n{script}\n");
        sv_check::test_support::executable(&place.sv.join("sv"), &text);
        place
    }

    fn run(&self, out: &str, set: &[(&str, &str)]) -> Output {
        let script = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/pipelines/stackvet.sh");
        let path = format!("{}:/usr/bin:/bin", self.sv.display());
        Command::new("sh")
            .arg(script)
            .args(["app", out])
            .current_dir(&self.root)
            .env_clear()
            .env("PATH", path)
            // As a runner's user often has it: a home folder that is not there.
            .env("HOME", "/nowhere")
            .env("TMPDIR", self.root.join("tmp"))
            .envs(set.iter().copied())
            .output()
            .unwrap()
    }

    fn json(&self, file: &str) -> Value {
        serde_json::from_slice(&std::fs::read(self.root.join(file)).unwrap()).unwrap()
    }
}

fn said(out: &Output) -> String {
    String::from_utf8_lossy(&out.stderr).into_owned()
}

fn files(dir: &Path) -> Vec<PathBuf> {
    let mut all: Vec<PathBuf> = std::fs::read_dir(dir)
        .unwrap()
        .map(|e| e.unwrap().path())
        .collect();
    all.sort();
    all
}

#[test]
fn it_keeps_the_results_outside_the_app_and_says_what_changed_since_the_last() {
    let place = Place::new("whole");
    let before = files(&place.root.join("app"));
    let first = place.run("first", &[]);
    assert!(
        matches!(first.status.code(), Some(0 | 2)),
        "{}",
        said(&first)
    );
    let kept = std::fs::read_to_string(place.root.join("first/exit-status")).unwrap();
    assert_eq!(kept.trim(), first.status.code().unwrap().to_string());
    assert_eq!(
        place.json("first/report/report.json")["app_name"],
        "Example"
    );
    assert!(place.json("first/stackvet-oscal.json")["assessment-results"].is_object());
    let lists = std::fs::read_to_string(place.root.join("first/weakness-lists.md")).unwrap();
    assert!(lists.starts_with("# Weakness lists: Example\n"), "{lists}");
    assert!(
        !place.root.join("first/what-changed.json").exists(),
        "nothing to compare with"
    );
    assert_eq!(
        files(&place.root.join("app")),
        before,
        "something was written in the app"
    );
    assert!(
        files(&place.root.join("tmp")).is_empty(),
        "its home folder was left behind"
    );

    let toml = place.root.join("app/stackvet.toml");
    let text = std::fs::read_to_string(&toml).unwrap();
    std::fs::write(
        &toml,
        text.replace("\"contact\"", "\"contact\", \"health\""),
    )
    .unwrap();
    let second = place.run("second", &[("STACKVET_PREVIOUS", "first/report")]);
    assert!(
        matches!(second.status.code(), Some(0 | 2)),
        "{}",
        said(&second)
    );
    let changed = place.json("second/what-changed.json");
    assert_eq!(
        changed["what_the_app_is"]["data_categories"]["new"],
        serde_json::json!(["health"])
    );
    // As the page says: the earlier report's key went with its run.
    assert_eq!(changed["older"]["sv_can_show_it_wrote_it"], false);

    // An earlier report that cannot be read leaves no file that could be taken for an answer.
    let third = place.run("third", &[("STACKVET_PREVIOUS", "not-there")]);
    assert_eq!(third.status.code(), second.status.code());
    assert!(said(&third).contains("is not known"), "{}", said(&third));
    let names: Vec<_> = files(&place.root.join("third"));
    assert!(
        !names
            .iter()
            .any(|f| f.ends_with("what-changed.json") || f.ends_with("part")),
        "{names:?}"
    );
}

#[test]
fn a_finding_fails_it_only_when_asked() {
    let place = Place::new("fail-on");
    let asked = place.run("asked", &[("STACKVET_FAIL_ON", "attention")]);
    assert_eq!(asked.status.code(), Some(1), "{}", said(&asked));
    assert!(
        place.root.join("asked/report/report.json").is_file(),
        "1 is a result"
    );
}

#[test]
fn a_folder_that_would_mislead_a_later_run_is_refused() {
    let place = Place::with_sv("refused", "touch \"$TMPDIR/ran\"");
    std::fs::create_dir_all(place.root.join("used")).unwrap();
    std::fs::write(place.root.join("used/exit-status"), "0\n").unwrap();
    std::fs::create_dir_all(place.root.join("app/static")).unwrap();
    std::os::unix::fs::symlink(place.root.join("app"), place.root.join("link")).unwrap();
    std::os::unix::fs::symlink(place.root.join("app/static"), place.root.join("into")).unwrap();
    let before = files(&place.root.join("app"));
    for (out, why) in [
        ("app/kept", "is inside the app"),
        ("link/kept", "is inside the app"),
        ("into", "is inside the app"),
        ("used", "is not empty"),
        ("not/there", "is not there"),
    ] {
        let run = place.run(out, &[]);
        assert_eq!(run.status.code(), Some(3), "{out}");
        assert!(said(&run).contains(why), "{out}: {}", said(&run));
    }
    let after = files(&place.root.join("app"));
    assert_eq!(after, before, "a folder was made in the app");
    std::fs::remove_file(place.root.join("app/stackvet.toml")).unwrap();
    let run = place.run("new", &[]);
    assert!(
        said(&run).contains("there is no stackvet.toml"),
        "{}",
        said(&run)
    );
    assert!(
        !place.root.join("tmp/ran").exists(),
        "sv was run all the same"
    );
}

/// ADR-169: an `sv` that failed, or was not there, must not read as one that found nothing.
#[test]
fn a_run_with_no_result_is_a_failure_whatever_sv_ended_with() {
    for (label, script) in [
        ("no-report", "exit 0"),
        ("failed", "exit 3"),
        ("crashed", "exit 101"),
        ("killed", "kill -9 $$"),
    ] {
        let run = Place::with_sv(label, script).run("kept", &[]);
        assert_eq!(run.status.code(), Some(3), "{label}: {}", said(&run));
    }
    let mut none = Place::new("none");
    none.sv = none.root.join("no-such-folder");
    assert_eq!(none.run("kept", &[]).status.code(), Some(3));
}

#[test]
fn what_is_set_reaches_sv_and_a_checkout_without_its_history_is_said() {
    let place = Place::with_sv("passed", "echo \"$@\" > \"$TMPDIR/args\"; exit 3");
    let args = |set: &[(&str, &str)], out: &str| {
        let run = place.run(out, set);
        (
            std::fs::read_to_string(place.root.join("tmp/args")).unwrap(),
            said(&run),
        )
    };
    let (plain, warned) = args(&[], "a");
    assert!(
        plain.contains("--no-tools") && !plain.contains("--advisories"),
        "{plain}"
    );
    assert!(!warned.contains("latest commits"), "{warned}");
    let (all, _) = args(
        &[
            ("STACKVET_TOOLS", "1"),
            ("STACKVET_ADVISORIES", "/osv data"),
        ],
        "b",
    );
    assert!(
        !all.contains("--no-tools") && all.contains("--advisories /osv data"),
        "{all}"
    );

    let git = |dir: &Path, args: &[&str]| {
        let run = Command::new("git")
            .args([
                "-c",
                "user.name=t",
                "-c",
                "user.email=t@example.com",
                "-c",
                "commit.gpgsign=false",
            ])
            .args(args)
            .current_dir(dir)
            .output()
            .unwrap();
        assert!(run.status.success(), "{}", said(&run));
    };
    let origin = place.root.join("origin");
    std::fs::rename(place.root.join("app"), &origin).unwrap();
    git(&origin, &["init", "-q"]);
    for message in ["one", "two"] {
        git(&origin, &["add", "-A"]);
        git(&origin, &["commit", "-q", "--allow-empty", "-m", message]);
    }
    let from = format!("file://{}", origin.display());
    git(&place.root, &["clone", "-q", "--depth", "1", &from, "app"]);
    let (_, warned) = args(&[], "c");
    assert!(warned.contains("only the latest commits"), "{warned}");
}

/// The folder holds the key the report was sealed with.
#[test]
fn the_home_folder_it_makes_is_there_for_sv_and_gone_afterwards() {
    for ending in ["exit 0", "exit 3"] {
        let script = format!("[ -w \"$HOME\" ] && echo \"$HOME\" > \"$TMPDIR/home\"; {ending}");
        let place = Place::with_sv("home", &script);
        place.run("kept", &[]);
        let home = std::fs::read_to_string(place.root.join("tmp/home")).unwrap();
        let home = Path::new(home.trim());
        assert!(home.starts_with(place.root.join("tmp")), "{home:?}");
        assert!(!home.exists(), "{ending}: {home:?} was left behind");
    }
}
