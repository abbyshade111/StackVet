//! How av finds an `rm` that deletes a folder with everything in it (backlog 0836): `rm` as the program of a part of
//! the command, read only to the end of its own part, and recursive only by `rm`'s own options. `docker rm -f`, and a
//! `--read-only` read past a separator glued to a word, deleted no folder in the owner's Watch Later build.

use crate::tool_behavior::risky;

const FOLDER: Option<&str> = Some("a folder deleted with everything in it");

#[test]
fn removing_a_container_is_not_deleting_a_folder() {
    for command in [
        "docker build -t wl . && docker rm -f wl-smoke >/dev/null 2>&1; docker run -d --name wl-smoke --read-only --tmpfs /tmp wl",
        "docker rm -f wl-smoke",
        "podman rm -f old",
        "echo 'rm -rf data'",
        "rm notes.txt; ls --recursive data",
        "rm -f a.log 2>&1; cp --reflink=auto x y",
        // An option of `rm`'s own that holds an `r` and deletes no folder.
        "rm --preserve-root -f old.txt",
    ] {
        assert_eq!(risky(command), None, "{command}");
    }
}

#[test]
fn a_recursive_rm_is_still_found_however_it_is_reached() {
    for command in [
        "rm -rf data",
        "rm -fR data",
        "rm --recursive data",
        "rm -r -f data",
        "cd app && rm -rf migrations",
        "FOO=1 /bin/rm -rf data",
        "ls | xargs -0 rm -rf data",
        "find . -name cache -exec rm -rf {} \\;",
        "rm -rf data>/dev/null",
    ] {
        assert_eq!(risky(command), FOLDER, "{command}");
    }
    // Run as the administrator, the command is worth a look first for that, as before.
    assert!(risky("sudo rm -rf /var/lib/app").is_some());
    // A build folder is housekeeping, as before.
    assert_eq!(risky("rm -rf node_modules"), None);
    // And a test file removed is still said.
    assert_eq!(risky("rm tests/test_login.py"), Some("a test file removed"));
}
