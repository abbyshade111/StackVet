//! `sv connect --docker` advises pulling the image without implying the pull gives the build that printed the advice:
//! the untagged image follows StackVet's newest code, so a later build can carry the same version number (backlog
//! 0826). Asked for with `--newest` since the owner's choice of 26 December 2026: from the first release whose image
//! has a tag of its own, the settings name that release's image unless the newest is asked for
//! (`connect_release_image.rs`).

#[test]
fn the_pull_advice_says_the_image_can_be_a_later_build_of_the_same_number() {
    let dir = sv_frameworks::scratch::Scratch::new_canonical(format!(
        "sv-connect-build-{}",
        std::process::id()
    ));
    let out = sv_cli::test_support::sv_command(env!("CARGO_BIN_EXE_sv"))
        .current_dir(&*dir)
        .args([
            "connect",
            "claude",
            "--docker",
            "/usr/local/bin/docker",
            "--newest",
        ])
        .env("SV_CONNECT_IN_CONTAINER", "1")
        .output()
        .expect("sv runs");
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let told: String = String::from_utf8_lossy(&out.stderr)
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    assert!(told.contains("Run `docker pull"), "{told}");
    assert!(
        !told.contains("or the tool may start an older sv than the one that printed this"),
        "{told}"
    );
    assert!(
        told.contains("not from the release that printed this"),
        "{told}"
    );
    assert!(
        told.contains("`sv --version` in it names its commit"),
        "{told}"
    );
}
