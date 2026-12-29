//! Two checkouts that share one `cargo` target folder are each built from their own code (backlog 1004). `cargo` alone
//! tells what is out of date by the files' times, and took one checkout's library for the other's without a word.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, SystemTime};
use sv_frameworks::scratch::Scratch;

fn repository() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn read(path: &str) -> String {
    std::fs::read_to_string(repository().join(path)).unwrap()
}

/// The one line of `path` that names `SV_CHECKOUT` and is not a comment.
fn line_of(path: &str) -> String {
    let text = read(path);
    let lines: Vec<&str> = (text.lines())
        .filter(|l| l.contains("SV_CHECKOUT") && !l.trim_start().starts_with("//"))
        .collect();
    assert_eq!(lines.len(), 1, "{path}: {lines:?}");
    lines[0].to_owned()
}

/// A checkout with a library that says `says`, a program that rests on it, and a build script, set up as this repository
/// is: its own `.cargo/config.toml`, and the lines its crates and build scripts have. Every file is an hour old, as in a
/// checkout made before the other was built.
fn checkout(root: &Path, says: &str, config: &str) -> PathBuf {
    let dir = root.join(says);
    let write = |file: &str, text: &str| {
        let path = dir.join(file);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, text).unwrap();
        let old = SystemTime::now() - Duration::from_secs(3600);
        let file = std::fs::File::options().append(true).open(&path).unwrap();
        file.set_modified(old).unwrap();
    };
    let package = |name: &str| {
        format!("[package]\nname = \"{name}\"\nversion = \"0.1.0\"\nedition = \"2024\"\n")
    };
    write(".cargo/config.toml", config);
    write(
        "Cargo.toml",
        "[workspace]\nmembers = [\"under\", \"over\"]\nresolver = \"2\"\n",
    );
    write("under/Cargo.toml", &package("under"));
    let reads = line_of("crates/sv-frameworks/src/lib.rs");
    write(
        "under/src/lib.rs",
        &format!("{reads}\npub fn says() -> &'static str {{ {says:?} }}\n"),
    );
    write(
        "over/Cargo.toml",
        &format!(
            "{}[dependencies]\nunder = {{ path = \"../under\" }}\n",
            package("over")
        ),
    );
    write(
        "over/src/main.rs",
        "fn main() { print!(\"{} {}\", under::says(), env!(\"STAMP\")); }\n",
    );
    let again = line_of("crates/sv-cli/build.rs");
    write(
        "over/build.rs",
        &format!(
            "fn main() {{\n{again}\nprintln!(\"cargo:rerun-if-changed=build.rs\");\n\
             let at = std::env::current_dir().unwrap();\n\
             println!(\"cargo:rustc-env=STAMP={{}}\", at.parent().unwrap().file_name().unwrap().to_str().unwrap());\n}}\n"
        ),
    );
    dir
}

/// What the program says, built in `dir` into the target folder both share.
fn built_in(root: &Path, dir: &Path) -> String {
    let out = Command::new(env!("CARGO"))
        .args(["run", "--offline", "--quiet"])
        .current_dir(dir)
        .env("CARGO_TARGET_DIR", root.join("target"))
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8(out.stdout).unwrap()
}

#[test]
fn each_checkout_is_built_from_its_own_code_and_says_its_own_commit() {
    let root = Scratch::unmade(format!("sv-two-checkouts-{}", std::process::id()));
    std::fs::remove_dir_all(&root).ok();
    let config = read(".cargo/config.toml");
    let (one, two) = (
        checkout(&root, "one", &config),
        checkout(&root, "two", &config),
    );
    for (dir, says) in [(&one, "one one"), (&two, "two two"), (&one, "one one")] {
        assert_eq!(built_in(&root, dir), says);
    }
}

/// The fault itself, so that the test above is known to be able to fail: without the setting, the second is given the
/// first's code. If `cargo` ever tells two checkouts apart by itself, this fails, and the setting can go.
#[test]
fn without_the_setting_the_second_is_given_the_first_s_code() {
    let root = Scratch::unmade(format!("sv-two-checkouts-without-{}", std::process::id()));
    std::fs::remove_dir_all(&root).ok();
    // Empty in both, in place of the name this test's own `cargo` was given.
    let config = "[env]\nSV_CHECKOUT = { value = \"\", force = true }\n";
    let (one, two) = (
        checkout(&root, "one", config),
        checkout(&root, "two", config),
    );
    assert_eq!(built_in(&root, &one), "one one");
    assert_eq!(built_in(&root, &two), "one one");
}

/// Every crate reads the name or rests on one that does, so a new one at the bottom is not forgotten.
#[test]
fn every_crate_is_built_again_for_another_checkout() {
    let mut rests_on: Vec<(String, Vec<String>)> = Vec::new();
    for entry in std::fs::read_dir(repository().join("crates")).unwrap() {
        let dir = entry.unwrap().path();
        let Ok(manifest) = std::fs::read_to_string(dir.join("Cargo.toml")) else {
            continue;
        };
        let name = dir.file_name().unwrap().to_str().unwrap().to_owned();
        let manifest: toml_edit::DocumentMut = manifest.parse().unwrap();
        let on = manifest.get("dependencies").and_then(|d| d.as_table());
        let on = (on.into_iter())
            .flat_map(|d| d.iter().map(|(name, _)| name.to_owned()))
            .collect();
        rests_on.push((name, on));
    }
    assert!(rests_on.len() >= 14, "the setup: {rests_on:?}");
    let mut again: Vec<String> = (rests_on.iter())
        .map(|(name, _)| name.clone())
        .filter(|name| {
            let lib =
                std::fs::read_to_string(repository().join("crates").join(name).join("src/lib.rs"));
            lib.is_ok_and(|text| text.contains("option_env!(\"SV_CHECKOUT\")"))
        })
        .collect();
    loop {
        let more: Vec<String> = (rests_on.iter())
            .filter(|(name, on)| !again.contains(name) && on.iter().any(|d| again.contains(d)))
            .map(|(name, _)| name.clone())
            .collect();
        if more.is_empty() {
            break;
        }
        again.extend(more);
    }
    let left: Vec<&String> = (rests_on.iter().map(|(n, _)| n))
        .filter(|n| !again.contains(n))
        .collect();
    assert!(left.is_empty(), "not built again: {left:?}");
    for program in ["sv", "cv", "av"] {
        line_of(&format!("crates/{program}-cli/build.rs"));
    }
}
