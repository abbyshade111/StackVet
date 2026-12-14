//! `stackvet.toml`'s `[repository] not-the-app`, as `cv check` reads it (backlog 0756): through `sv`'s own reader, with
//! its guard, and never stopping the run when the file cannot be read.

use super::NotTheApp;

fn folder(name: &str, manifest: Option<&str>) -> sv_frameworks::scratch::Scratch {
    let root = sv_frameworks::scratch::Scratch::unmade(format!(
        "cv-not-the-app-{name}-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    if let Some(text) = manifest {
        std::fs::write(root.join("stackvet.toml"), text).unwrap();
    }
    root
}

#[test]
fn the_folders_named_are_used_and_one_naming_the_whole_app_is_refused() {
    let dir = folder(
        "named",
        Some("[repository]\nnot-the-app = [\"tests/fixtures\", \".\"]\n"),
    );
    let read = NotTheApp::read(&dir);
    assert_eq!(read.folders, ["tests/fixtures"]);
    assert_eq!(read.refused.len(), 1, "{:?}", read.refused);
    assert!(read.refused[0].contains("`.`"), "{:?}", read.refused);
    assert_eq!(read.from.as_deref(), Some("stackvet.toml"));
    assert!(
        read.listing().contains("not used: `.`"),
        "{}",
        read.listing()
    );
}

#[test]
fn no_stackvet_toml_is_nothing_listed_apart_and_nothing_said() {
    let read = NotTheApp::read(&folder("none", None));
    assert!(read.folders.is_empty() && read.unread.is_none());
    assert_eq!(read.listing(), "");
}

#[test]
fn a_stackvet_toml_that_cannot_be_read_is_said_and_nothing_is_listed_apart() {
    let read = NotTheApp::read(&folder("broken", Some("[repository\nnot-the-app = 3\n")));
    assert!(read.folders.is_empty());
    assert!(read.unread.is_some());
    assert!(
        read.listing().contains("could not be read"),
        "{}",
        read.listing()
    );
}
