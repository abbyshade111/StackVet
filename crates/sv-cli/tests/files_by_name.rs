//! A file `sv` opens by its name is read only when it is a plain file (23 December 2026). In a folder somebody else
//! prepared, `stackvet.toml` as a named pipe left `sv check` waiting forever, as a link to `/dev/zero` it ran the
//! computer out of memory, and as a link to a file elsewhere it had a line of that file quoted in the error. Each
//! now ends at once, saying what the file is, and quotes nothing. Unix only: it makes pipes and links.

#![cfg(unix)]

use std::path::Path;
use std::time::{Duration, Instant};

fn folder(test: &str) -> sv_frameworks::scratch::Scratch {
    let root = sv_frameworks::scratch::Scratch::unmade(format!(
        "sv-files-by-name-{test}-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(root.join("app")).unwrap();
    std::fs::write(root.join("app/app.py"), "print(1)\n").unwrap();
    root
}

fn pipe(at: &Path) {
    let made = std::process::Command::new("mkfifo").arg(at).status();
    assert!(
        made.is_ok_and(|s| s.success()),
        "the setup: mkfifo made {}",
        at.display()
    );
}

/// `sv check` over `dir`, given two minutes: its exit code and what it printed, or `None` when it was still going
/// and had to be stopped.
fn check(dir: &Path) -> Option<(Option<i32>, String)> {
    let out = dir.join("../said.txt");
    let file = std::fs::File::create(&out).unwrap();
    let mut child = sv_frameworks::test_home::command(env!("CARGO_BIN_EXE_sv"))
        .current_dir(dir)
        .args(["check", "."])
        .stdin(std::process::Stdio::null())
        .stdout(file.try_clone().unwrap())
        .stderr(file)
        .spawn()
        .unwrap();
    let started = Instant::now();
    loop {
        if let Some(status) = child.try_wait().unwrap() {
            return Some((
                status.code(),
                std::fs::read_to_string(&out).unwrap_or_default(),
            ));
        }
        if started.elapsed() > Duration::from_secs(120) {
            let _ = child.kill();
            let _ = child.wait();
            return None;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
}

#[test]
fn stackvet_toml_that_is_a_pipe_a_device_or_a_link_is_refused_at_once_and_nothing_of_it_is_quoted()
{
    let root = folder("manifest");
    let app = root.join("app");
    let manifest = app.join("stackvet.toml");
    std::fs::write(
        root.join("private.txt"),
        "a line of a private file\nzebra-quartz = [\n",
    )
    .unwrap();

    pipe(&manifest);
    let (code, said) = check(&app).expect("sv check waited on a named pipe called stackvet.toml");
    assert_eq!(code, Some(3), "{said}");
    assert!(said.contains("not a plain file"), "{said}");
    std::fs::remove_file(&manifest).unwrap();

    std::os::unix::fs::symlink("/dev/zero", &manifest).unwrap();
    let (code, said) = check(&app).expect("sv check read /dev/zero as stackvet.toml without end");
    assert_eq!(code, Some(3), "{said}");
    assert!(said.contains("is a link"), "{said}");
    std::fs::remove_file(&manifest).unwrap();

    std::os::unix::fs::symlink("../private.txt", &manifest).unwrap();
    let (code, said) = check(&app).expect("sv check did not end");
    assert_eq!(code, Some(3), "{said}");
    assert!(said.contains("is a link"), "{said}");
    assert!(
        !said.contains("private file") && !said.contains("zebra-quartz"),
        "a line of the file the link leads to is in the error: {said}"
    );
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn package_files_that_are_pipes_do_not_keep_the_check_waiting() {
    let root = folder("packages");
    let app = root.join("app");
    for name in [
        "package.json",
        "package-lock.json",
        "requirements.txt",
        "pyproject.toml",
        "go.mod",
        "Gemfile",
        "pom.xml",
        "build.gradle",
        ".gitignore",
        "SECURITY.md",
    ] {
        pipe(&app.join(name));
    }
    let (code, said) =
        check(&app).expect("sv check waited on a named pipe with a package file's name");
    assert!(code.is_some(), "a signal ended sv check: {said}");
    assert!(
        said.contains("app.py") || said.contains("Parsed 1 "),
        "{said}"
    );
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn the_control_a_plain_stackvet_toml_is_still_read() {
    let root = folder("control");
    let app = root.join("app");
    let example =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/flask-booking/stackvet.toml");
    std::fs::copy(example, app.join("stackvet.toml")).unwrap();
    let (code, said) = check(&app).expect("sv check did not end");
    assert!(
        matches!(code, Some(0..=2)),
        "a plain stackvet.toml was refused: {said}"
    );
    assert!(
        !said.contains("plain file") && !said.contains("is a link"),
        "{said}"
    );
    let _ = std::fs::remove_dir_all(&root);
}
