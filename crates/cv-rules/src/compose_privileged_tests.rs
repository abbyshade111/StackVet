//! A compose service that is privileged, shares the host's namespaces, or adds capabilities is a finding, a privileged
//! one is never credited as not running as root, and the settings now read are no longer named as read past (backlog
//! 0919). Before, `cv check` named `privileged` among what it read past, had no finding, and credited a service with
//! `user: "1000"` and `privileged: true` as not running as root. Kubernetes's own is `kubernetes_privileged_tests.rs`.

use crate::defaults::Table;
use crate::outcome::Assessed;
use crate::rules::{COMPOSE_PRIVILEGED, CONTAINER_ROOT, KUBERNETES_PRIVILEGED};
use crate::{Checked, check};

fn run(test: &str, files: &[(&str, &str)]) -> Checked {
    let root = sv_frameworks::scratch::Scratch::unmade(format!(
        "cv-rules-compose-privileged-{test}-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    for (name, text) in files {
        std::fs::write(root.join(name), text).unwrap();
    }
    let checked = check(&root, &Table::load().expect("the table of defaults loads"));
    let _ = std::fs::remove_dir_all(&root);
    checked
}

/// One service, `web`, on an image `cv` knows no default user for, run as user 1000, with `settings` added to it.
fn service(settings: &str) -> String {
    format!("services:\n  web:\n    image: shop/web:1.4\n    user: \"1000\"\n{settings}")
}

fn compose(test: &str, settings: &str) -> Checked {
    run(test, &[("compose.yaml", &service(settings))])
}

fn of<'a>(checked: &'a Checked, rule: &str) -> &'a Assessed {
    let all: Vec<&Assessed> = checked
        .assessed
        .iter()
        .filter(|a| a.rule_id == rule)
        .collect();
    assert_eq!(all.len(), 1, "one service: {all:?}");
    all[0]
}

#[test]
fn the_control_a_service_that_asks_for_nothing_of_the_host_has_no_finding_and_keeps_its_credit() {
    // Without this, every "is a finding" below would pass on a rule that finds every service, and every "never
    // credited" on a rule that credits none.
    for (test, settings) in [
        ("control", ""),
        (
            "control-off",
            "    privileged: false\n    pid: \"service:db\"\n    ipc: shareable\n    network_mode: bridge\n    \
             cap_add:\n      - NET_BIND_SERVICE\n      - cap_net_bind_service\n",
        ),
        ("control-spelled-off", "    privileged: \"No\"\n"),
    ] {
        let checked = run(
            test,
            &[(
                "compose.yaml",
                &crate::sample_tests::hardened(&service(settings)),
            )],
        );
        let privileged = of(&checked, COMPOSE_PRIVILEGED.id);
        assert_eq!(privileged.outcome.name(), "not assessed", "{settings}");
        assert!(
            format!("{:?}", privileged.outcome).contains("sets none of"),
            "{privileged:?}"
        );
        assert_eq!(
            of(&checked, CONTAINER_ROOT.id).outcome.name(),
            "set, safe",
            "{settings}"
        );
        assert!(
            checked.evidence.findings.is_empty(),
            "{:?}",
            checked.evidence.findings
        );
    }
}

