//! Where `HOME` is not set, as on most Windows accounts, `av` reads its records under the profile folder
//! `USERPROFILE` names (backlog 0731; ADR-153, Later, 10 December 2026, the owner's choice).

use std::process::Command;

#[test]
fn the_hook_record_is_looked_for_under_the_profile_folder() {
    let root =
        sv_frameworks::scratch::Scratch::unmade(format!("av-home-fallback-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(root.join("profile")).unwrap();
    std::fs::create_dir_all(root.join("app")).unwrap();
    let run = |profile: Option<&std::path::Path>| {
        let mut command = Command::new(env!("CARGO_BIN_EXE_av"));
        command
            .args(["report", "app", "--hook-record"])
            .current_dir(&root)
            .env_remove("HOME")
            .env_remove("XDG_CONFIG_HOME")
            .env_remove("XDG_STATE_HOME")
            .env_remove("XDG_DATA_HOME")
            .env_remove("USERPROFILE");
        if let Some(profile) = profile {
            command.env("USERPROFILE", profile);
        }
        let out = command.output().unwrap();
        format!(
            "{}{}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        )
    };
    // With neither set, it says why nothing was read, naming both.
    let said = run(None);
    assert!(
        said.contains("none of HOME, USERPROFILE, and XDG_STATE_HOME is set"),
        "{said}"
    );
    // With the profile folder, there is a folder to look in, and the reason is gone.
    let said = run(Some(&root.join("profile")));
    assert!(said.contains("the hook record"), "{said}");
    assert!(!said.contains("no folder for sv's records"), "{said}");
    let _ = std::fs::remove_dir_all(&root);
}
