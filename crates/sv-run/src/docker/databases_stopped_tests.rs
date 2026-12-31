//! Reading whether each database is still running (backlog 1050), with a stand-in for `docker` that answers for each
//! container by its name. `tests/services.rs` stops a real one.

use super::*;
use crate::services::{Service, Started};

/// What is said when Docker answers `redis` for Redis's container and `postgres` for PostgreSQL's, each a line of shell, and
/// both answer when they are asked whether they are there.
fn said(test: &str, redis: &str, postgres: &str) -> (Option<sv_check::script::Stopped>, usize) {
    said_with(test, redis, postgres, "exit 0")
}

/// The same, where `there` is what asking either of them does. The count is of how often Docker was asked for a state.
fn said_with(
    test: &str,
    redis: &str,
    postgres: &str,
    there: &str,
) -> (Option<sv_check::script::Stopped>, usize) {
    let dir = sv_frameworks::scratch::removed_at_exit(format!(
        "sv-databases-{test}-{}",
        std::process::id()
    ));
    std::fs::create_dir_all(&dir).unwrap();
    let calls = dir.join("calls");
    let docker = dir.join("docker");
    sv_check::test_support::executable(
        &docker,
        &format!(
            "#!/bin/sh\necho \"$*\" >> '{}'\ncalls='{}'\ncase \"$*\" in\nexec*) {there};;\n*sv-1-redis) {redis};;\n*sv-1-postgres) {postgres};;\nesac\n",
            calls.display(),
            calls.display()
        ),
    );
    let backend = DockerBackend {
        binary: docker.to_string_lossy().into_owned(),
        ..DockerBackend::new()
    };
    let started = [Service::Redis, Service::Postgres].map(|service| Started {
        service,
        host: format!("sv-1-{}", service.name()),
        password: "0123abcd".to_owned(),
    });
    let stopped = backend.databases_stopped(&started);
    let asked = std::fs::read_to_string(&calls).expect("the setup: the stand-in was asked");
    let states = asked.lines().filter(|l| l.starts_with("inspect"));
    (stopped, states.count())
}

const UP: &str = "echo running 0 false";

#[test]
fn all_of_them_running_is_nothing_to_say() {
    assert_eq!(said("up", UP, UP), (None, 2));
}

#[test]
fn one_that_stopped_is_named_with_its_code_and_whether_it_was_memory() {
    let (stopped, _) = said("memory", UP, "echo exited 137 true");
    let stopped = stopped.expect("one had stopped");
    assert_eq!(
        stopped.said,
        "PostgreSQL had stopped (its container is `exited`, exit code 137, and Docker ran out of memory for it)"
    );
    assert!(stopped.out_of_memory);
    let (stopped, _) = said("both", "echo exited 0 false", "echo paused 0 false");
    let stopped = stopped.expect("both had");
    assert_eq!(
        stopped.said,
        "Redis had stopped (its container is `exited`, exit code 0), and PostgreSQL had stopped (its container is \
         `paused`, exit code 0)"
    );
    assert!(!stopped.out_of_memory);
}

#[test]
fn one_that_cannot_be_read_is_said_to_be_that_after_more_than_one_try() {
    for (test, answer) in [("refused", "exit 1"), ("odd", "echo what")] {
        let (stopped, asked) = said(test, UP, answer);
        let stopped = stopped.expect("nothing shows it was there");
        assert_eq!(
            stopped.said,
            "`sv` could not read whether PostgreSQL was still running"
        );
        assert!(!stopped.said.contains("had stopped"));
        assert_eq!(asked, if test == "refused" { 4 } else { 2 });
    }
}

/// Docker goes on calling a container running for a moment after its server has gone, and in that moment an app answers
/// without its database: one that does not answer is looked at again.
#[test]
fn one_that_has_just_stopped_is_not_taken_for_one_still_running() {
    let late = "if [ \"$(grep -c 'inspect.*redis' \"$calls\")\" -ge 4 ]; then echo exited 0 false; else echo running 0 false; fi";
    let (stopped, asked) = said_with(
        "late",
        late,
        UP,
        "case \"$*\" in *redis-cli*) exit 1;; esac",
    );
    assert_eq!(
        stopped.expect("it had stopped").said,
        "Redis had stopped (its container is `exited`, exit code 0)"
    );
    // Four of Redis, and one of PostgreSQL, which answered.
    assert_eq!(asked, 5);
}

/// One that is running and says nothing is not said to have stopped, however it says nothing, and does not hold the run up.
#[test]
fn one_that_is_running_and_silent_is_waited_for_and_not_called_stopped() {
    for (test, there) in [("silent", "exit 1"), ("hangs", "exec sleep 60")] {
        let began = std::time::Instant::now();
        let (stopped, asked) = said_with(test, UP, UP, there);
        assert_eq!(stopped, None, "{test}");
        assert!(asked > 2, "{test}: looked at again, {asked} times in all");
        assert!(began.elapsed().as_secs() < 30, "{:?}", began.elapsed());
    }
}

/// One that hangs as it goes down, and has stopped by the time the question is given up on.
#[test]
fn one_that_hangs_and_then_stops_is_said_to_have_stopped() {
    let late = "if grep -q 'exec.*redis' \"$calls\"; then echo exited 1 false; else echo running 0 false; fi";
    let there = "case \"$*\" in *redis-cli*) exec sleep 60;; esac";
    let (stopped, _) = said_with("late-hang", late, UP, there);
    assert_eq!(
        stopped.expect("it had stopped").said,
        "Redis had stopped (its container is `exited`, exit code 1)"
    );
}
