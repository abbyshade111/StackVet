//! On the person's own computer, `sv connect --docker` gives the container their list of trusted keys without
//! `--keys` being typed, when the list is in their key folder (backlog 0831, the owner's choice of 26 December 2026):
//! without it the container cannot count what they recorded with `sv review`, and nothing at setup said so.
//! `--no-keys` leaves it out. In its container `sv` cannot see their folders, so there nothing is given by default.
//!
//! The list given is the one in the person's own key folder, the folder their own `sv report` reads, and never one
//! from the app's folder: the tests here that are made to fool it put a list where an app could.

use serde_json::Value;
use std::path::{Path, PathBuf};
use std::process::Output;

const DOCKER: [&str; 3] = ["connect", "--docker", "/usr/local/bin/docker"];
const LIST: &str = sv_check::signed::TRUSTED_FILE;

fn folder(name: &str) -> sv_frameworks::scratch::Scratch {
    sv_frameworks::scratch::Scratch::new_canonical(format!(
        "sv-connect-default-keys-{name}-{}",
        std::process::id()
    ))
}

/// `sv` started in `app`, with `config` as the person's settings folder (`~/.config`), outside the container or in.
fn sv(app: &Path, config: &Path, args: &[&str], in_container: bool) -> Output {
    let mut command = sv_cli::test_support::sv_command(env!("CARGO_BIN_EXE_sv"));
    command
        .current_dir(app)
        .args(args)
        .env("XDG_CONFIG_HOME", config)
        .env_remove("RUST_BACKTRACE");
    if in_container {
        command.env("SV_CONNECT_IN_CONTAINER", "1");
    } else {
        command.env_remove("SV_CONNECT_IN_CONTAINER");
    }
    command.output().expect("sv runs")
}

/// An app's folder and a settings folder beside it, with the person's key folder made in the second.
fn places(scratch: &Path) -> (PathBuf, PathBuf, PathBuf) {
    let (app, config) = (scratch.join("app"), scratch.join("config"));
    let keys = config.join(sv_frameworks::names::CONFIG_DIR);
    std::fs::create_dir_all(&app).unwrap();
    std::fs::create_dir_all(&keys).unwrap();
    (app, config, keys)
}

