//! A compose service that mounts the Docker socket is a finding, read-only or not, a mount `cv` cannot read as a path
//! is not assessed, and every other mount is still named as read past (backlog 0920). Before, `cv check` named
//! `volumes` whole among what it read past and had no finding.

use crate::compose::{self, Mount};
use crate::defaults::Table;
use crate::outcome::{Assessed, Outcome};
use crate::rules::COMPOSE_DOCKER_SOCKET;
use crate::{Checked, check};

fn run(test: &str, compose: &str) -> Checked {
    let root = sv_frameworks::scratch::Scratch::unmade(format!(
        "cv-rules-compose-socket-{test}-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    std::fs::write(
        root.join("compose.yaml"),
        crate::sample_tests::hardened(compose),
    )
    .unwrap();
    let checked = check(&root, &Table::load().expect("the table of defaults loads"));
    let _ = std::fs::remove_dir_all(&root);
    checked
}

/// One service, `web`, with `volumes` (already indented under it) added.
fn service(volumes: &str) -> String {
    format!("services:\n  web:\n    image: shop/web:1.4\n    user: \"1000\"\n{volumes}")
}

fn socket(checked: &Checked) -> Vec<&Assessed> {
    checked
        .assessed
        .iter()
        .filter(|a| a.rule_id == COMPOSE_DOCKER_SOCKET.id)
        .collect()
}

fn past(checked: &Checked) -> Vec<&str> {
    checked
        .read_past
        .iter()
        .flat_map(|p| p.settings.iter().map(String::as_str))
        .collect()
}

#[test]
fn the_control_a_service_with_ordinary_mounts_has_no_finding_and_each_mount_is_named_as_read_past()
{
    // Without this, every "is a finding" below would pass on a rule that finds every mount.
    let checked = run(
        "control",
        &service(
            "    volumes:\n      - ./data:/data\n      - pgdata:/var/lib/postgresql/data:ro\n      - /cache\n      - \
             ${PWD}/logs:/logs\n      - /etc/localtime:/etc/localtime:ro\n      - /var/run/app/app.sock:/app.sock\n      \
             - type: tmpfs\n        target: /tmp\n      - type: bind\n        source: ./conf\n        target: /conf\n",
        ),
    );
    assert!(socket(&checked).is_empty(), "{:?}", socket(&checked));
    assert!(
        checked.evidence.findings.is_empty(),
        "{:?}",
        checked.evidence.findings
    );
    // No rule looked at what these mount, so each is still said, where `volumes` was once named whole.
    assert_eq!(
        past(&checked),
        [
            "volumes: ./data:/data",
            "volumes: pgdata:/var/lib/postgresql/data:ro",
            "volumes: /cache",
            "volumes: ${PWD}/logs:/logs",
            "volumes: /etc/localtime:/etc/localtime:ro",
            "volumes: /var/run/app/app.sock:/app.sock",
            "volumes: /tmp",
            "volumes: ./conf:/conf",
        ]
    );
    // And a service with no `volumes` at all is not spoken of.
    let checked = run("none", &service(""));
    assert!(socket(&checked).is_empty());
    assert!(past(&checked).is_empty(), "{:?}", checked.read_past);
}

#[test]
fn the_docker_socket_is_a_finding_read_only_or_not_and_is_not_also_read_past() {
    let checked = run(
        "socket",
        &service(
            "    volumes:\n      - ./data:/data\n      - /var/run/docker.sock:/var/run/docker.sock:ro\n",
        ),
    );
    let found = socket(&checked);
    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!(found[0].outcome.name(), "set, unsafe", "{found:?}");
    assert!(
        format!("{:?}", found[0].outcome).contains("/var/run/docker.sock:/var/run/docker.sock:ro"),
        "{found:?}"
    );
    let findings: Vec<_> = checked
        .evidence
        .findings
        .iter()
        .filter(|f| f.rule_id == COMPOSE_DOCKER_SOCKET.id)
        .collect();
    assert_eq!(findings.len(), 1, "{:?}", checked.evidence.findings);
    // The finding points at the mount's own line, and says why read-only does not help.
    assert_eq!(
        (
            findings[0].location.file.as_str(),
            findings[0].location.line
        ),
        ("compose.yaml", 7)
    );
    assert!(
        findings[0].impact.contains("read-only"),
        "{}",
        findings[0].impact
    );
    // The other mount is still read past; the socket, which a rule spoke of, is not.
    assert_eq!(past(&checked), ["volumes: ./data:/data"]);
}

#[test]
fn each_way_of_writing_the_socket_is_a_finding() {
    for (volumes, said) in [
        (
            "    volumes:\n      - /var/run/docker.sock:/var/run/docker.sock\n",
            "/var/run/docker.sock:/var/run/docker.sock",
        ),
        (
            "    volumes: [\"/run/docker.sock:/var/run/docker.sock\"]\n",
            "/run/docker.sock:/var/run/docker.sock",
        ),
        // A path that only looks different.
        (
            "    volumes:\n      - /var/run/../run//docker.sock:/d.sock\n",
            "/var/run/../run//docker.sock:/d.sock",
        ),
        // A rootless Docker's socket: the folder is a variable, the socket's own name is written.
        (
            "    volumes:\n      - ${XDG_RUNTIME_DIR}/docker.sock:/var/run/docker.sock\n",
            "${XDG_RUNTIME_DIR}/docker.sock:/var/run/docker.sock",
        ),
        (
            "    volumes:\n      - /run/user/1000/podman/podman.sock:/var/run/docker.sock\n",
            "/run/user/1000/podman/podman.sock:/var/run/docker.sock",
        ),
        // The long form, whatever `type` says.
        (
            "    volumes:\n      - type: bind\n        source: /var/run/docker.sock\n        target: /var/run/docker.sock\n        \
             read_only: true\n",
            "/var/run/docker.sock:/var/run/docker.sock",
        ),
        // Docker's named pipe on Windows.
        (
            "    volumes:\n      - type: npipe\n        source: \\\\.\\pipe\\docker_engine\n        target: \
             \\\\.\\pipe\\docker_engine\n",
            "pipe\\docker_engine",
        ),
        // A folder of the host that holds the socket.
        (
            "    volumes:\n      - /:/host:ro\n",
            "/:/host:ro (a folder of the host that holds",
        ),
        (
            "    volumes:\n      - /var/run:/var/run\n",
            "/var/run:/var/run (a folder",
        ),
        (
            "    volumes:\n      - /run/:/host-run\n",
            "/run/:/host-run (a folder",
        ),
    ] {
        let checked = run("each", &service(volumes));
        let found = socket(&checked);
        assert_eq!(found.len(), 1, "{volumes}");
        let Outcome::SetUnsafe { value, .. } = &found[0].outcome else {
            panic!("{volumes}: {found:?}");
        };
        assert!(value.contains(said), "{said}: {value}");
        assert!(
            past(&checked).is_empty(),
            "{volumes}: {:?}",
            checked.read_past
        );
    }
}

#[test]
fn a_source_from_a_variable_is_not_assessed_and_never_passed_over() {
    for (volumes, said) in [
        (
            "    volumes:\n      - ${DOCKER_SOCK:-/var/run/docker.sock}:/var/run/docker.sock\n",
            "${DOCKER_SOCK:-/var/run/docker.sock}:/var/run/docker.sock",
        ),
        ("    volumes:\n      - $SOCK:/s\n", "$SOCK:/s"),
        (
            "    volumes:\n      - type: bind\n        source: ${SOCK}\n        target: /s\n",
            "${SOCK}:/s",
        ),
        (
            "    volumes: /var/run/docker.sock:/s\n",
            "not written as a list",
        ),
        ("    volumes:\n      - [a, b]\n", "neither text nor a map"),
    ] {
        let checked = run("variable", &service(volumes));
        let found = socket(&checked);
        assert_eq!(found.len(), 1, "{volumes}");
        assert_eq!(found[0].outcome.name(), "not assessed", "{volumes}");
        let why = format!("{:?}", found[0].outcome);
        assert!(why.contains(said), "{said}: {why}");
        assert!(why.contains("whether it is the Docker socket"), "{why}");
        assert!(checked.evidence.findings.is_empty(), "{volumes}");
        // The rule's own line says it was not assessed, so it is not said a second time as read past.
        assert!(
            past(&checked).is_empty(),
            "{volumes}: {:?}",
            checked.read_past
        );
    }
    // One read as the socket beside one that cannot be read is still a finding.
    let checked = run(
        "both",
        &service(
            "    volumes:\n      - $SOCK:/s\n      - /var/run/docker.sock:/var/run/docker.sock\n",
        ),
    );
    assert_eq!(socket(&checked)[0].outcome.name(), "set, unsafe");
}

#[test]
fn a_mount_is_read_as_what_it_is() {
    let of = |volumes: &str| -> Vec<Mount> {
        let (units, _) = compose::read("compose.yaml", &service(volumes)).expect("it reads");
        assert_eq!(units.len(), 1);
        let doc = sv_yaml::parse(&service(volumes)).expect("it parses");
        let web = doc
            .get("services")
            .and_then(|s| s.get("web"))
            .expect("the service");
        compose::mounts(web, &std::collections::BTreeMap::new())
            .into_iter()
            .map(|(_, _, m)| m)
            .collect()
    };
    assert_eq!(
        of(
            "    volumes:\n      - /var/run/docker.sock:/s\n      - /:/host\n      - $X:/y\n      - ./a:/b\n"
        ),
        [
            Mount::Socket,
            Mount::HoldsSocket,
            Mount::Unclear,
            Mount::Other
        ]
    );
    // Not the socket: a folder beside it, a volume with a name, a target that is the socket's place with another
    // source, a path that only begins like one that holds it, and a folder whose top is a variable.
    for other in [
        "/var/run/app:/app",
        "docker.sock.d:/d",
        "./proxy.sock:/var/run/docker.sock",
        "/runtime:/r",
        // `/var` itself is one of the host's own folders since backlog 0928, and has a rule of its own.
        "/var/www:/host-www",
        "${BASE}/run:/r",
        "/var/run/docker.sock",
    ] {
        assert_eq!(
            of(&format!("    volumes:\n      - {other}\n")),
            [Mount::Other],
            "{other}"
        );
    }
}
