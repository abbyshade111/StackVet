//! A Kubernetes container that is privileged, shares the host's namespaces, or adds capabilities is a finding, a
//! privileged one is never credited as not running as root, and the settings `cv` reads past are named (backlog 0849).
//! Before, a pod with `runAsUser: 1000` and `privileged: true` was credited as not running as root and nothing said
//! that it was privileged.

use crate::defaults::Table;
use crate::outcome::Assessed;
use crate::rules::{CONTAINER_ROOT, KUBERNETES_PRIVILEGED};
use crate::{Checked, check};

fn run(test: &str, manifest: &str) -> Checked {
    let root = sv_frameworks::scratch::Scratch::unmade(format!(
        "cv-rules-k8s-{test}-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    std::fs::write(root.join("deploy.yaml"), manifest).unwrap();
    let checked = check(&root, &Table::load().expect("the table of defaults loads"));
    let _ = std::fs::remove_dir_all(&root);
    checked
}

fn of<'a>(checked: &'a Checked, rule: &str) -> &'a Assessed {
    let all: Vec<&Assessed> = checked
        .assessed
        .iter()
        .filter(|a| a.rule_id == rule)
        .collect();
    assert_eq!(all.len(), 1, "one container: {all:?}");
    all[0]
}

const PRIVILEGED: &str = "apiVersion: apps/v1\nkind: Deployment\nmetadata:\n  name: web\nspec:\n  template:\n    spec:\n      \
hostPID: true\n      containers:\n        - name: app\n          image: node:22\n          ports:\n            - containerPort: 3000\n          \
securityContext:\n            runAsUser: 1000\n            privileged: true\n            readOnlyRootFilesystem: true\n            \
capabilities:\n              add: [\"SYS_ADMIN\", \"NET_BIND_SERVICE\"]\n";

#[test]
fn a_privileged_container_is_a_finding_and_never_credited_as_not_root() {
    let checked = run("privileged", PRIVILEGED);
    let privileged = of(&checked, KUBERNETES_PRIVILEGED.id);
    assert_eq!(privileged.outcome.name(), "set, unsafe", "{privileged:?}");
    let said = format!("{:?}", privileged.outcome);
    for part in [
        "privileged: true",
        "hostPID: true",
        "capabilities.add: SYS_ADMIN",
    ] {
        assert!(said.contains(part), "{part}: {said}");
    }
    assert!(
        !said.contains("NET_BIND_SERVICE"),
        "binding a low port is no escalation: {said}"
    );
    assert!(
        checked
            .evidence
            .findings
            .iter()
            .any(|f| f.rule_id == KUBERNETES_PRIVILEGED.id),
        "{:?}",
        checked.evidence.findings
    );
    // runAsUser 1000 alone would be credited; privileged, it is not.
    assert_eq!(
        of(&checked, CONTAINER_ROOT.id).outcome.name(),
        "not assessed"
    );
}

#[test]
fn each_escalation_alone_is_a_finding() {
    for (pod, container) in [
        ("hostNetwork: true\n      ", ""),
        ("hostIPC: true\n      ", ""),
        (
            "",
            "          securityContext:\n            capabilities:\n              add: [\"NET_ADMIN\"]\n",
        ),
        (
            "",
            "          securityContext:\n            privileged: true\n",
        ),
    ] {
        let manifest = format!(
            "apiVersion: v1\nkind: Pod\nmetadata:\n  name: p\nspec:\n  {}containers:\n    - name: a\n      image: node:22\n{}",
            pod.replace("\n      ", "\n  "),
            container
                .replace("          ", "      ")
                .replace("            ", "        "),
        );
        let checked = run("one", &manifest);
        assert_eq!(
            of(&checked, KUBERNETES_PRIVILEGED.id).outcome.name(),
            "set, unsafe",
            "{manifest}"
        );
    }
}

#[test]
fn none_written_is_not_assessed_and_root_is_as_before() {
    let checked = run(
        "plain",
        "apiVersion: v1\nkind: Pod\nmetadata:\n  name: p\nspec:\n  containers:\n    - name: a\n      image: node:22\n      \
securityContext:\n        runAsUser: 1000\n        privileged: false\n",
    );
    assert_eq!(
        of(&checked, KUBERNETES_PRIVILEGED.id).outcome.name(),
        "not assessed"
    );
    assert_eq!(of(&checked, CONTAINER_ROOT.id).outcome.name(), "set, safe");
}

#[test]
fn the_settings_read_past_are_named() {
    let checked = run(
        "read-past",
        &PRIVILEGED.replace(
            "      hostPID: true\n",
            "      hostPID: true\n      securityContext:\n        fsGroup: 2000\n",
        ),
    );
    let parts: Vec<(&str, &[String])> = checked
        .read_past
        .iter()
        .map(|p| (p.part.as_str(), p.settings.as_slice()))
        .collect();
    assert_eq!(
        parts,
        [
            (
                "the pod of Deployment `web`",
                &["securityContext.fsGroup".to_owned()][..]
            ),
            (
                "container `app` of Deployment `web`",
                // `ports` is read since backlog 0904, for a port opened on the node.
                &["securityContext.readOnlyRootFilesystem".to_owned()][..]
            ),
        ],
    );
}