#[test]
fn a_privileged_service_is_a_finding_and_never_credited_as_not_root() {
    let checked = compose(
        "privileged",
        "    privileged: true\n    pid: host\n    cap_add:\n      - SYS_ADMIN\n      - NET_BIND_SERVICE\n",
    );
    let privileged = of(&checked, COMPOSE_PRIVILEGED.id);
    assert_eq!(privileged.outcome.name(), "set, unsafe", "{privileged:?}");
    let said = format!("{:?}", privileged.outcome);
    for part in ["privileged: true", "pid: host", "cap_add: SYS_ADMIN"] {
        assert!(said.contains(part), "{part}: {said}");
    }
    assert!(
        !said.contains("NET_BIND_SERVICE"),
        "binding a low port is no escalation, and Docker's containers may already: {said}"
    );
    let findings: Vec<_> = checked
        .evidence
        .findings
        .iter()
        .filter(|f| f.rule_id == COMPOSE_PRIVILEGED.id)
        .collect();
    assert_eq!(findings.len(), 1, "{:?}", checked.evidence.findings);
    // The finding points at the line that says `privileged`, and says what to do in the compose file's own words.
    assert_eq!(
        (
            findings[0].location.file.as_str(),
            findings[0].location.line
        ),
        ("compose.yaml", 5)
    );
    assert!(
        findings[0].fix.contains("privileged: true"),
        "{}",
        findings[0].fix
    );
    // `user: "1000"` alone is credited (the control); privileged, it is not.
    let root = of(&checked, CONTAINER_ROOT.id);
    assert_eq!(root.outcome.name(), "not assessed", "{root:?}");
    assert!(
        format!("{:?}", root.outcome).contains("the service is privileged (compose.yaml line 5)"),
        "{root:?}"
    );
    assert!(
        checked.evidence.verified.is_empty(),
        "no credit of any kind: {:?}",
        checked.evidence.verified
    );
}

#[test]
fn each_escalation_alone_is_a_finding() {
    for (settings, said) in [
        ("    privileged: true\n", "privileged: true"),
        ("    privileged: True\n", "privileged: True"),
        ("    privileged: \"yes\"\n", "privileged: yes"),
        ("    privileged: on\n", "privileged: on"),
        ("    cap_add:\n      - SYS_ADMIN\n", "cap_add: SYS_ADMIN"),
        ("    cap_add: [ALL]\n", "cap_add: ALL"),
        (
            "    cap_add: [\"CAP_NET_ADMIN\"]\n",
            "cap_add: CAP_NET_ADMIN",
        ),
        ("    pid: host\n", "pid: host"),
        ("    ipc: host\n", "ipc: host"),
        ("    network_mode: host\n", "network_mode: host"),
    ] {
        let checked = compose("one", settings);
        let privileged = of(&checked, COMPOSE_PRIVILEGED.id);
        assert_eq!(privileged.outcome.name(), "set, unsafe", "{settings}");
        assert!(
            format!("{:?}", privileged.outcome).contains(said),
            "{said}: {privileged:?}"
        );
        assert_eq!(
            checked
                .evidence
                .findings
                .iter()
                .filter(|f| f.rule_id == COMPOSE_PRIVILEGED.id)
                .count(),
            1,
            "{settings}"
        );
    }
}

#[test]
fn a_user_from_the_dockerfile_is_not_credited_either_and_a_root_user_is_still_a_finding() {
    // The user comes from the Dockerfile the service is built from: still no credit while the service is privileged.
    let built = "services:\n  web:\n    build: .\n    privileged: true\n";
    let dockerfile = "FROM python:3.12-slim\nUSER 1000\n";
    let checked = run(
        "built-control",
        &[
            ("compose.yaml", "services:\n  web:\n    build: .\n"),
            ("Dockerfile", dockerfile),
        ],
    );
    assert_eq!(of(&checked, CONTAINER_ROOT.id).outcome.name(), "set, safe");
    let checked = run(
        "built",
        &[("compose.yaml", built), ("Dockerfile", dockerfile)],
    );
    assert_eq!(
        of(&checked, CONTAINER_ROOT.id).outcome.name(),
        "not assessed"
    );
    // A privileged service that is also root keeps both findings: "never credited" takes no finding away.
    let checked = run(
        "root",
        &[(
            "compose.yaml",
            "services:\n  web:\n    image: shop/web:1.4\n    user: root\n    privileged: true\n",
        )],
    );
    assert_eq!(
        of(&checked, CONTAINER_ROOT.id).outcome.name(),
        "set, unsafe"
    );
    assert_eq!(
        of(&checked, COMPOSE_PRIVILEGED.id).outcome.name(),
        "set, unsafe"
    );
}

