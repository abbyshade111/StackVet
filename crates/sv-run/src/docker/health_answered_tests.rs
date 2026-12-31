//! The wait keeps the last answer that was not a page, and loses it to nothing but a page (backlog 1086).

use super::*;
use crate::HealthAnswer;

/// An app that `docker` stands in for: each request prints the next of `answers`, when it asks for the
/// answer's status as `wget -S` does, and the app stops when there are none left.
fn standing_in(
    test: &str,
    answers: &[(&str, i32)],
) -> (DockerBackend, RunPlan, std::path::PathBuf) {
    // Its paths outlive this function, so the folder stays until the tests end (backlog 0813).
    let dir = sv_frameworks::scratch::removed_at_exit(format!(
        "sv-health-answered-{test}-{}",
        std::process::id()
    ));
    std::fs::create_dir_all(&dir).unwrap();
    for (n, (printed, code)) in answers.iter().enumerate() {
        std::fs::write(dir.join(format!("{n}.out")), printed).unwrap();
        std::fs::write(dir.join(format!("{n}.code")), code.to_string()).unwrap();
    }
    let docker = dir.join("docker");
    sv_check::test_support::executable(
        &docker,
        &format!(
            "#!/bin/sh\ncd '{}' || exit 9\nn=$(cat n 2>/dev/null || echo 0)\n\
             case \"$1\" in\n\
             inspect) case \"$*\" in *RestartCount*) echo 'running 0 0 false'; exit ;; esac\n\
               if [ -f $n.out ]; then echo 'running 0 false'; else echo 'exited 3 false'; fi ;;\n\
             exec) echo $((n + 1)) > n; echo \"$*\" >> asked; case \"$*\" in *' -S '*) cat $n.out >&2 ;; esac; exit $(cat $n.code) ;;\n\
             esac\n",
            dir.display()
        ),
    );
    let backend = DockerBackend {
        binary: docker.to_string_lossy().into_owned(),
        ..DockerBackend::new()
    };
    let manifest = sv_manifest::Manifest::load(
        &std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("tests/fixtures/static-app/stackvet.toml"),
    )
    .unwrap();
    let plan = RunPlan::from_manifest(&manifest, &dir).unwrap();
    (backend, plan, dir.to_path_buf())
}

/// The setup: the app really was asked, this many times.
fn assert_asked(dir: &std::path::Path, times: usize) {
    let asked = std::fs::read_to_string(dir.join("asked")).unwrap();
    assert_eq!(asked.lines().count(), times, "{asked}");
}

fn waited(test: &str, answers: &[(&str, i32)]) -> Readiness {
    let (backend, plan, dir) = standing_in(test, answers);
    let ended = backend.wait_until_ready(&Via::Sidecar("sidecar"), "app", &plan);
    assert_asked(&dir, answers.len());
    ended
}

/// The reading taken after a stage of the questions (backlog 1090): whether the app gave its page, and what it answered
/// with when it did not.
fn read_after(test: &str, answers: &[(&str, i32)]) -> (bool, Option<u16>) {
    let (backend, plan, dir) = standing_in(test, answers);
    let reading = backend.liveness(&Via::Sidecar("sidecar"), "app", &plan, "the questions");
    assert_eq!(reading.status, "running", "the setup");
    assert_asked(&dir, answers.len());
    (reading.answered, reading.turned_away)
}

const REFUSED: (&str, i32) = (
    "wget: can't connect to remote host: Connection refused\n",
    1,
);
const NOT_YET: (&str, i32) = ("  HTTP/1.0 503 Service Unavailable\n", 1);
const TURNED_AWAY: (&str, i32) = ("  HTTP/1.0 400 Bad Request\n", 1);

#[test]
fn the_last_answer_is_kept_whatever_came_before_it_and_however_silent_the_app_went_after() {
    let ended = waited("kept", &[REFUSED, NOT_YET, TURNED_AWAY, REFUSED]);
    assert!(!ended.answered);
    assert_eq!(
        ended.turned_away,
        Some(HealthAnswer {
            first: 400,
            last: 400
        })
    );
    assert_eq!(ended.exited.map(|e| e.code), Some(3));
}

#[test]
fn an_app_that_never_answers_keeps_none_and_one_that_answers_with_a_page_is_ready() {
    let silent = waited("silent", &[REFUSED, REFUSED]);
    assert!(!silent.answered);
    assert_eq!(silent.turned_away, None);
    // An app that says "not yet" while it starts is ready when it answers.
    let ready = waited("ready", &[REFUSED, NOT_YET, ("  HTTP/1.0 200 OK\n", 0)]);
    assert!(ready.answered);
    assert_eq!(ready.turned_away, None);
}

#[test]
fn an_app_that_still_answers_is_not_said_to_have_stopped() {
    let logs = "KeyError: 'X'\n";
    let (detail, crashed) = never_ready_detail(logs, None, true);
    assert!(crashed);
    assert_eq!(detail, "Its output holds an error: KeyError: 'X'");
    let (detail, _) = never_ready_detail(logs, None, false);
    assert_eq!(detail, "It stopped with an error: KeyError: 'X'");
    // One that printed nothing is said to have, not quoted as though it had.
    assert_eq!(
        never_ready_detail(" \n", None, true).0,
        "It printed nothing."
    );
}

#[test]
fn the_reading_after_the_questions_goes_by_the_last_of_its_three_tries() {
    const LIMITED: (&str, i32) = ("  HTTP/1.1 429 Too Many Requests\n", 1);
    const PAGE: (&str, i32) = ("  HTTP/1.0 200 OK\n", 0);
    assert_eq!(
        read_after("limited", &[LIMITED, LIMITED, LIMITED]),
        (false, Some(429))
    );
    assert_eq!(
        read_after("silent-then-limited", &[REFUSED, REFUSED, LIMITED]),
        (false, Some(429))
    );
    // One that answered and then went is not saved by what it answered.
    assert_eq!(
        read_after("gone", &[LIMITED, LIMITED, REFUSED]),
        (false, None)
    );
    // A page settles it, and leaves no other answer behind.
    assert_eq!(read_after("page", &[LIMITED, PAGE]), (true, None));
}
