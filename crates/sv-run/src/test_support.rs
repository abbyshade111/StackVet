//! For the tests that start containers, and for nothing else: whether a folder they made on this computer is
//! seen inside a container (backlog 0811).
//!
//! Colima shares only the home folder with its machine unless told otherwise, and a folder it does not share arrives
//! in a container empty, or is refused, so the app never starts and a test fails far from the cause: "the run never
//! started its app". On the owner's Mac the build folder was under `/tmp` and the temporary folder under
//! `/private/var/folders`, and eleven tests failed that way. Each now asks this first, and says so.

use std::path::Path;
use std::process::Command;

/// The image the check runs: one the tests start already, so it is there wherever they can run.
const IMAGE: &str = "busybox:1.36";

/// Whether `dir` reaches a container with what it holds: `Some(true)` or `Some(false)`, or `None` when that cannot
/// be told here (no `docker`, or the image not on this computer; nothing is downloaded to find out). It writes a
/// small file into `dir`, asks a container whether it sees it, and removes it.
pub fn reaches_containers(dir: &Path) -> Option<bool> {
    let here = Command::new("docker")
        .args(["image", "inspect", "--format", "{{.Id}}", IMAGE])
        .output()
        .ok()?;
    if !here.status.success() {
        return None;
    }
    // Where the folder really is, as `sv` resolves an app's folder before it mounts it: a backend shares a folder
    // where it really is, not where a link to it stands.
    let dir = sv_frameworks::paths::canonical(dir).ok()?;
    let marker = dir.join(".sv-reaches-containers");
    std::fs::write(&marker, "seen\n").ok()?;
    let bind = crate::docker::read_only_bind(&dir, "/seen");
    let seen = Command::new("docker")
        .args([
            "run",
            "--rm",
            "--pull",
            "never",
            "--network",
            "none",
            "--mount",
        ])
        .arg(&bind)
        .args([IMAGE, "cat", "/seen/.sv-reaches-containers"])
        .output();
    std::fs::remove_file(&marker).ok();
    let seen = seen.ok()?;
    Some(seen.status.success() && String::from_utf8_lossy(&seen.stdout).contains("seen"))
}

/// The setup of a test that starts containers: `dir` reaches them, or the test stops here and says why, rather
/// than failing later for a cause it cannot see. A check that cannot be made is let pass: the test then goes on
/// as it did before this was asked.
pub fn assert_reaches_containers(dir: &Path) {
    assert_ne!(
        reaches_containers(dir),
        Some(false),
        "the setup: {} is not seen inside a container, so the app would start without its files. Colima shares \
         only the home folder unless its `mounts` say more: build under the home folder (CLAUDE.md, \"Commands\"), \
         and keep the temporary folder there too (TMPDIR)",
        dir.display()
    );
}
