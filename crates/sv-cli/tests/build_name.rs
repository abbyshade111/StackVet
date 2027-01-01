//! A build made between releases says so in its version and names its commit there, and a release keeps its bare number
//! (ADR-198, backlog 0826). Until 1 January 2027 every build from `main` called itself by the last release's number.

use serde_json::Value;
use std::path::{Path, PathBuf};
use std::process::Command;

#[path = "../../av-cli/build.rs"]
#[allow(dead_code)]
mod of_av;
#[path = "../../cv-cli/build.rs"]
#[allow(dead_code)]
mod of_cv;
#[path = "../build.rs"]
#[allow(dead_code)]
mod of_sv;

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn read(path: &str) -> String {
    std::fs::read_to_string(root().join(path)).unwrap_or_else(|e| panic!("{path}: {e}"))
}

/// The workspace's version in `Cargo.toml`.
fn workspace_version() -> String {
    read("Cargo.toml")
        .lines()
        .skip_while(|l| l.trim() != "[workspace.package]")
        .find_map(|l| l.trim().strip_prefix("version = "))
        .expect("the setup: the workspace's version")
        .trim_matches('"')
        .to_owned()
}

#[test]
fn a_build_between_releases_carries_its_commit_and_a_release_its_bare_number() {
    let commit = "904046dffe87585ebb52dbfaec29091b7c2b8584";
    for (version, commit, named) in [
        ("0.5.0-dev", commit, "0.5.0-dev+904046d"),
        ("0.5.0", commit, "0.5.0"),
        ("0.5.0-rc1", commit, "0.5.0-rc1"),
        // No commit to be had: the mark stands alone, and the word `unknown` is not taken for one.
        ("0.5.0-dev", "unknown", "0.5.0-dev"),
        ("0.5.0-dev", "", "0.5.0-dev"),
        ("0.5.0-dev", "904046", "0.5.0-dev"),
        ("0.5.0-dev", "904046d, or so", "0.5.0-dev"),
    ] {
        for (program, got) in [
            ("sv", of_sv::named(version, commit)),
            ("cv", of_cv::named(version, commit)),
            ("av", of_av::named(version, commit)),
        ] {
            assert_eq!(got, named, "{program}: {version} at {commit:?}");
        }
    }
}

#[test]
fn this_sv_calls_itself_what_its_build_script_makes_of_the_version_and_commit() {
    let out = sv_cli::test_support::sv_command(env!("CARGO_BIN_EXE_sv"))
        .arg("--version")
        .output()
        .expect("sv runs");
    let said = String::from_utf8(out.stdout).unwrap();
    let commit = env!("SV_GIT_COMMIT");
    let named = of_sv::named(&workspace_version(), commit);
    assert_eq!(
        said.lines().next(),
        Some(format!("sv {named} (commit {commit})").as_str())
    );
    assert_eq!(env!("SV_VERSION"), named);
}

/// The lists of parts are written by a crate that knows no commit, so `sv` has to hand it the whole name.
#[test]
fn every_list_of_parts_names_the_build_that_made_it() {
    let app = root().join("examples/flask-booking");
    for list in [None, Some("--crypto"), Some("--models"), Some("--services")] {
        let out = sv_cli::test_support::sv_command(env!("CARGO_BIN_EXE_sv"))
            .arg("sbom")
            .arg(&app)
            .args(list)
            .output()
            .expect("sv runs");
        let text = String::from_utf8_lossy(&out.stdout);
        let json: Value = serde_json::from_str(&text).unwrap_or_else(|e| {
            panic!(
                "{list:?}: {e}: {text}{}",
                String::from_utf8_lossy(&out.stderr)
            )
        });
        // The list of packages names its maker in CycloneDX 1.5's older form, a plain array; the others in 1.6's.
        let tools = &json["metadata"]["tools"];
        let maker = if tools.is_array() {
            &tools[0]
        } else {
            &tools["components"][0]
        };
        assert_eq!(maker["name"], "sv", "the setup: {list:?}: {tools}");
        assert_eq!(maker["version"], env!("SV_VERSION"), "{list:?}: {tools}");
    }
}

