//! Starting a database beside the app (ADR-177): the app waits until it answers, one that stops ends the wait with what it
//! last said, and its password is never on Docker's command line. With a stand-in for `docker` that writes down what it was
//! asked; `tests/services.rs` starts the real ones.

use super::*;
use crate::services::{Service, Started};

/// A `docker` that writes each call to `calls`, and answers `exec` once it has been asked `after` times, `inspect` with
/// `running`, and `logs` with a line of the database's own.
fn start(test: &str, after: usize, running: bool) -> (Result<(), CannotRun>, Vec<String>) {
    let dir = sv_frameworks::scratch::removed_at_exit(format!(
        "sv-database-{test}-{}",
        std::process::id()
    ));
    std::fs::create_dir_all(&dir).unwrap();
    let calls = dir.join("calls");
    let docker = dir.join("docker");
    sv_check::test_support::executable(
        &docker,
        &format!(
            "#!/bin/sh\necho \"$*\" >> '{calls}'\necho \"given $POSTGRES_PASSWORD\" >> '{calls}'\ncase \"$1\" in\n\
             exec) [ \"$(grep -c '^exec' '{calls}')\" -ge {after} ];;\n\
             inspect) echo {running};;\n\
             logs) printf 'starting\\nFATAL: no room left\\n';;\nesac\n",
            calls = calls.display()
        ),
    );
    let backend = DockerBackend {
        binary: docker.to_string_lossy().into_owned(),
        ..DockerBackend::new()
    };
    let started = backend.start_database(
        "the-net",
        &Started {
            service: Service::Postgres,
            host: "sv-1-postgres".to_owned(),
            password: "0123abcd".to_owned(),
        },
    );
    let calls = std::fs::read_to_string(&calls).expect("the setup: the stand-in was asked");
    (started, calls.lines().map(str::to_owned).collect())
}

#[test]
fn it_is_asked_until_it_answers_and_its_password_is_given_out_of_sight() {
    let (started, calls) = start("answers", 3, true);
    assert_eq!(started, Ok(()));
    let asked: Vec<&String> = calls.iter().filter(|c| c.starts_with("exec")).collect();
    assert_eq!(asked.len(), 3, "{calls:?}");
    // Over the network: while PostgreSQL sets itself up it answers on its socket, and then stops.
    assert!(
        asked[0].contains("sv-1-postgres pg_isready -q -h 127.0.0.1 "),
        "{asked:?}"
    );
    let at = calls
        .iter()
        .position(|c| c.starts_with("run "))
        .expect("the setup: it was started");
    let run = &calls[at];
    assert!(run.contains("--network the-net"), "{run}");
    // Limited and hardened as every container `sv` starts is.
    for given in [
        "--read-only",
        "--cap-drop",
        "no-new-privileges",
        "--memory",
        "--pids-limit",
    ] {
        assert!(run.contains(given), "{given} is missing from {run}");
    }
    assert!(
        !run.contains("0123abcd"),
        "the password is on the command line"
    );
    assert_eq!(
        calls[at + 1],
        "given 0123abcd",
        "and Docker was given it all the same"
    );
}

#[test]
fn one_that_stops_ends_the_wait_and_is_not_the_app_s_fault() {
    let began = std::time::Instant::now();
    let (started, _) = start("stops", usize::MAX >> 1, false);
    assert!(
        began.elapsed().as_secs() < DATABASE_WAIT_SECONDS / 2,
        "it waited it out"
    );
    let failed = started.expect_err("it never answered");
    let said = failed.explain();
    for part in [
        "`postgres` in `services`",
        "the PostgreSQL `sv` starts for the run did not answer",
        "last said: FATAL: no room left.",
        "reported as not assessed",
        "Nothing was learned about the app",
    ] {
        assert!(said.contains(part), "missing {part:?} in {said}");
    }
    assert_eq!(failed.kind(), "a database it needs did not answer");
}
