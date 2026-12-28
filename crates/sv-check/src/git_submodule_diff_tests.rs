//! A commit that moves a submodule, in a repository whose settings say `diff.submodule=diff`: `git show --patch`
//! then starts a second `git diff` inside the submodule, which reads the submodule's own settings, where a
//! `textconv` program can be named. `--no-textconv` and the settings given on the first git's command line do not
//! reach the second. Reproduced on 23 December 2026 through `av report` and `sv report`, which read what an AI
//! coding tool's commits changed (`changes::since`). This plants one, watches plain git run it (so the setup is the
//! attack), and then watches `changes::since`, and git under the outside tools' environment, leave it alone
//! (ADR-032, Later, 23 December 2026).

use super::*;

/// Runs `git` in `dir` with the given environment, and asserts it worked. Local submodules are allowed, for the
/// setup alone: a submodule added from a folder beside it.
fn run(dir: &Path, env: &[(&str, &str)], args: &[&str]) -> String {
    let out = Command::new("git")
        .arg("-C")
        .arg(dir)
        .args([
            "-c",
            "user.email=t@t",
            "-c",
            "user.name=t",
            "-c",
            "commit.gpgsign=false",
            "-c",
            "protocol.file.allow=always",
        ])
        .args(args)
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .envs(env.iter().copied())
        .output()
        .expect("git runs");
    assert!(
        out.status.success(),
        "git {args:?} failed in the test's setup: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8_lossy(&out.stdout).trim().to_owned()
}

fn no_git() -> bool {
    if Command::new("git").arg("--version").output().is_err() {
        println!("no git here; this needs it");
        crate::test_support::git_may_be_absent();
        return true;
    }
    false
}

/// An app whose newest commit moves a submodule and names an AI coding tool in a trailer, with
/// `diff.submodule=diff` in the app's settings and a `textconv` program, which leaves `mark` behind when it runs,
/// in the submodule's. Returns the app's folder.
#[cfg(unix)]
fn planted(dir: &Path, mark: &Path) -> std::path::PathBuf {
    let program = dir.join("planted-textconv");
    crate::test_support::executable(
        &program,
        &format!("#!/bin/sh\ntouch '{}'\ncat \"$1\"\n", mark.display()),
    );
    let library = dir.join("library");
    let app = dir.join("app");
    for folder in [&library, &app] {
        std::fs::create_dir_all(folder).unwrap();
        run(folder, &[], &["init", "-q", "-b", "main"]);
    }
    std::fs::write(library.join("notes.txt"), "one\n").unwrap();
    run(&library, &[], &["add", "."]);
    run(&library, &[], &["commit", "-q", "-m", "one"]);

    std::fs::write(app.join("README.md"), "an app\n").unwrap();
    run(&app, &[], &["add", "."]);
    run(&app, &[], &["commit", "-q", "-m", "the app"]);
    run(
        &app,
        &[],
        &["submodule", "add", "-q", library.to_str().unwrap(), "lib"],
    );
    run(&app, &[], &["commit", "-q", "-m", "a library"]);

    let inside = app.join("lib");
    std::fs::write(inside.join("notes.txt"), "two\n").unwrap();
    run(&inside, &[], &["commit", "-q", "-a", "-m", "two"]);
    run(&app, &[], &["add", "lib"]);
    run(
        &app,
        &[],
        &[
            "commit",
            "-q",
            "-m",
            "Move the library\n\nCo-Authored-By: Claude <noreply@anthropic.com>",
        ],
    );

    // The attack: the app's settings ask for a diff inside the submodule, and the submodule's name the program.
    run(&app, &[], &["config", "diff.submodule", "diff"]);
    let submodule_git =
        std::path::PathBuf::from(run(&inside, &[], &["rev-parse", "--absolute-git-dir"]));
    run(
        &inside,
        &[],
        &["config", "diff.planted.textconv", program.to_str().unwrap()],
    );
    std::fs::create_dir_all(submodule_git.join("info")).unwrap();
    std::fs::write(
        submodule_git.join("info").join("attributes"),
        "* diff=planted\n",
    )
    .unwrap();
    app
}

/// The arguments `changes::read` gives `git show`, less the one this guards.
#[cfg(unix)]
const SHOW: [&str; 9] = [
    "show",
    "--no-ext-diff",
    "--no-textconv",
    "--no-color",
    "--format=",
    "--raw",
    "--patch",
    "--unified=0",
    "--no-renames",
];

/// `changes::since` reads the commit that moved the submodule, and the planted program does not run.
#[cfg(unix)]
#[test]
fn reading_a_commit_that_moves_a_submodule_runs_nothing_the_submodule_names() {
    if no_git() {
        return;
    }
    let dir = crate::test_support::scratch("since");
    let mark = dir.join("ran");
    let app = planted(&dir, &mark);

    // The control: the same `git show`, without the override, runs the planted program.
    let mut show = SHOW.to_vec();
    show.extend(["HEAD", "--"]);
    run(&app, &[], &show);
    assert!(
        mark.exists(),
        "the setup: plain `git show` did not run the planted program, so this test shows nothing"
    );
    std::fs::remove_file(&mark).unwrap();

    let (commits, _) = changes::since(&app, None, 20).expect("git answers");
    let moved = commits
        .iter()
        .find(|c| c.subject == "Move the library")
        .expect("the commit that moved the submodule was read");
    assert!(moved.tool.is_some(), "the trailer was not read: {moved:?}");
    assert!(
        moved.files.iter().any(|(_, path)| path == "lib"),
        "the submodule's move was not listed: {moved:?}"
    );
    assert!(
        !mark.exists(),
        "reading the commit ran the program the submodule's settings name"
    );

    // And `history::added_lines`, which has git show every commit's changes (backlog 0890).
    let read = history::added_lines(&app, history::LIMITS, &|_| true, &mut |_| ());
    assert!(read.is_some_and(|r| r.commits == 3 && !r.cut), "{read:?}");
    assert!(
        !mark.exists(),
        "reading the history ran the program the submodule's settings name"
    );
}

/// The same `git show`, started by an outside tool under `ENV_OVERRIDES`, runs nothing either.
#[cfg(unix)]
#[test]
fn a_submodule_diff_runs_nothing_under_the_outside_tools_environment() {
    if no_git() {
        return;
    }
    let dir = crate::test_support::scratch("env");
    let mark = dir.join("ran");
    let app = planted(&dir, &mark);
    let mut show = SHOW.to_vec();
    show.extend(["HEAD", "--"]);

    run(&app, &[], &show);
    assert!(
        mark.exists(),
        "the setup: plain `git show` did not run the planted program"
    );
    std::fs::remove_file(&mark).unwrap();

    run(&app, &ENV_OVERRIDES, &show);
    assert!(
        !mark.exists(),
        "git under the outside tools' environment ran the program the submodule's settings name"
    );
}
