//! What the tests of the services need to run beside each other on a small computer, and to say why a container stopped when
//! one did (backlog 1046).

use std::process::Command;
use std::sync::{Mutex, MutexGuard, PoisonError};
use sv_run::services::Service;

/// Docker's machine on a Mac often has 2 GB in all. Measured there on 30 December 2026, MongoDB takes about 490 MB and MySQL
/// about 330, and each of the others 120 or less. With every test of this file running at once Docker ran out of memory and
/// stopped MySQL. So a run that starts either of these two has the turn, and the rest run beside it.
static LARGE: Mutex<()> = Mutex::new(());

/// The turn for a run that starts `services`, held until it is dropped, or `None` when it needs none.
pub fn turn(services: &[Service]) -> Option<MutexGuard<'static, ()>> {
    // A test that failed while it had the turn says so itself, and the next one may still have it.
    needs_the_turn(services).then(|| LARGE.lock().unwrap_or_else(PoisonError::into_inner))
}

fn needs_the_turn(services: &[Service]) -> bool {
    services
        .iter()
        .any(|s| matches!(s, Service::Mysql | Service::Mongodb))
}

/// Why the container `name` is not running: its exit code, whether Docker stopped it for want of memory, and the last lines
/// of its log.
pub fn why_not_running(name: &str) -> String {
    let docker = |args: &[&str]| {
        let out = Command::new("docker").args(args).output().expect("docker");
        // A container's log comes back as it was written, on both streams.
        let both = [out.stdout, out.stderr].concat();
        (
            out.status.success(),
            String::from_utf8_lossy(&both).trim().to_owned(),
        )
    };
    let state = "{{.State.Status}} {{.State.ExitCode}} {{.State.OOMKilled}}";
    let (known, state) = docker(&["inspect", "-f", state, name]);
    if !known {
        return format!("{name} is not there: {state}");
    }
    let (_, log) = docker(&["logs", "--tail", "15", name]);
    said_of(name, &state, &log)
}

fn said_of(name: &str, state: &str, log: &str) -> String {
    let words: Vec<&str> = state.split_whitespace().collect();
    let [status, code, out_of_memory] = words[..] else {
        return format!("{name}: Docker said {state:?} of it. Its log ends:\n{log}");
    };
    let memory = if out_of_memory == "true" {
        "Docker ran out of memory for it"
    } else {
        "Docker does not mark it as out of memory"
    };
    format!("{name} is {status}, with exit code {code}. {memory}. Its log ends:\n{log}")
}

#[test]
fn only_a_run_with_one_of_the_two_large_ones_waits_its_turn() {
    use Service::{Mongodb, Mysql, Pgvector, Postgres, Redis};
    assert!(needs_the_turn(&[Mysql]));
    assert!(needs_the_turn(&[Postgres, Redis, Mongodb]));
    assert!(!needs_the_turn(&[Postgres, Redis, Pgvector]));
    assert!(turn(&[Postgres]).is_none());
    let held = turn(&[Mysql]);
    assert!(held.is_some());
    assert!(LARGE.try_lock().is_err(), "nobody else has it meanwhile");
}

#[test]
fn a_container_that_stopped_is_told_with_its_code_its_memory_and_its_log() {
    let said = said_of("db", "exited 137 true", "starting\nready");
    assert_eq!(
        said,
        "db is exited, with exit code 137. Docker ran out of memory for it. Its log ends:\nstarting\nready"
    );
    let said = said_of("db", "exited 1 false", "FATAL: no room");
    assert!(
        said.contains("exit code 1. Docker does not mark it as out of memory."),
        "{said}"
    );
    assert!(said_of("db", "odd", "FATAL").contains("\"odd\" of it. Its log ends:\nFATAL"));
}

/// The same of a real container, whose log is on both streams.
#[test]
fn a_real_container_that_stopped_says_why() {
    if super::backend().is_none() {
        return;
    }
    let name = format!("sv-test-stopped-{}", std::process::id());
    let ran = Command::new("docker")
        .args(["run", "--name", &name, "--network", "none"])
        .args(["--entrypoint", "sh", Service::Postgres.image(), "-c"])
        .arg("echo to one; echo to the other >&2; exit 3")
        .output()
        .expect("docker");
    let said = why_not_running(&name);
    let removed = Command::new("docker").args(["rm", "-f", &name]).output();
    assert_eq!(ran.status.code(), Some(3), "the setup: it ran and stopped");
    assert!(removed.expect("docker").status.success());
    for part in ["is exited, with exit code 3.", "to one", "to the other"] {
        assert!(said.contains(part), "missing {part:?} in {said}");
    }
    assert!(why_not_running(&name).contains("is not there"));
}
