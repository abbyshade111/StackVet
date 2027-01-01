//! `sv staged` and the hook it prints, in real commits (backlog 1095; ADR-195): the hook put in place by the very line
//! `sv` says to run, and git then asked to commit. Every key is built from pieces when the test runs.
#![cfg(unix)]

use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Output;
use sv_cli::test_support::sv_command;
use sv_frameworks::scratch::Scratch;

const SV: &str = env!("CARGO_BIN_EXE_sv");

fn key() -> String {
    format!("{}{}", "AKIA", "QZ7RWTN5XKJH2001")
}

fn said(out: &Output) -> String {
    format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    )
}

struct App {
    dir: PathBuf,
    _folder: Scratch,
}

fn app(name: &str) -> App {
    let folder = Scratch::new(format!("sv-staged-cli-{name}-{}", std::process::id()));
    let dir = folder.join("an app");
    std::fs::create_dir_all(&dir).unwrap();
    let app = App {
        dir,
        _folder: folder,
    };
    assert!(app.git(&["init", "-q", "-b", "main"]).status.success());
    app.write("app.py", "print('hello')\n");
    assert!(app.git(&["add", "."]).status.success());
    assert!(app.git(&["commit", "-qm", "first"]).status.success());
    app
}

impl App {
    /// git, as a person runs it, with a home of its own for the `sv` a hook starts.
    fn git(&self, args: &[&str]) -> Output {
        sv_command("git")
            .current_dir(&self.dir)
            .args(["-c", "user.email=t@t", "-c", "user.name=t"])
            .args(["-c", "commit.gpgsign=false"])
            .args(args)
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .output()
            .expect("git runs")
    }

    fn sv(&self, args: &[&str]) -> Output {
        sv_command(SV)
            .current_dir(&self.dir)
            .args(args)
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .output()
            .unwrap()
    }

    fn write(&self, file: &str, text: &str) {
        std::fs::write(self.dir.join(file), text).unwrap();
    }

    fn write_key(&self, file: &str) {
        self.write(file, &format!("KEY_ID = \"{}\"\n", key()));
    }

    fn commits(&self) -> usize {
        said(&self.git(&["rev-list", "--count", "HEAD"]))
            .trim()
            .parse()
            .unwrap()
    }

    /// Runs the line `sv staged --hook` says to run, as it is printed.
    fn put_the_hook_in_place(&self) {
        let out = self.sv(&["staged", "--hook"]);
        assert!(out.status.success(), "{}", said(&out));
        let how = String::from_utf8_lossy(&out.stderr).into_owned();
        let line = how
            .lines()
            .find(|l| l.trim_start().starts_with("mkdir "))
            .unwrap_or_else(|| panic!("no line to run: {how}"));
        let ran = sv_command("sh")
            .current_dir(&self.dir)
            .args(["-c", line.trim()])
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .output()
            .unwrap();
        assert!(ran.status.success(), "{line}\n{}", said(&ran));
    }
}

#[test]
fn a_commit_that_adds_a_key_is_stopped_and_one_without_is_made() {
    let app = app("stops");
    app.put_the_hook_in_place();
    app.write_key("settings.py");
    app.git(&["add", "."]);
    let out = app.git(&["commit", "-m", "a key"]);
    assert!(
        !out.status.success() && app.commits() == 1,
        "{}",
        said(&out)
    );
    assert!(said(&out).contains("settings.py, line 1"), "{}", said(&out));
    assert!(!said(&out).contains(&key()), "the key was shown");

    app.write("settings.py", "KEY_ID = os.environ['KEY_ID']\n");
    app.git(&["add", "."]);
    let out = app.git(&["commit", "-m", "no key"]);
    assert!(out.status.success() && app.commits() == 2, "{}", said(&out));
    assert!(said(&out).contains("no key it knows"), "{}", said(&out));
}

/// Made to fool it: nothing was added with `git add`, so the usual list of what goes in holds no key. git gives the hook
/// a temporary one.
#[test]
fn a_key_that_commit_dash_a_would_add_is_stopped() {
    let app = app("dash-a");
    app.put_the_hook_in_place();
    app.write_key("app.py");
    // The setup: what was added holds no key, so a look at the usual list finds none.
    let out = app.sv(&["staged"]);
    assert_eq!(out.status.code(), Some(0), "{}", said(&out));
    for args in [
        &["commit", "-a", "-m", "all"][..],
        &["commit", "-m", "one", "app.py"][..],
    ] {
        let out = app.git(args);
        assert!(!out.status.success(), "{args:?}: {}", said(&out));
        assert!(said(&out).contains("app.py, line 1"), "{}", said(&out));
    }
    assert_eq!(app.commits(), 1);
}

