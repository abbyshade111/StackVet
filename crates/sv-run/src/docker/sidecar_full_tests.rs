//! The sidecar clears away what each request leaves behind, so it can send as many as a run has; and one that can start
//! nothing more is told from a silent app (ADR-025, Later, 31 December 2026).

use super::*;

/// How many finished programs the container still holds, counted from inside it.
const COUNT: &str = "z=0; for f in /proc/[0-9]*/stat; do read -r l < $f 2>/dev/null; \
                     case \"$l\" in *\") Z \"*) z=$((z+1));; esac; done; echo $z";

/// How many requests each sidecar sends before it is counted.
const ASKED: usize = 25;

struct Removed<'a>(&'a DockerBackend, Vec<String>, String);

impl Drop for Removed<'_> {
    fn drop(&mut self) {
        for name in &self.1 {
            let _ = self.0.docker(&["rm", "-f", name]);
        }
        let _ = self.0.docker(&["network", "rm", &self.2]);
    }
}

#[test]
fn what_each_request_leaves_behind_is_cleared_away() {
    let backend = DockerBackend::new();
    if backend.available().is_err() {
        println!("no container backend here; this needs one");
        sv_check::test_support::backend_may_be_absent();
        return;
    }
    let network = format!("sv-full-{}-{}", std::process::id(), crate::random_hex(3));
    let (runs, sleeps) = (format!("{network}-a"), format!("{network}-b"));
    let _ = backend.docker(&["network", "create", "--internal", &network]);
    let _removed = Removed(
        &backend,
        vec![runs.clone(), sleeps.clone()],
        network.clone(),
    );
    let left = |name: &str, first_program: &str| -> usize {
        let started = backend.docker(&sidecar_args(&network, name, first_program));
        assert!(matches!(started, Ok((0, _))), "{started:?}");
        let via = Via::Sidecar(name);
        for i in 0..ASKED {
            let request = sv_check::probes::ProbeRequest {
                id: format!("q{i}"),
                method: "GET".to_owned(),
                path: "/".to_owned(),
                headers: Vec::new(),
                body: None,
            };
            // Nothing listens there, so each is refused at once; what matters is what sending it leaves.
            assert!(backend.probe(&via, "localhost", 9, &request).is_none());
        }
        // The program that timed a request looks once a second whether the request is over.
        std::thread::sleep(std::time::Duration::from_secs(3));
        let counted = backend.docker(&["exec", name, "sh", "-c", COUNT]);
        let Ok((0, said)) = &counted else {
            panic!("could not count: {counted:?}");
        };
        said.trim().parse().expect("a number")
    };
    // The control: with `sleep` itself first, as it was, each request leaves one, so the count sees them.
    let as_it_was = left(&sleeps, "exec sleep 60");
    assert!(as_it_was >= ASKED, "{as_it_was} left of {ASKED}");
    assert_eq!(left(&runs, &sidecar_first_program(60)), 0);
}

#[test]
fn a_sidecar_that_can_start_nothing_more_is_told_from_a_silent_app() {
    // As a run said it on 31 December 2026, with the clean-up after it succeeding.
    let said = "timeout: vfork: Resource temporarily unavailable\n";
    let backend = DockerBackend::new();
    assert!(backend.note_if_sidecar_lost("probe-9", 0, said));
    let lost = backend.sidecar_lost().expect("written down");
    assert!(
        lost.contains("`probe-9`") && lost.contains("could start no more"),
        "{lost}"
    );
    assert!(sidecar_full(
        "sh: can't fork: Resource temporarily unavailable\n"
    ));

    // An app that says the same words in its own answer has answered.
    let backend = DockerBackend::new();
    let answer = format!("HTTP/1.1 500 Internal Server Error\r\n\r\n{said}");
    assert!(!backend.note_if_sidecar_lost("probe-9", 0, &answer));
    assert!(!backend.note_if_sidecar_lost("probe-9", 1, ""));
    assert_eq!(backend.sidecar_lost(), None);
}