/// `CARGO_PKG_VERSION` is the number without the commit. A program that wrote it into a report would give two builds one
/// name again, so none of the three reads it; each has a name of its own from its build script.
#[test]
fn no_program_gives_its_version_without_the_commit() {
    fn sources(folder: &Path, into: &mut Vec<PathBuf>) {
        for entry in std::fs::read_dir(folder).unwrap().flatten() {
            let path = entry.path();
            if path.is_dir() {
                sources(&path, into);
            } else if path.extension().is_some_and(|x| x == "rs") {
                into.push(path);
            }
        }
    }
    for (program, name) in [
        ("sv", "SV_VERSION"),
        ("cv", "CV_VERSION"),
        ("av", "AV_VERSION"),
    ] {
        let mut files = Vec::new();
        sources(
            &root().join(format!("crates/{program}-cli/src")),
            &mut files,
        );
        let texts: Vec<(PathBuf, String)> = files
            .into_iter()
            .map(|f| {
                let text = std::fs::read_to_string(&f).unwrap();
                (f, text)
            })
            .collect();
        // The setup: the program's own files were read, and they do say its version.
        assert!(
            texts
                .iter()
                .any(|(_, t)| t.contains(&format!("env!(\"{name}\")"))),
            "{program} nowhere says {name}"
        );
        let bare: Vec<_> = texts
            .iter()
            .filter(|(_, t)| t.contains("CARGO_PKG_VERSION"))
            .map(|(f, _)| f)
            .collect();
        assert!(bare.is_empty(), "use env!(\"{name}\") instead, in {bare:?}");
    }
}

#[test]
fn the_version_is_a_releases_or_has_the_mark_and_both_lock_files_agree() {
    let version = workspace_version();
    let number = version.strip_suffix("-dev").unwrap_or(&version);
    let number = number.split_once("-rc").map_or(number, |(n, _)| n);
    assert!(
        number.split('.').count() == 3 && number.split('.').all(|p| p.parse::<u32>().is_ok()),
        "{version}: a release is three plain numbers, and a build between two has -dev after the next one's (ADR-198)"
    );
    for (lock, ours) in [("Cargo.lock", "sv-cli"), ("fuzz/Cargo.lock", "sv-check")] {
        let text = read(lock);
        assert!(
            text.contains(&format!("name = \"{ours}\"\nversion = \"{version}\"\n")),
            "{lock} gives {ours} another version than Cargo.toml's {version}"
        );
    }
}

#[test]
fn the_look_at_a_releases_number_passes_its_own_test() {
    let out = Command::new("python3")
        .arg("-I")
        .arg(root().join("tools/release_number.py"))
        .arg("--self-test")
        .output()
        .expect("python3 runs");
    let said =
        String::from_utf8_lossy(&out.stdout).to_string() + &String::from_utf8_lossy(&out.stderr);
    assert!(out.status.success(), "{said}");
    assert!(said.contains("release_number self-test: ok"), "{said}");
}

/// The lines of a workflow that are not comments.
fn code(path: &str) -> String {
    read(path)
        .lines()
        .filter(|l| !l.trim_start().starts_with('#'))
        .map(|l| format!("{l}\n"))
        .collect()
}

#[test]
fn nothing_is_published_before_its_number_is_looked_at_and_no_release_has_the_mark() {
    let rust = code(".github/workflows/rust.yml");
    let publish = rust
        .split("\n  publish:\n")
        .nth(1)
        .expect("the Rust workflow has a publish job");
    let asks = "run: python3 -I tools/release_number.py ${{ github.sha }}\n";
    let (asked, pushed) = (publish.find(asks), publish.find("docker push"));
    assert!(
        asked.is_some() && pushed.is_some() && asked < pushed,
        "the publish job pushes an image without asking whose number it has"
    );
    // A step that may fail, or that runs only sometimes, would stop nothing.
    let step = &publish[..asked.unwrap()];
    let step = &step[step.rfind("      - name:").expect("the step has a name")..];
    assert!(
        !step.contains("continue-on-error") && !step.contains("if:"),
        "{step}"
    );

    let release = code(".github/workflows/release.yml");
    let refuses = release.find("*-dev*) echo \"::error::").expect(
        "the release workflow takes a tag whose version has the mark of a build made between releases",
    );
    assert!(
        release[refuses..]
            .lines()
            .next()
            .unwrap()
            .contains("exit 1")
    );
    assert!(refuses < release.find("cargo build").expect("it builds"));
    assert!(read(".github/CODEOWNERS").contains("\n/tools/release_number.py "));
}
