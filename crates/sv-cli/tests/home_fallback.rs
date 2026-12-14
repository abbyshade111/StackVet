//! Where `HOME` is not set, as on most Windows accounts, `sv` keeps its settings, history, and keys under the profile
//! folder `USERPROFILE` names, in the same `.config` and `.local` folders as everywhere else (backlog 0731; ADR-153,
//! Later, 10 December 2026, the owner's choice). With neither set, it says so and keeps nothing.

use std::path::Path;
use std::process::Output;

fn scratch(test: &str) -> sv_frameworks::scratch::Scratch {
    let root = sv_frameworks::scratch::Scratch::unmade(format!(
        "sv-home-fallback-{test}-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(root.join("profile")).unwrap();
    std::fs::create_dir_all(root.join("app")).unwrap();
    std::fs::write(root.join("app/app.py"), "print('hello')\n").unwrap();
    root
}

/// `sv` with no `HOME` and no `XDG_*` folder, and `USERPROFILE` as given.
fn sv(root: &Path, profile: Option<&Path>, args: &[&str]) -> (Output, String) {
    let mut command = sv_cli::test_support::sv_command(env!("CARGO_BIN_EXE_sv"));
    command
        .args(args)
        .current_dir(root)
        .env_remove("HOME")
        .env_remove("XDG_CONFIG_HOME")
        .env_remove("XDG_STATE_HOME")
        .env_remove("XDG_DATA_HOME")
        .env_remove("USERPROFILE");
    if let Some(profile) = profile {
        command.env("USERPROFILE", profile);
    }
    let out = command.output().unwrap();
    let said = format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    (out, said)
}

#[test]
fn history_is_kept_under_the_profile_folder_when_home_is_not_set() {
    let root = scratch("history");
    let profile = root.join("profile");
    let (out, said) = sv(&root, Some(&profile), &["history", "on"]);
    assert!(out.status.success(), "{said}");
    assert!(
        profile.join(".config").join("stackvet").is_dir(),
        "the switch is not under the profile folder's .config: {said}"
    );
    let (_, said) = sv(&root, Some(&profile), &["history"]);
    assert!(said.starts_with("History is on"), "{said}");
    // History itself is kept in the profile folder's .local/share.
    let kept = profile.join(".local").join("share").join("stackvet");
    assert!(
        said.contains(&format!("in {}", kept.display())),
        "history is not kept under {}: {said}",
        kept.display()
    );
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn a_report_is_sealed_with_a_key_under_the_profile_folder() {
    let root = scratch("seal");
    let profile = root.join("profile");
    let example = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/flask-booking");
    std::fs::copy(
        example.join("stackvet.toml"),
        root.join("app/stackvet.toml"),
    )
    .unwrap();
    let (out, said) = sv(&root, Some(&profile), &["report", "app", "--no-tools"]);
    assert!(out.status.success(), "{said}");
    assert!(!said.contains("could not be sealed"), "{said}");
    assert!(
        profile.join(".config").join("stackvet").is_dir(),
        "no key folder under the profile folder: {said}"
    );
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn with_neither_set_nothing_is_kept_and_the_reason_names_both() {
    let root = scratch("neither");
    let (out, said) = sv(&root, None, &["history", "on"]);
    assert!(!out.status.success(), "{said}");
    assert!(
        said.contains("none of HOME, USERPROFILE, and XDG_CONFIG_HOME is set"),
        "{said}"
    );
    // A relative profile folder is no folder either: it would move with wherever sv was started.
    let (out, said) = sv(&root, Some(Path::new("profile")), &["history", "on"]);
    assert!(!out.status.success(), "{said}");
    assert!(!root.join("profile").join(".config").exists(), "{said}");
    let _ = std::fs::remove_dir_all(&root);
}
