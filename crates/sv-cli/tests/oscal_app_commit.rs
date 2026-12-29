//! The commit an OSCAL export gives for the app is one that holds the app (backlog 1023, ADR-156).

use std::path::Path;
use sv_frameworks::scratch::Scratch;

fn git(dir: &Path, args: &[&str]) -> String {
    let run = std::process::Command::new("git")
        .args(["-c", "user.name=t", "-c", "user.email=t@example.com"])
        .args(["-c", "commit.gpgsign=false"])
        .args(args)
        .current_dir(dir)
        .output()
        .unwrap();
    assert!(
        run.status.success(),
        "{}",
        String::from_utf8_lossy(&run.stderr)
    );
    String::from_utf8(run.stdout).unwrap().trim().to_owned()
}

/// A checkout with `tracked/app.py` in its commit, and `apart/app.py` beside it that git does not hold.
#[test]
fn the_commit_of_the_project_around_an_app_is_not_given_as_the_app_s() {
    let dir = Scratch::unmade(format!("sv-oscal-app-commit-{}", std::process::id()));
    std::fs::remove_dir_all(&dir).ok();
    let home = dir.join("home");
    std::fs::create_dir_all(&home).unwrap();
    for folder in ["tracked", "apart"] {
        std::fs::create_dir_all(dir.join(folder)).unwrap();
        std::fs::write(dir.join(folder).join("app.py"), "print('hello')\n").unwrap();
        let example = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../examples/flask-booking/stackvet.toml"
        );
        std::fs::copy(example, dir.join(folder).join("stackvet.toml")).unwrap();
    }
    git(&dir, &["init", "-q"]);
    git(&dir, &["add", "tracked"]);
    git(&dir, &["commit", "-q", "-m", "one"]);
    let commit = git(&dir.join("apart"), &["rev-parse", "HEAD"]);
    assert_eq!(commit.len(), 40, "the setup: git does give a commit there");

    let exported = |folder: &str| -> String {
        let out = dir.join(format!("{folder}.json"));
        let run = sv_cli::test_support::sv_command(env!("CARGO_BIN_EXE_sv"))
            .arg("report")
            .arg(dir.join(folder))
            .args(["--no-tools", "--oscal"])
            .arg(&out)
            .env("HOME", &home)
            .env("XDG_CONFIG_HOME", home.join(".config"))
            .output()
            .expect("sv runs");
        std::fs::read_to_string(&out)
            .unwrap_or_else(|e| panic!("{e}: {}", String::from_utf8_lossy(&run.stderr)))
    };
    assert!(exported("tracked").contains(&commit));
    assert!(!exported("apart").contains(&commit));
}