fn args(out: &Output) -> Vec<String> {
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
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

/// The mount that gives the container the list in `keys`, as `--keys` writes it.
fn mount_of(keys: &Path) -> String {
    format!("{}/{LIST}:/sv-config/stackvet/{LIST}:ro", keys.display())
}

/// Whether the settings give the container a list of trusted keys from anywhere, or tell it where one would be.
fn gives_a_list(given: &[String]) -> bool {
    given
        .iter()
        .any(|a| a.contains(LIST) || a.contains("sv-config") || a.contains("XDG_CONFIG_HOME"))
}

#[test]
fn on_the_computer_the_list_in_the_key_folder_is_given_read_only_without_being_asked_for() {
    let scratch = folder("given");
    let (app, config, keys) = places(&scratch);
    std::fs::write(keys.join(LIST), "").unwrap();
    assert!(keys.join(LIST).is_file(), "the setup: the list is there");
    let out = sv(&app, &config, &DOCKER, false);
    let given = args(&out);
    let mount = given
        .iter()
        .position(|a| a == &mount_of(&keys))
        .unwrap_or_else(|| panic!("the list mounted read-only: {given:?}"));
    assert_eq!(given[mount - 1], "-v");
    let told_where = given
        .iter()
        .position(|a| a == "XDG_CONFIG_HOME=/sv-config")
        .unwrap_or_else(|| panic!("sv told where the folder is: {given:?}"));
    assert_eq!(given[told_where - 1], "-e");
    let image = given
        .iter()
        .position(|a| sv_cli::connect::is_image(a))
        .expect("the image");
    assert!(mount < image && told_where < image, "{given:?}");
    // The one file, and nothing else of the folder: never the folder itself, which also holds the key that signs.
    let folder_alone = format!("{}:", keys.display());
    assert!(
        !given.iter().any(|a| a.starts_with(&folder_alone)),
        "{given:?}"
    );
    assert_eq!(
        given.iter().filter(|a| a.contains(LIST)).count(),
        1,
        "{given:?}"
    );
    let told = told(&out);
    assert!(
        told.contains("These settings also give the container your list of trusted keys"),
        "{told}"
    );
    assert!(told.contains("read-only"), "{told}");
    assert!(told.contains("--no-keys"), "{told}");
    // Exactly what typing the folder gives.
    let folder_typed = keys.display().to_string();
    let mut typed = DOCKER.to_vec();
    typed.extend(["--keys", &folder_typed]);
    assert_eq!(given, args(&sv(&app, &config, &typed, false)));
}

#[test]
fn with_no_keys_the_list_is_left_out_and_the_line_says_what_that_costs() {
    let scratch = folder("left-out");
    let (app, config, keys) = places(&scratch);
    std::fs::write(keys.join(LIST), "").unwrap();
    // The setup: without the option, this list is given.
    assert!(gives_a_list(&args(&sv(&app, &config, &DOCKER, false))));
    let mut without = DOCKER.to_vec();
    without.push("--no-keys");
    let out = sv(&app, &config, &without, false);
    let given = args(&out);
    assert!(!gives_a_list(&given), "{given:?}");
    let told = told(&out);
    assert!(
        told.contains("With --no-keys, the container is not given your list of trusted keys"),
        "{told}"
    );
    assert!(!told.contains("also give the container"), "{told}");
}

#[test]
fn with_no_list_yet_none_is_given_and_the_line_says_to_connect_again_after_the_first_review() {
    let scratch = folder("none");
    let (app, config, keys) = places(&scratch);
    assert!(!keys.join(LIST).exists(), "the setup: no list");
    let out = sv(&app, &config, &DOCKER, false);
    let given = args(&out);
    assert!(!gives_a_list(&given), "{given:?}");
    let told = told(&out);
    assert!(
        told.contains("You have no list of trusted keys yet"),
        "{told}"
    );
    assert!(
        told.contains("After your first `sv review`, run `sv connect` again"),
        "{told}"
    );
    assert!(!told.contains("also give the container"), "{told}");
}

/// Made to fool it: a list where an app could put one. The app's folder is the one place whose files somebody else
/// may have written, so a list there must never be the one the container trusts.
#[test]
fn a_list_in_the_apps_folder_is_never_the_one_given() {
    let scratch = folder("app-list");
    let (app, config, keys) = places(&scratch);
    for place in [
        app.join(LIST),
        app.join(sv_frameworks::names::CONFIG_DIR).join(LIST),
        app.join(".config")
            .join(sv_frameworks::names::CONFIG_DIR)
            .join(LIST),
    ] {
        std::fs::create_dir_all(place.parent().unwrap()).unwrap();
        std::fs::write(&place, "someone ssh-ed25519 AAAA\n").unwrap();
        assert!(place.is_file(), "the setup: {}", place.display());
    }
    assert!(
        !keys.join(LIST).exists(),
        "the setup: none in the key folder"
    );
    let out = sv(&app, &config, &DOCKER, false);
    let given = args(&out);
    assert!(!gives_a_list(&given), "{given:?}");
    assert!(told(&out).contains("You have no list of trusted keys yet"));
    // And with a list of the person's own, theirs is the one given, and the app's is still not.
    std::fs::write(keys.join(LIST), "").unwrap();
    let given = args(&sv(&app, &config, &DOCKER, false));
    assert!(given.contains(&mount_of(&keys)), "{given:?}");
    assert_eq!(
        given.iter().filter(|a| a.contains(LIST)).count(),
        1,
        "{given:?}"
    );
}

/// Made to fool it: something named as the list that is not a file. Docker would mount a folder there, and `sv` in the
/// container would find no list in it.
#[test]
fn a_folder_named_as_the_list_is_not_a_list() {
    let scratch = folder("folder");
    let (app, config, keys) = places(&scratch);
    std::fs::create_dir_all(keys.join(LIST)).unwrap();
    assert!(keys.join(LIST).is_dir(), "the setup");
    let out = sv(&app, &config, &DOCKER, false);
    let given = args(&out);
    assert!(!gives_a_list(&given), "{given:?}");
    assert!(told(&out).contains("You have no list of trusted keys yet"));
}

#[test]
fn in_the_container_nothing_is_given_by_default_because_the_persons_folders_cannot_be_seen() {
    let scratch = folder("inside");
    let (app, config, keys) = places(&scratch);
    // A list this `sv` could read if it looked: in the container that folder is the container's own, never theirs.
    std::fs::write(keys.join(LIST), "").unwrap();
    // The setup: the same folders, outside the container, do give it.
    assert!(gives_a_list(&args(&sv(&app, &config, &DOCKER, false))));
    let out = sv(&app, &config, &DOCKER, true);
    let given = args(&out);
    assert!(!gives_a_list(&given), "{given:?}");
    let told = told(&out);
    assert!(
        told.contains("These settings do not give the container your list of trusted keys"),
        "{told}"
    );
    assert!(told.contains("--keys"), "{told}");
    assert!(told.contains("\"$HOME/.config/stackvet\""), "{told}");
    // With the folder named, as the setup prompt names it, the line says nothing of a missing list.
    let mut named = DOCKER.to_vec();
    named.extend(["--keys", "/home/someone/.config/stackvet"]);
    let out = sv(&app, &config, &named, true);
    assert!(gives_a_list(&args(&out)));
    let told = self::told(&out);
    assert!(!told.contains("do not give the container"), "{told}");
    assert!(!told.contains("also give the container"), "{told}");
}

#[test]
fn a_folder_typed_with_keys_is_the_one_given_and_not_the_default_too() {
    let scratch = folder("typed");
    let (app, config, keys) = places(&scratch);
    std::fs::write(keys.join(LIST), "").unwrap();
    let other = scratch.join("other-keys");
    std::fs::create_dir_all(&other).unwrap();
    std::fs::write(other.join(LIST), "").unwrap();
    let other_typed = other.display().to_string();
    let mut typed = DOCKER.to_vec();
    typed.extend(["--keys", &other_typed]);
    let given = args(&sv(&app, &config, &typed, false));
    assert!(given.contains(&mount_of(&other)), "{given:?}");
    assert!(!given.contains(&mount_of(&keys)), "{given:?}");
    assert_eq!(
        given.iter().filter(|a| a.contains(LIST)).count(),
        1,
        "{given:?}"
    );
}

#[test]
fn a_key_folder_docker_cannot_be_given_is_said_and_not_given() {
    // A comma in the path, which Docker reads as a separator. Not on Windows, where this test's folders are named by
    // a drive and the rule for the colon is tried in `crates/sv-cli/src/connect/windows_keys_tests.rs`.
    if cfg!(windows) {
        return;
    }
    let scratch = folder("comma");
    let app = scratch.join("app");
    let config = scratch.join("a,b");
    let keys = config.join(sv_frameworks::names::CONFIG_DIR);
    std::fs::create_dir_all(&app).unwrap();
    std::fs::create_dir_all(&keys).unwrap();
    std::fs::write(keys.join(LIST), "").unwrap();
    assert!(keys.join(LIST).is_file(), "the setup: the list is there");
    let out = sv(&app, &config, &DOCKER, false);
    let given = args(&out);
    assert!(!gives_a_list(&given), "{given:?}");
    let told = told(&out);
    assert!(
        told.contains("was not given to the container")
            && told.contains("Docker reads as separators"),
        "{told}"
    );
}

#[test]
fn the_two_options_together_and_no_keys_without_docker_are_refused() {
    let scratch = folder("refused");
    let (app, config, _) = places(&scratch);
    let mut both = DOCKER.to_vec();
    both.extend(["--keys", "/home/someone/.config/stackvet", "--no-keys"]);
    for (args, reason) in [
        (both.as_slice(), "give one of them"),
        (
            ["connect", "claude", "--no-keys"].as_slice(),
            "--no-keys is for the container",
        ),
    ] {
        let out = sv(&app, &config, args, true);
        assert!(!out.status.success(), "{args:?} is refused");
        let err = String::from_utf8_lossy(&out.stderr);
        assert!(err.contains(reason), "{args:?}: {err}");
        assert!(out.stdout.is_empty(), "{args:?}: no settings are printed");
    }
}
