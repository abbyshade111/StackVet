//! `sv connect --docker PATH --tools`, run as the real program: the settings start the image that carries Semgrep and
//! Bandit, give it the person's folder of Semgrep's rules read-only, and turn the tools on (backlog 1015, ADR-182). A
//! folder that is not ready is refused before any settings are printed, and so is one made to look right from inside
//! the app.

use serde_json::Value;
use std::path::{Path, PathBuf};
use std::process::Output;
use sv_cli::connect::outside_tools::{CONTAINER_RULES, files};
use sv_frameworks::names::{IMAGE, TOOLS_IMAGE};

const DOCKER: [&str; 3] = ["connect", "--docker", "/usr/local/bin/docker"];

struct Place {
    _scratch: sv_frameworks::scratch::Scratch,
    app: PathBuf,
    home: PathBuf,
}

/// An app's folder, and a home folder beside it with the rules README.md has the person download.
fn place(name: &str) -> Place {
    let scratch = sv_frameworks::scratch::Scratch::new_canonical(format!(
        "sv-connect-second-{name}-{}",
        std::process::id()
    ));
    let (app, home) = (scratch.join("app"), scratch.join("home"));
    std::fs::create_dir_all(&app).unwrap();
    save_rules(&home.join("semgrep-rules"));
    Place {
        _scratch: scratch,
        app,
        home,
    }
}

fn save_rules(folder: &Path) {
    std::fs::create_dir_all(folder).unwrap();
    let files = files().unwrap();
    assert_eq!(
        files.len(),
        3,
        "the setup: the files Semgrep's rules are in"
    );
    for file in files.keys() {
        std::fs::write(folder.join(file), "rules: []\n").unwrap();
    }
}

impl Place {
    fn sv(&self, extra: &[&str], in_container: bool) -> Output {
        let mut command = sv_cli::test_support::sv_command(env!("CARGO_BIN_EXE_sv"));
        command
            .current_dir(&self.app)
            .args(DOCKER)
            .args(extra)
            .env("HOME", &self.home)
            .env_remove("RUST_BACKTRACE")
            .env_remove("SV_CONNECT_IN_CONTAINER");
        if in_container {
            command.env("SV_CONNECT_IN_CONTAINER", "1");
        }
        command.output().expect("sv runs")
    }

    fn rules(&self) -> PathBuf {
        self.home.join("semgrep-rules")
    }
}

fn args(out: &Output) -> Vec<String> {
    assert!(out.status.success(), "{}", told(out));
    let server: Value = serde_json::from_slice(&out.stdout).unwrap();
    server["args"]
        .as_array()
        .unwrap()
        .iter()
        .map(|a| a.as_str().unwrap().to_owned())
        .collect()
}

