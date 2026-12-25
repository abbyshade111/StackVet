//! `cv verify` says what a seal that holds rests on (backlog 0862), run as a person runs it, in the words `av verify`
//! uses. The seal's key is a plain file, so a tool that runs as the owner can change a report and seal it again;
//! "nothing has changed it since" alone said more than the seal shows.

use std::path::Path;

fn cv(root: &Path, args: &[&dyn AsRef<std::ffi::OsStr>]) -> (i32, String) {
    let out = sv_frameworks::test_home::command(env!("CARGO_BIN_EXE_cv"))
        .args(args.iter().map(|a| a.as_ref()))
        .env("HOME", root.join("home"))
        .env_remove("XDG_CONFIG_HOME")
        .output()
        .expect("cv runs");
    (
        out.status.code().unwrap_or(-1),
        String::from_utf8_lossy(&out.stdout).into_owned(),
    )
}

const RESTS_ON: &str = "What that rests on: the seal is made with a key kept in a file on this computer, which \
                        anything that runs as you can read, your AI coding tool included.";
const CANNOT_SHOW: &str =
    "It cannot show that the tool did not change the report and seal it again.";

fn files(dir: &Path) -> Vec<(std::ffi::OsString, Vec<u8>)> {
    std::fs::read_dir(dir)
        .unwrap()
        .flatten()
        .map(|e| (e.file_name(), std::fs::read(e.path()).unwrap()))
        .collect()
}

#[test]
fn a_seal_that_holds_is_said_with_what_it_cannot_show_and_one_that_does_not_is_said_alone() {
    let root = sv_frameworks::scratch::Scratch::new_canonical(format!(
        "cv-verify-rests-on-{}",
        std::process::id()
    ));
    let app = root.join("app");
    std::fs::create_dir_all(&app).unwrap();
    std::fs::create_dir_all(root.join("home")).unwrap();
    let report = app.join("cv-report");
    std::fs::write(app.join("Dockerfile"), "FROM alpine:3.20\nUSER app\n").unwrap();
    cv(&root, &[&"check", &app, &"--no-tools"]);
    let first = files(&report);
    assert!(!first.is_empty(), "the setup: a report was written");

    // Where it was written.
    let (code, said) = cv(&root, &[&"verify", &report]);
    assert_eq!(code, 0, "{said}");
    assert!(
        said.contains("wrote this report on this computer, in this folder"),
        "the setup: the seal holds: {said}"
    );
    let said = said.replace('\n', " ");
    assert!(said.contains(RESTS_ON), "{said}");
    assert!(said.contains(CANNOT_SHOW), "{said}");

    // An earlier report put back over a newer one: its seal holds too, and the same is said of it.
    std::fs::write(app.join("Dockerfile"), "FROM alpine:latest\nUSER root\n").unwrap();
    cv(&root, &[&"check", &app, &"--no-tools"]);
    let second = files(&report);
    assert_ne!(first, second, "the setup: the second report differs");
    for (name, bytes) in &first {
        std::fs::write(report.join(name), bytes).unwrap();
    }
    let (code, said) = cv(&root, &[&"verify", &report]);
    assert_eq!(code, 1, "{said}");
    assert!(said.contains("it is not the newest"), "the setup: {said}");
    assert!(said.replace('\n', " ").contains(CANNOT_SHOW), "{said}");

    // Moved, the newest one holds, and says the same.
    for (name, bytes) in &second {
        std::fs::write(report.join(name), bytes).unwrap();
    }
    let moved = root.join("moved");
    std::fs::rename(&report, &moved).unwrap();
    let (code, said) = cv(&root, &[&"verify", &moved]);
    assert_eq!(code, 0, "{said}");
    assert!(said.contains("in another folder"), "the setup: {said}");
    assert!(said.replace('\n', " ").contains(CANNOT_SHOW), "{said}");

    // Changed, it does not hold, and there is nothing to qualify.
    let page = std::fs::read_to_string(moved.join("report.json")).unwrap();
    std::fs::write(moved.join("report.json"), format!("{page}\n ")).unwrap();
    let (code, said) = cv(&root, &[&"verify", &moved]);
    assert_eq!(code, 1, "{said}");
    assert!(
        said.contains("cv cannot show it wrote this report"),
        "the setup: {said}"
    );
    assert!(!said.contains("What that rests on"), "{said}");
}
