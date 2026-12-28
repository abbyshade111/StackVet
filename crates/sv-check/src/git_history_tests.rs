//! Reading what every commit added runs no program the repository names to show a file with (backlog 0890; ADR-032,
//! ADR-172). `git log -p` runs a `textconv` program by itself; this plants one, and a diff program beside it, watches
//! plain git run the first, and then watches `history::added_lines` run neither.

use super::*;
use std::process::Command;

#[cfg(unix)]
#[test]
fn reading_the_history_runs_no_program_the_repository_names_for_showing_a_file() {
    if Command::new("git").arg("--version").output().is_err() {
        println!("no git here; this needs it");
        crate::test_support::git_may_be_absent();
        return;
    }
    let dir = crate::test_support::scratch("history-textconv");
    let (app, mark) = (dir.join("app"), dir.join("ran"));
    std::fs::create_dir_all(&app).unwrap();
    let run = |args: &[&str]| {
        let out = Command::new("git")
            .arg("-C")
            .arg(&app)
            .args(["-c", "user.email=t@t", "-c", "user.name=t"])
            .args(["-c", "commit.gpgsign=false"])
            .args(args)
            .output()
            .expect("git runs");
        assert!(
            out.status.success(),
            "git {args:?} failed in the test's setup"
        );
    };
    let program = dir.join("planted");
    crate::test_support::executable(
        &program,
        &format!("#!/bin/sh\ntouch '{}'\ncat \"$1\"\n", mark.display()),
    );
    let program = program.to_str().unwrap();
    run(&["init", "-q", "-b", "main"]);
    std::fs::write(app.join(".gitattributes"), "* diff=planted\n").unwrap();
    std::fs::write(app.join("app.py"), "print(1)\n").unwrap();
    run(&["add", "-A"]);
    run(&["commit", "-q", "-m", "one"]);
    run(&["config", "diff.planted.textconv", program]);
    run(&["config", "diff.external", program]);

    run(&["log", "-p"]);
    assert!(
        mark.exists(),
        "the setup: plain `git log -p` did not run the planted program, so this test shows nothing"
    );
    std::fs::remove_file(&mark).unwrap();

    let mut files = Vec::new();
    let read = added_lines(&app, LIMITS, &|_| true, &mut |added| {
        files.push((
            added.file.clone(),
            added.text.clone(),
            added.numbers.clone(),
        ));
    });
    assert_eq!(
        read,
        Some(Read {
            commits: 1,
            cut: false
        })
    );
    assert_eq!(
        files,
        [
            (
                ".gitattributes".to_owned(),
                "* diff=planted\n".to_owned(),
                vec![1]
            ),
            ("app.py".to_owned(), "print(1)\n".to_owned(), vec![1]),
        ]
    );
    assert!(
        !mark.exists(),
        "reading the history ran the planted program"
    );
}

/// What git writes for a commit that adds two lines to a file, and one that adds a line to another.
const TWO_COMMITS: &str = "commit aaaa\n\ndiff --git a/a.py b/a.py\nindex 1..2 100644\n--- a/a.py\n+++ b/a.py\n\
     @@ -1 +1 @@\n-old\n+one\n@@ -4,0 +5 @@\n+five\n\\ No newline at end of file\n\
     commit bbbb\n\ndiff --git a/b.py b/b.py\n--- /dev/null\n+++ b/b.py\n@@ -0,0 +1 @@\n+more\n";

fn read_within(limits: Limits) -> (Read, Vec<(String, String, Vec<usize>)>) {
    let mut handed = Vec::new();
    let read = read(TWO_COMMITS.as_bytes(), limits, &|_| true, &mut |added| {
        handed.push((
            added.commit.clone(),
            added.text.clone(),
            added.numbers.clone(),
        ));
    });
    (read.expect("nothing to fail"), handed)
}

#[test]
fn each_limit_is_the_most_that_is_read_and_not_one_less() {
    let whole = Read {
        commits: 2,
        cut: false,
    };
    let short = Read {
        commits: 1,
        cut: true,
    };
    let (read, handed) = read_within(LIMITS);
    assert_eq!(read, whole);
    assert_eq!(
        handed,
        [
            (
                "aaaa".to_owned(),
                "one\n\0\nfive\n".to_owned(),
                vec![1, 0, 5]
            ),
            ("bbbb".to_owned(), "more\n".to_owned(), vec![1]),
        ]
    );
    // Exactly what is there is read whole, and one less is not. The first commit's two lines are 7 bytes.
    let all = TWO_COMMITS.len();
    assert_eq!(read_within(Limits { all, ..LIMITS }).0, whole);
    let all = all - 1;
    assert_eq!(read_within(Limits { all, ..LIMITS }).0, short);
    assert_eq!(read_within(Limits { text: 7, ..LIMITS }).0, whole);
    assert_eq!(
        read_within(Limits { text: 6, ..LIMITS }).0,
        Read {
            commits: 0,
            cut: true
        }
    );
    let commits = 1;
    assert_eq!(read_within(Limits { commits, ..LIMITS }).0, short);
}