#[test]
fn a_value_from_a_variable_is_not_assessed_and_never_read_as_off() {
    for (settings, said, root) in [
        (
            "    privileged: ${PRIVILEGED:-false}\n",
            "privileged: ${PRIVILEGED:-false}",
            "not assessed",
        ),
        (
            "    privileged: maybe\n",
            "privileged: maybe",
            "not assessed",
        ),
        ("    pid: ${PID_MODE}\n", "pid: ${PID_MODE}", "set, safe"),
        (
            "    network_mode: ${MODE}\n",
            "network_mode: ${MODE}",
            "set, safe",
        ),
        (
            "    cap_add:\n      - ${CAP}\n",
            "cap_add: ${CAP}",
            "set, safe",
        ),
        (
            "    cap_add: SYS_ADMIN\n",
            "cap_add: SYS_ADMIN",
            "set, safe",
        ),
    ] {
        let checked = compose("variable", settings);
        let privileged = of(&checked, COMPOSE_PRIVILEGED.id);
        assert_eq!(privileged.outcome.name(), "not assessed", "{settings}");
        let why = format!("{:?}", privileged.outcome);
        assert!(why.contains(said), "{said}: {why}");
        assert!(
            !why.contains("sets none of"),
            "it does set one, in a way cv cannot read: {why}"
        );
        // Only `privileged` itself takes the credit for the user away, as for Kubernetes.
        assert_eq!(
            of(&checked, CONTAINER_ROOT.id).outcome.name(),
            root,
            "{settings}"
        );
    }
    // One read as on beside one that cannot be read is still a finding.
    let checked = compose("both", "    privileged: ${P}\n    pid: host\n");
    assert_eq!(
        of(&checked, COMPOSE_PRIVILEGED.id).outcome.name(),
        "set, unsafe"
    );
    assert_eq!(
        of(&checked, CONTAINER_ROOT.id).outcome.name(),
        "not assessed"
    );
}

#[test]
fn the_settings_now_read_are_not_named_as_read_past_and_the_rest_still_are() {
    let checked = compose(
        "read-past",
        "    privileged: true\n    cap_add: [SYS_ADMIN]\n    pid: host\n    ipc: host\n    network_mode: host\n    \
         volumes:\n      - ./data:/data\n    sysctls:\n      net.core.somaxconn: 1024\n",
    );
    let past: Vec<(&str, &[String])> = checked
        .read_past
        .iter()
        .map(|p| (p.part.as_str(), p.settings.as_slice()))
        .collect();
    // A mount that is not the Docker socket (backlog 0920) and `sysctls` (left without a rule by backlog 0921) have
    // no rule, and are still said so.
    assert_eq!(
        past,
        [(
            "compose service `web`",
            &["volumes: ./data:/data".to_owned(), "sysctls".to_owned()][..]
        )]
    );
}

#[test]
fn each_layer_has_its_own_rule() {
    let manifest = "apiVersion: v1\nkind: Pod\nmetadata:\n  name: p\nspec:\n  containers:\n    - name: a\n      \
                    image: shop/web:1.4\n      securityContext:\n        privileged: true\n";
    let checked = run(
        "layers",
        &[
            ("compose.yaml", &service("    privileged: true\n")),
            ("deploy.yaml", manifest),
        ],
    );
    let compose = of(&checked, COMPOSE_PRIVILEGED.id);
    assert!(
        compose.unit.contains("compose service `web`"),
        "{compose:?}"
    );
    let kubernetes = of(&checked, KUBERNETES_PRIVILEGED.id);
    assert!(kubernetes.unit.contains("container `a`"), "{kubernetes:?}");
    assert_eq!(compose.outcome.name(), "set, unsafe");
    assert_eq!(kubernetes.outcome.name(), "set, unsafe");
}
