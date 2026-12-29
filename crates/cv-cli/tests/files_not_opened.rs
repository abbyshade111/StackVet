//! A deployment file `cv` did not open, because it is a link or a named pipe, is named as not read (backlog 0879). Until
//! 29 December 2026 a folder whose `Dockerfile` was a link was told that no Dockerfile was found, with exit status 0.
#![cfg(unix)]

use std::os::unix::fs::symlink;
use std::path::Path;
use sv_frameworks::scratch::Scratch;

fn check(app: &Path) -> (Option<i32>, String) {
    let ran = sv_frameworks::test_home::command(env!("CARGO_BIN_EXE_cv"))
        .arg("check")
        .arg(app)
        .arg("--no-tools")
        .output()
        .unwrap();
    let said = String::from_utf8_lossy(&ran.stdout).into_owned();
    (ran.status.code(), said)
}

const DOCKERFILE: &str = "FROM alpine:3.20\nUSER root\n";

#[test]
fn a_dockerfile_that_is_a_link_out_of_the_folder_is_named_and_not_followed() {
    let place = Scratch::new("cv-link-out");
    let app = place.join("app");
    std::fs::create_dir(&app).unwrap();
    std::fs::write(place.join("Dockerfile"), DOCKERFILE).unwrap();
    symlink("../Dockerfile", app.join("Dockerfile")).unwrap();
    assert!(
        app.join("Dockerfile").exists(),
        "the setup: the link leads somewhere"
    );
    let (code, said) = check(&app);
    assert_eq!(code, Some(2), "{said}");
    assert!(
        said.contains("Could not read Dockerfile: it is a link"),
        "{said}"
    );
    assert!(
        !said.contains("was found") && !said.contains("cv.container-root"),
        "{said}"
    );
}

#[test]
fn a_link_to_a_deployment_file_read_in_its_own_place_is_not_called_unread() {
    let app = Scratch::new("cv-link-inside");
    std::fs::create_dir(app.join("deploy")).unwrap();
    std::fs::write(app.join("deploy/Dockerfile.prod"), DOCKERFILE).unwrap();
    symlink("deploy/Dockerfile.prod", app.join("Dockerfile")).unwrap();
    let (code, said) = check(&app);
    assert_eq!(code, Some(0), "{said}");
    assert!(!said.contains("Could not read"), "{said}");
    assert!(said.contains("deploy/Dockerfile.prod line 2"), "{said}");
}

/// The three ways a link inside the folder still leaves something unread: what it leads to is read as something else,
/// is left out as test code, or is read as nothing at all.
#[test]
fn a_link_inside_the_folder_to_a_file_not_read_as_that_is_still_named() {
    for to in ["Caddyfile", "tests/Dockerfile", "notes.txt"] {
        let app = Scratch::new("cv-link-other");
        let target = app.join(to);
        std::fs::create_dir_all(target.parent().unwrap()).unwrap();
        std::fs::write(&target, "FROM alpine:3.20\n").unwrap();
        symlink(to, app.join("Dockerfile")).unwrap();
        let (code, said) = check(&app);
        assert_eq!(code, Some(2), "{to}: {said}");
        assert!(
            said.contains("Could not read Dockerfile: it is a link"),
            "{to}: {said}"
        );
    }
}
