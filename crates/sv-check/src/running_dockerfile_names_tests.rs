//! Backlog 1047: every file by one of a Dockerfile's names is among those asked for, as `Dockerfile` was.

use super::*;
use crate::test_support::scratch;

fn asked_for(files: &[(&str, &str)]) -> Vec<(String, &'static str)> {
    let dir = scratch("private-dockerfiles");
    for (file, text) in files {
        std::fs::write(dir.join(file), text).unwrap();
    }
    let chosen = private_files(&Listing::of(&dir));
    std::fs::remove_dir_all(&dir).ok();
    chosen.into_iter().map(|f| (f.file, f.kind)).collect()
}

#[test]
fn a_dockerfile_is_asked_for_by_every_name_and_a_script_named_like_one_is_not() {
    const IMAGE: &str = "FROM node:22-bookworm-slim\nCMD [\"node\", \"server.js\"]\n";
    for file in [
        "Dockerfile",
        "Containerfile",
        "Dockerfile.prod",
        "api.Dockerfile",
        "Containerfile.prod",
        "Dockerfile-prod",
    ] {
        assert_eq!(
            asked_for(&[(file, IMAGE)]),
            [(
                file.to_owned(),
                "a file describing how the app is built or set up"
            )]
        );
    }
    let script = "#!/bin/sh\necho 'long enough to be recognized in an answer'\n";
    assert_eq!(asked_for(&[("dockerfile-lint", script)]), []);
    // What a name's ending says comes first: a backup of one is a backup.
    assert_eq!(
        asked_for(&[("Dockerfile.bak", IMAGE)])[0].1,
        "a database dump, backup, or log"
    );
}