fn told(out: &Output) -> String {
    String::from_utf8_lossy(&out.stderr)
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

/// Refused, with this said, and no settings printed for anyone to paste.
fn refused(out: &Output, why: &str) {
    assert!(!out.status.success(), "refused: {why}");
    assert!(told(out).contains(why), "{why}\n{}", told(out));
    assert!(out.stdout.is_empty(), "no settings are printed");
}

fn holds(given: &[String], folder: &Path) {
    let mount = given
        .iter()
        .position(|a| a == &format!("{}:{CONTAINER_RULES}:ro", folder.display()))
        .unwrap_or_else(|| panic!("the rules, read-only: {given:?}"));
    assert_eq!(given[mount - 1], "-v");
    let image = given
        .iter()
        .position(|a| sv_cli::connect::is_image(a))
        .expect("the image");
    assert!(
        given[image] == TOOLS_IMAGE || given[image].starts_with(&format!("{TOOLS_IMAGE}:v")),
        "{given:?}"
    );
    assert!(mount < image, "docker's own options come first: {given:?}");
    assert_eq!(given[image + 1], "mcp");
    assert_eq!(given.last().unwrap(), "--tools");
    // Still with no network: the promise the image makes with or without the tools.
    let network = given.iter().position(|a| a == "--network").unwrap();
    assert_eq!(given[network + 1], "none");
}

#[test]
fn the_settings_name_the_tools_image_the_rules_folder_and_the_option() {
    let place = place("settings");
    let out = place.sv(&["--tools"], false);
    holds(&args(&out), &place.rules());
    let told = told(&out);
    for part in [
        &format!("These settings start {TOOLS_IMAGE}"),
        &format!("Run `docker pull {TOOLS_IMAGE}"),
        "still with no network",
        "\"--time-limit\" and \"120\"",
    ] {
        assert!(told.contains(part), "{part}\n{told}");
    }
    // A folder of the person's own choosing, in place of the usual one.
    let other = place.home.join("other rules");
    save_rules(&other);
    let named = place.sv(&["--tools", "--rules", other.to_str().unwrap()], false);
    holds(&args(&named), &other);
}

#[test]
fn without_the_option_nothing_of_the_tools_is_in_the_settings_even_with_the_rules_there() {
    let place = place("off");
    assert!(place.rules().is_dir(), "the setup");
    let out = place.sv(&[], false);
    let given = args(&out);
    assert!(
        !given
            .iter()
            .any(|a| a.contains("semgrep") || a.contains("tools")),
        "{given:?}"
    );
    assert!(!told(&out).contains("Semgrep"), "{}", told(&out));
}

#[test]
fn a_folder_that_is_not_ready_is_refused_with_each_file_and_its_address() {
    let place = place("missing");
    let files = files().unwrap();
    let (gone, address) = files.iter().next().unwrap();
    std::fs::remove_file(place.rules().join(gone)).unwrap();
    let out = place.sv(&["--tools"], false);
    refused(&out, &format!("{gone}, from {address}"));
    for there in files.keys().skip(1) {
        assert!(
            !told(&out).contains(there),
            "{there} is there: {}",
            told(&out)
        );
    }
    // No folder at all: Docker would make an empty one in its place.
    let nowhere = place.home.join("nowhere");
    let out = place.sv(&["--tools", "--rules", nowhere.to_str().unwrap()], false);
    for (file, address) in &files {
        refused(&out, &format!("{file}, from {address}"));
    }
}

/// Made to fool it: rules that would load and find nothing, written where the tool that writes the app can write.
#[test]
fn rules_inside_the_app_are_refused_wherever_sv_runs() {
    let place = place("inside");
    let inside = place.app.join("semgrep-rules");
    save_rules(&inside);
    for in_container in [false, true] {
        let out = place.sv(
            &["--tools", "--rules", inside.to_str().unwrap()],
            in_container,
        );
        refused(&out, "is inside the app");
    }
}

#[cfg(unix)]
#[test]
fn rules_that_are_links_into_the_app_are_refused() {
    let place = place("links");
    let inside = place.app.join("hidden");
    save_rules(&inside);
    // The whole folder a link.
    let folder = place.home.join("linked");
    std::os::unix::fs::symlink(&inside, &folder).unwrap();
    refused(
        &place.sv(&["--tools", "--rules", folder.to_str().unwrap()], false),
        "is inside the app",
    );
    // One file of the usual folder a link.
    let file = place.rules().join("p-default.yml");
    std::fs::remove_file(&file).unwrap();
    std::os::unix::fs::symlink(inside.join("p-default.yml"), &file).unwrap();
    refused(&place.sv(&["--tools"], false), "is inside the app");
}

#[test]
fn in_its_container_sv_asks_for_the_folder_and_says_it_could_not_look_in_it() {
    let place = place("container");
    refused(&place.sv(&["--tools"], true), "name it with --rules");
    let elsewhere = "/home/someone/semgrep-rules";
    let out = place.sv(&["--tools", "--rules", elsewhere], true);
    holds(&args(&out), Path::new(elsewhere));
    assert!(
        told(&out).contains("cannot see that folder"),
        "{}",
        told(&out)
    );
}

#[test]
fn an_option_with_nothing_to_act_on_is_refused() {
    let place = place("alone");
    let rules = place.rules();
    refused(
        &place.sv(&["--rules", rules.to_str().unwrap()], false),
        "--rules is for the outside tools",
    );
    let out = sv_cli::test_support::sv_command(env!("CARGO_BIN_EXE_sv"))
        .current_dir(&place.app)
        .args(["connect", "--tools"])
        .env("HOME", &place.home)
        .env_remove("RUST_BACKTRACE")
        .env_remove("SV_CONNECT_IN_CONTAINER")
        .output()
        .unwrap();
    refused(&out, "--tools is for the container");
}

#[test]
fn pasting_settings_without_the_tools_over_ones_with_them_is_said() {
    let place = place("paste");
    let with = place.sv(&["claude", "--tools"], false);
    assert!(with.status.success(), "{}", told(&with));
    std::fs::write(place.app.join(".mcp.json"), &with.stdout).unwrap();
    let without = told(&place.sv(&["claude"], false));
    assert!(without.contains("its `--tools` option"), "{without}");
    let same = told(&place.sv(&["claude", "--tools"], false));
    assert!(!same.contains("would drop"), "{same}");
}

/// What the settings name is what is published, and where that image looks for the rules.
#[test]
fn the_image_and_the_place_of_the_rules_are_the_published_images_own() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let read = |file: &str| std::fs::read_to_string(root.join(file)).unwrap();
    for workflow in ["rust.yml", "release.yml"] {
        let text = read(&format!(".github/workflows/{workflow}"));
        for image in [IMAGE, TOOLS_IMAGE] {
            assert!(
                text.lines().any(|l| l.trim_end().ends_with(image)),
                "{workflow} publishes {image}"
            );
        }
    }
    let dockerfile = read("tools-image/Dockerfile");
    let rules = format!("{}={CONTAINER_RULES} ", sv_cli::assemble::SEMGREP_RULES);
    assert!(dockerfile.contains(&rules), "{rules}");
}
