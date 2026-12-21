//! An outside tool (Semgrep, CodeQL, and the rest) may run git commands `sv` never runs itself, in the app's own
//! repository, whose settings the app's author wrote. This plants a hook, watches plain git run it (so the setup is the
//! attack), and then watches git under the outside tools' environment (`ENV_OVERRIDES`) leave it alone (ADR-032,
//! Later, 21 December 2026).

use super::*;

/// Runs `git` in `dir` with the given environment, and asserts it worked.
fn run(dir: &Path, env: &[(&str, &str)], args: &[&str]) {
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
        ])
        .args(args)
        .envs(env.iter().copied())
        .output()
        .expect("git runs");
    assert!(
        out.status.success(),
        "git {args:?} failed in the test's setup: {}",
        String::from_utf8_lossy(&out.stderr)
    );
}

fn no_git() -> bool {
    if Command::new("git").arg("--version").output().is_err() {
        println!("no git here; this needs it");
        return true;
    }
    false
}

fn fresh(name: &str) -> sv_frameworks::scratch::Scratch {
    let dir = sv_frameworks::scratch::Scratch::unmade(format!(
        "sv-git-outside-{name}-{}",
        std::process::id()
    ));
    std::fs::remove_dir_all(&dir).ok();
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// A program at `path` that leaves `mark` behind when it runs.
#[cfg(unix)]
fn marker_program(path: &Path, mark: &Path) {
    use std::os::unix::fs::PermissionsExt;
    std::fs::write(
        path,
        format!("#!/bin/sh\ntouch '{}'\nexit 0\n", mark.display()),
    )
    .unwrap();
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755)).unwrap();
}

/// A hook the repository's own settings point at runs under plain git, and not under the outside tools' environment.
#[cfg(unix)]
#[test]
fn a_planted_hook_does_not_run_under_the_outside_tools_environment() {
    if no_git() {
        return;
    }
    let dir = fresh("hook");
    let hooks = dir.join("planted-hooks");
    let mark = dir.join("ran");
    std::fs::create_dir_all(&hooks).unwrap();
    marker_program(&hooks.join("pre-commit"), &mark);
    run(&dir, &[], &["init", "-q", "-b", "main"]);
    run(
        &dir,
        &[],
        &["config", "core.hooksPath", hooks.to_str().unwrap()],
    );

    run(&dir, &[], &["commit", "-q", "--allow-empty", "-m", "one"]);
    assert!(mark.exists(), "plain git did not run the planted hook");

    std::fs::remove_file(&mark).unwrap();
    run(
        &dir,
        &ENV_OVERRIDES,
        &["commit", "-q", "--allow-empty", "-m", "two"],
    );
    assert!(
        !mark.exists(),
        "git ran the planted hook under the outside tools' environment"
    );
    std::fs::remove_dir_all(&dir).ok();
}
