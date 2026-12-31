//! A command the shell passes over whatever happens is not one that ran (backlog 1081), and none is said to be passed
//! over that could have run: each line is given to a real shell, which says which of its words it reached.

use super::{never_run, parts};

/// The `run-<n>` commands of `line` that `never_run` says are passed over.
fn passed_over(line: &str) -> Vec<String> {
    let parts = parts(line);
    let never = never_run(&parts);
    parts
        .iter()
        .zip(never)
        .filter(|(part, never)| *never && part.words.iter().any(|w| w.starts_with("run-")))
        .map(|(part, _)| part.words.join(" "))
        .collect()
}

/// Each line, and which of its commands are passed over, by the reader.
const LINES: &[(&str, &[&str])] = &[
    ("true || run-a", &["run-a"]),
    (": || run-a", &["run-a"]),
    ("false && run-a", &["run-a"]),
    ("true || run-a && run-b", &["run-a"]),
    ("false && run-a || run-b", &["run-a"]),
    ("true || run-a | run-b", &["run-a", "run-b"]),
    ("true || run-a; run-b", &["run-a"]),
    ("run-a; true || run-b", &["run-b"]),
    ("(true || run-a) && run-b", &["run-a"]),
    ("x=$(true || run-a)", &[]),
    ("true || echo $(run-a)", &["run-a"]),
    // These run, or can.
    ("true && run-a", &[]),
    ("false || run-a", &[]),
    ("true; run-a", &[]),
    ("true | run-a", &[]),
    ("true & run-a", &[]),
    ("run-a || true", &[]),
    ("run-a && true || run-b", &[]),
    ("run-a || false && run-b", &[]),
    ("run-a || true || run-b", &["run-b"]),
    ("run-a && false && run-b", &["run-b"]),
    ("run-a | true || run-b", &[]),
    // A group's own ending is the group's: what follows it is not read as passed over.
    ("run-0 && (run-1; true) || (run-a)", &[]),
    ("run-0 && (run-1; true) || run-a", &[]),
    ("true || (run-a) && run-b", &[]),
    ("(false; true) || run-a", &[]),
];

#[test]
fn what_follows_true_or_false_is_passed_over_and_nothing_else_is() {
    let wrong: Vec<String> = LINES
        .iter()
        .filter(|(line, must)| passed_over(line) != *must)
        .map(|(line, must)| format!("{line}: {:?}, and not {must:?}", passed_over(line)))
        .collect();
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// The shell itself, with every `run-<n>` printing its name and ending well, then with every one failing: a command it
/// reaches either way is not one that never runs.
#[cfg(unix)]
#[test]
fn no_command_a_real_shell_reaches_is_said_to_be_passed_over() {
    let mut reached_some = 0;
    for (line, _) in LINES {
        let passed = passed_over(line);
        for ends in ["0", "1"] {
            let names: String = ["0", "1", "a", "b"]
                .iter()
                .map(|n| format!("run_{n}() {{ echo run-{n} >&2; return {ends}; }}\n"))
                .collect();
            // A function's name holds no `-` in every shell.
            let script = format!("{names}{}\nwait", line.replace("run-", "run_"));
            let out = std::process::Command::new("sh")
                .args(["-c", &script])
                .output()
                .expect("the setup: sh runs");
            let reached = String::from_utf8_lossy(&out.stderr).into_owned();
            reached_some += usize::from(reached.contains("run-"));
            for name in &passed {
                let name = name.replace("$(…)", "");
                assert!(!reached.contains(name.trim()), "{line}: reached {name}");
            }
        }
    }
    assert!(reached_some > 20, "the setup: {reached_some}");
}
