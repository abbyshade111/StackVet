//! Reading whether each database is still running (backlog 1050), with a stand-in for `docker` that answers for each
//! container by its name. `tests/services.rs` stops a real one.

use super::*;
use crate::services::{Service, Started};

/// What is said when Docker answers `redis` for Redis's container and `postgres` for PostgreSQL's, each a line of shell.
fn said(test: &str, redis: &str, postgres: &str) -> (Option<sv_check::script::Stopped>, usize) {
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
            "#!/bin/sh\necho \"$*\" >> '{}'\ncase \"$*\" in\n*sv-1-redis) {redis};;\n*sv-1-postgres) {postgres};;\nesac\n",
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
    (stopped, asked.lines().count())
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
