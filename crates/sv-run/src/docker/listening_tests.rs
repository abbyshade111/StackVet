//! A test's own server is asked whether it listens, and not given a fixed time to (backlog 1091). Node listens in a
//! tenth of a second, and took 2.6 the first time it started on a computer that had none of it in memory. A test that
//! slept for two seconds then asked too early, and blamed the way `sv` asks.

use super::*;

/// How long a server may take to listen before the test says it never did, as other tests here wait.
const LISTEN_SECONDS: u64 = 20;

/// Waits until `server`, a container with Node in it, listens on `port`. It is asked from inside its own container,
/// and by nothing `sv` asks an app with: what a test then finds wrong with that is not the server's being late.
/// `false`, with why printed, when it never does.
pub(super) fn wait_until_listening(backend: &DockerBackend, server: &str, port: u16) -> bool {
    listens_within(backend, server, port, LISTEN_SECONDS)
}

fn listens_within(backend: &DockerBackend, server: &str, port: u16, seconds: u64) -> bool {
    let script = format!(
        "const ask = () => {{ const c = require('net').connect({port}, '127.0.0.1', () => process.exit(0)); \
         c.on('error', () => setTimeout(ask, 50)) }}; \
         setTimeout(() => {{ console.log('nothing listened on port {port} in {seconds}s'); process.exit(1) }}, \
         {seconds}000); ask()"
    );
    let asked = backend.docker(&["exec", server, "node", "-e", &script]);
    let listens = matches!(asked, Ok((0, _)));
    if !listens {
        println!("{server}: {asked:?}");
    }
    listens
}

#[test]
fn a_server_that_is_late_is_waited_for_and_one_that_never_listens_is_not_said_to() {
    let backend = DockerBackend::new();
    if backend.available().is_err() {
        println!("no container backend here; this needs one");
        sv_check::test_support::backend_may_be_absent();
        return;
    }
    let server = format!(
        "sv-listening-{}-{}",
        std::process::id(),
        crate::random_hex(3)
    );
    // Port 8080 after three seconds, and no other ever.
    let started = backend.docker(&[
        "run",
        "-d",
        "--rm",
        "--name",
        &server,
        "--network",
        "none",
        PROVIDER_IMAGE,
        "node",
        "-e",
        "setTimeout(() => require('http').createServer((q, s) => s.end('up')).listen(8080), 3000)",
    ]);
    let seen = matches!(started, Ok((0, _))).then(|| {
        (
            // The setup: it does not listen yet, so the wait below has something to wait for.
            listens_within(&backend, &server, 8080, 1),
            wait_until_listening(&backend, &server, 8080),
            listens_within(&backend, &server, 8081, 1),
        )
    });
    let _ = backend.docker(&["rm", "-f", &server]);
    assert_eq!(seen, Some((false, true, false)), "{started:?}");
}
