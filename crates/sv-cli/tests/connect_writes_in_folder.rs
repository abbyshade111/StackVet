//! `sv connect --docker` says, beside the settings it prints, why the container may write into the app's folder
//! (backlog 0827): the guidance describes `sv` as reading the app, and a session took the writable mount for a
//! mistake. It is not one: the report folder and the answers in `security-notes.md` are written there.

use std::process::Output;

fn sv(folder: &std::path::Path, args: &[&str]) -> Output {
    sv_cli::test_support::sv_command(env!("CARGO_BIN_EXE_sv"))
        .current_dir(folder)
        .args(args)
        .env("SV_CONNECT_IN_CONTAINER", "1")
        .output()
        .expect("sv runs")
}

#[test]
fn the_container_settings_say_what_sv_writes_in_the_folder_and_the_mount_stays_writable() {
    let dir = sv_frameworks::scratch::Scratch::new_canonical(format!(
        "sv-connect-writes-{}",
        std::process::id()
    ));
    let out = sv(
        &dir,
        &["connect", "claude", "--docker", "/usr/local/bin/docker"],
    );
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let told = String::from_utf8_lossy(&out.stderr);
    assert!(
        told.contains(sv_cli::connect::WRITES_IN_THE_FOLDER),
        "{told}"
    );
    // What it says is true of the settings: the app's folder is mounted without `:ro`.
    let block: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    let path = dir.display().to_string();
    let mount = block["mcpServers"]["stackvet"]["args"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|a| a.as_str())
        .find(|a| a.starts_with(&format!("{path}:")))
        .expect("the app's folder is mounted")
        .to_owned();
    assert!(!mount.ends_with(":ro"), "{mount}");
    // And settings that start an installed copy, with no container, do not say it.
    let out = sv(&dir, &["connect", "claude"]);
    assert!(!String::from_utf8_lossy(&out.stderr).contains(sv_cli::connect::WRITES_IN_THE_FOLDER));
}