/// The owner's choice: what could not be looked at is named, and does not stop the commit.
#[test]
fn what_could_not_be_looked_at_is_named_and_the_commit_is_made() {
    let app = app("not-looked");
    app.put_the_hook_in_place();
    std::fs::write(app.dir.join("a.png"), b"\x89PNG\x00\n").unwrap();
    app.git(&["add", "."]);
    assert_eq!(app.sv(&["staged"]).status.code(), Some(2));
    let out = app.git(&["commit", "-m", "a picture"]);
    assert!(out.status.success() && app.commits() == 2, "{}", said(&out));
    assert!(
        said(&out).contains("did not look for keys in:"),
        "{}",
        said(&out)
    );
    assert!(said(&out).contains("a.png"), "{}", said(&out));

    // And with `sv` gone from where the hook names it.
    let hook = app.dir.join(".git/hooks/pre-commit");
    let text = std::fs::read_to_string(&hook).unwrap();
    let gone = text.replace("/sv' staged", "/no-such-sv' staged");
    assert_ne!(gone, text, "the setup");
    std::fs::write(&hook, gone).unwrap();
    app.write_key("settings.py");
    app.git(&["add", "."]);
    let out = app.git(&["commit", "-m", "nothing looked"]);
    assert!(out.status.success() && app.commits() == 3, "{}", said(&out));
    assert!(
        said(&out).contains("StackVet could not run"),
        "{}",
        said(&out)
    );
}

/// Some tools run a hook so that any status other than 0 ends it: a picture must still not stop the commit, and a key
/// must.
#[test]
fn the_hook_says_the_same_when_it_is_run_to_end_at_the_first_failure() {
    let app = app("sh-e");
    let hook = app._folder.join("hook");
    std::fs::write(&hook, app.sv(&["staged", "--hook"]).stdout).unwrap();
    let run = || {
        sv_command("sh")
            .arg("-e")
            .arg(&hook)
            .current_dir(&app.dir)
            .output()
            .unwrap()
    };
    std::fs::write(app.dir.join("a.png"), b"\x89PNG\x00\n").unwrap();
    app.git(&["add", "."]);
    let out = run();
    assert_eq!(out.status.code(), Some(0), "{}", said(&out));
    assert!(said(&out).contains("a.png"), "{}", said(&out));
    app.write_key("settings.py");
    app.git(&["add", "."]);
    assert_eq!(run().status.code(), Some(1));
}

#[test]
fn a_hook_already_there_is_never_to_be_replaced_and_sv_writes_none_itself() {
    let app = app("there");
    let hook = app.dir.join(".git/hooks/pre-commit");
    let out = app.sv(&["staged", "--hook"]);
    assert!(said(&out).contains("To put it in place"), "{}", said(&out));
    assert!(!hook.exists(), "sv wrote the hook");

    std::fs::create_dir_all(hook.parent().unwrap()).unwrap();
    std::fs::write(&hook, "#!/bin/sh\nexit 0\n").unwrap();
    let out = app.sv(&["staged", "--hook"]);
    let how = String::from_utf8_lossy(&out.stderr).into_owned();
    assert!(how.contains("must not replace"), "{how}");
    assert!(!how.contains(" > "), "a line that would replace it: {how}");

    std::fs::remove_file(&hook).unwrap();
    app.put_the_hook_in_place();
    let mode = std::fs::metadata(&hook).unwrap().permissions().mode();
    assert!(mode & 0o100 != 0, "git runs no hook that is not a program");
    let out = app.sv(&["staged", "--hook"]);
    assert!(said(&out).contains("in place already"), "{}", said(&out));
}

/// Husky and others keep the hooks in a folder of their own, and git never looks in `.git/hooks` then.
#[test]
fn the_hook_goes_where_git_looks_for_it() {
    let app = app("moved");
    app.git(&["config", "core.hooksPath", "my hooks"]);
    app.put_the_hook_in_place();
    assert!(app.dir.join("my hooks/pre-commit").exists());
    app.write_key("settings.py");
    app.git(&["add", "settings.py"]);
    assert!(!app.git(&["commit", "-m", "a key"]).status.success());
}

#[test]
fn a_folder_with_no_repository_is_not_looked_at_and_one_that_is_not_there_is_a_failure() {
    let folder = Scratch::new(format!("sv-staged-cli-none-{}", std::process::id()));
    let run = |dir: &Path, args: &[&str]| sv_command(SV).current_dir(dir).args(args).output();
    let out = run(&folder, &["staged"]).unwrap();
    assert_eq!(out.status.code(), Some(2), "{}", said(&out));
    assert!(!said(&out).contains("no key"), "{}", said(&out));
    let out = run(&folder, &["staged", "--hook"]).unwrap();
    assert_eq!(out.status.code(), Some(3), "{}", said(&out));
    assert!(out.stdout.is_empty(), "a hook was printed");
    let out = run(&folder, &["staged", "not-there"]).unwrap();
    assert_eq!(out.status.code(), Some(3), "{}", said(&out));
}
