//! In the container, the version line says it is the image's build, which can share a release's number without being
//! that release (backlog 0826). On the computer itself it says nothing of the kind.

use super::*;
use std::path::PathBuf;

fn sv_line(in_container: bool) -> String {
    let dir = sv_frameworks::scratch::Scratch::new_canonical(format!(
        "sv-doctor-build-{in_container}-{}",
        std::process::id()
    ));
    let backend = || Ok(());
    answers(
        &dir,
        &Asked {
            version: "sv 0.4.0 (commit 904046d)",
            data: Ok(PathBuf::from("/data")),
            in_container,
            backend: &backend,
            windows: false,
        },
    )
    .into_iter()
    .find(|l| l.topic == "sv")
    .expect("an sv line")
    .said
    .to_string()
}

#[test]
fn in_the_container_the_version_is_said_to_be_the_images_own_build() {
    let said = sv_line(true);
    assert!(said.contains("sv 0.4.0 (commit 904046d)"), "{said}");
    assert!(said.ends_with(CONTAINER_BUILD), "{said}");
    assert!(said.contains("without being that release"), "{said}");
}

#[test]
fn on_the_computer_itself_the_version_line_stands_as_it_was() {
    let said = sv_line(false);
    assert!(!said.contains("container"), "{said}");
    assert!(
        said.ends_with("`sv` opens no network connection to find out."),
        "{said}"
    );
}
