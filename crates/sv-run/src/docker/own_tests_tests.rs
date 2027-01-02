//! Tests that could not be run are told from tests that failed, and a report that could not be read from one that was
//! never written (backlog 0923). `docker` is a stand-in here.

use super::*;

/// A `docker` whose app's container is in `state`, whose test command ends with `exit`, and which answers the reading of
/// the report with the shell line `cat`. Once the tests have run, the container is in `after`.
fn standing_in(
    test: &str,
    (state, after): (&str, &str),
    exit: i32,
    cat: &str,
) -> (DockerBackend, RunPlan, std::path::PathBuf) {
    let dir = sv_frameworks::scratch::removed_at_exit(format!(
        "sv-own-tests-run-{test}-{}",
        std::process::id()
    ));
    std::fs::create_dir_all(&dir).unwrap();
    let docker = dir.join("docker");
    sv_check::test_support::executable(
        &docker,
        &format!(
            "#!/bin/sh\ncd '{}' || exit 9\necho \"$*\" >> asked\n\
             case \"$*\" in\n\
             inspect*) if [ -f ran ]; then echo '{after}'; else echo '{state}'; fi ;;\n\
             *' rm -f '*) exit 0 ;;\n\
             *' cat -- '*) {cat} ;;\n\
             *'sh -c run-them') touch ran; echo 'what they printed'; exit {exit} ;;\n\
             *) exit 9 ;;\n\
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
    let mut plan = RunPlan::from_manifest(&manifest, &dir).unwrap();
    plan.test_report = Some("/tmp/junit.xml".to_owned());
    (backend, plan, dir.to_path_buf())
}

const UP: &str = "running 0 false";
const DOWN: &str = "exited 137 false";

fn asked(dir: &std::path::Path) -> String {
    std::fs::read_to_string(dir.join("asked")).unwrap()
}

#[test]
fn tests_whose_container_has_stopped_were_not_run_and_did_not_fail() {
    let (backend, plan, dir) = standing_in("stopped", (DOWN, DOWN), 1, "exit 1");
    let result = backend.run_own_tests("app", &plan, "run-them");
    assert_eq!(
        result.not_started,
        Some(crate::NotStarted::AppStopped(
            "the app's container, which they run in, had stopped before them (it is `exited`, exit code 137)"
                .to_owned()
        ))
    );
    assert!(result.output.is_empty() && result.report.is_none());
    assert!(!asked(&dir).contains("run-them"), "{}", asked(&dir));

    // The control: the same command, with the container up, ran and failed.
    let (backend, plan, _) = standing_in("failed", (UP, UP), 1, "exit 1");
    let result = backend.run_own_tests("app", &plan, "run-them");
    assert_eq!((result.exit_code, result.not_started), (1, None));
    assert!(result.output.contains("what they printed"));
}

#[test]
fn an_engine_that_cannot_be_started_is_not_an_app_with_no_test_command() {
    let (mut backend, plan, dir) = standing_in("no-engine", (UP, UP), 0, "exit 1");
    backend.binary = dir.join("not-there").to_string_lossy().into_owned();
    let result = backend.run_own_tests("app", &plan, "run-them");
    let Some(crate::NotStarted::CouldNotAsk(why)) = result.not_started else {
        panic!("it says nothing of the app: {:?}", result.not_started)
    };
    assert!(why.starts_with("`docker exec` could not be run"), "{why}");
}

#[test]
fn a_report_not_read_is_not_said_to_be_one_never_written() {
    let note = |test: &str, after: &str, cat: &str| {
        let (backend, plan, _) = standing_in(test, (UP, after), 0, cat);
        let result = backend.run_own_tests("app", &plan, "run-them");
        assert_eq!((result.exit_code, &result.not_started), (0, &None));
        assert_eq!(result.report, None);
        result.report_note.expect("why there is none")
    };
    let missing =
        "echo \"cat: can't open '/tmp/junit.xml': No such file or directory\" >&2; exit 1";
    assert!(
        note("unwritten", UP, missing).contains("wrote no report to /tmp/junit.xml"),
        "the control"
    );
    // More than `sv` keeps of any answer: it is there, and was not read.
    let said = note("too-large", UP, "head -c 34000000 /dev/zero | tr '\\0' 'x'");
    assert!(
        said.contains("could not be read") && said.contains("more than 32 MB"),
        "{said}"
    );
    // The container went with the tests, and the report with it.
    let said = note("went", DOWN, missing);
    assert!(
        said.contains("had stopped by the end of the tests") && said.contains("could not be seen"),
        "{said}"
    );
}
