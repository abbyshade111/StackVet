//! A setting spelled another way is read as the program that obeys it reads it (23 December 2026). Kubernetes takes
//! `True`, `yes`, and `on` for true, and Docker takes `USER "root"` and `USER 00` for root; `cv` read only `true`,
//! `root`, and `0`, so `privileged: True` was reported as "sets none of `privileged`…" with the container credited
//! as not running as root, and `USER "root"` was "set, safe". Reproduced that day against `cv check`. A credit that
//! the file does not establish is the worst thing a checker can give, so each spelling here must be a finding or not
//! assessed, never a credit.

use crate::defaults::Table;
use crate::outcome::Assessed;
use crate::rules::{CONTAINER_ROOT, KUBERNETES_PRIVILEGED};
use crate::{Checked, check};

fn run(test: &str, name: &str, text: &str) -> Checked {
    let root = sv_frameworks::scratch::Scratch::unmade(format!(
        "cv-rules-spellings-{test}-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    std::fs::write(root.join(name), text).unwrap();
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
    assert_eq!(all.len(), 1, "one unit: {all:?}");
    all[0]
}

fn manifest(pod: &str, security: &str) -> String {
    format!(
        "apiVersion: apps/v1\nkind: Deployment\nmetadata:\n  name: web\nspec:\n  template:\n    spec:\n{pod}      \
         containers:\n        - name: app\n          image: nginx:1.27\n          securityContext:\n            \
         runAsUser: 1000\n{security}"
    )
}

#[test]
fn the_control_a_container_with_a_user_and_nothing_else_is_credited_as_not_root() {
    // Without this, every "never credited" below would pass on a rule that credits nothing.
    let checked = run("control", "deploy.yaml", &manifest("", ""));
    assert_eq!(of(&checked, CONTAINER_ROOT.id).outcome.name(), "set, safe");
    let checked = run(
        "control-off",
        "deploy.yaml",
        &manifest("      hostNetwork: No\n", "            privileged: False\n"),
    );
    assert_eq!(of(&checked, CONTAINER_ROOT.id).outcome.name(), "set, safe");
    assert_eq!(
        of(&checked, KUBERNETES_PRIVILEGED.id).outcome.name(),
        "not assessed"
    );
}

#[test]
fn privileged_in_any_spelling_kubernetes_reads_as_true_is_a_finding_and_never_a_credit() {
    for spelling in [
        "true", "True", "TRUE", "yes", "Yes", "YES", "on", "On", "ON", "y", "Y",
    ] {
        let checked = run(
            "privileged",
            "deploy.yaml",
            &manifest("", &format!("            privileged: {spelling}\n")),
        );
        let privileged = of(&checked, KUBERNETES_PRIVILEGED.id);
        assert_eq!(
            privileged.outcome.name(),
            "set, unsafe",
            "privileged: {spelling}: {privileged:?}"
        );
        assert!(
            format!("{:?}", privileged.outcome).contains(&format!("privileged: {spelling}")),
            "it is said as the file writes it: {privileged:?}"
        );
        assert_eq!(
            of(&checked, CONTAINER_ROOT.id).outcome.name(),
            "not assessed",
            "privileged: {spelling} was credited as not root"
        );
    }
}

#[test]
fn a_host_namespace_in_any_spelling_kubernetes_reads_as_true_is_a_finding() {
    for namespace in ["hostNetwork", "hostPID", "hostIPC"] {
        for spelling in ["True", "yes", "ON"] {
            let checked = run(
                "namespace",
                "deploy.yaml",
                &manifest(&format!("      {namespace}: {spelling}\n"), ""),
            );
            let found = of(&checked, KUBERNETES_PRIVILEGED.id);
            assert_eq!(
                found.outcome.name(),
                "set, unsafe",
                "{namespace}: {spelling}: {found:?}"
            );
        }
    }
}

#[test]
fn a_setting_that_reads_neither_as_on_nor_as_off_is_never_said_to_be_unset_and_never_credited() {
    let checked = run(
        "unclear",
        "deploy.yaml",
        &manifest("", "            privileged: maybe\n"),
    );
    let privileged = of(&checked, KUBERNETES_PRIVILEGED.id);
    assert_eq!(privileged.outcome.name(), "not assessed", "{privileged:?}");
    let said = format!("{:?}", privileged.outcome);
    assert!(
        said.contains("privileged: maybe") && !said.contains("sets none"),
        "{said}"
    );
    assert_eq!(
        of(&checked, CONTAINER_ROOT.id).outcome.name(),
        "not assessed"
    );
}

#[test]
fn run_as_non_root_counts_in_any_spelling_kubernetes_reads_as_true() {
    let text = "apiVersion: v1\nkind: Pod\nmetadata:\n  name: web\nspec:\n  containers:\n    - name: app\n      \
                image: nginx:1.27\n      securityContext:\n        runAsNonRoot: True\n";
    let checked = run("nonroot", "pod.yaml", text);
    assert_eq!(of(&checked, CONTAINER_ROOT.id).outcome.name(), "set, safe");
    let checked = run("nonroot-off", "pod.yaml", &text.replace("True", "False"));
    assert_eq!(
        of(&checked, CONTAINER_ROOT.id).outcome.name(),
        "not assessed"
    );
}

#[test]
fn a_dockerfile_user_that_docker_reads_as_root_is_never_credited() {
    for user in [
        "root",
        "0",
        "\"root\"",
        "'root'",
        "00",
        "\"0\"",
        "0:0",
        "\"root\":staff",
        "+0",
    ] {
        let checked = run(
            "user",
            "Dockerfile",
            &format!("FROM alpine:3.20\nUSER {user}\nCMD [\"sh\"]\n"),
        );
        let root = of(&checked, CONTAINER_ROOT.id);
        assert_eq!(root.outcome.name(), "set, unsafe", "USER {user}: {root:?}");
    }
    // The control: a user that is not root is still credited, quoted or not.
    for user in ["1000", "app", "\"app\"", "1000:1000", "node"] {
        let checked = run(
            "user-control",
            "Dockerfile",
            &format!("FROM alpine:3.20\nUSER {user}\nCMD [\"sh\"]\n"),
        );
        let root = of(&checked, CONTAINER_ROOT.id);
        assert_eq!(root.outcome.name(), "set, safe", "USER {user}: {root:?}");
    }
}

#[test]
fn a_user_cv_cannot_read_as_a_name_or_a_number_is_not_assessed() {
    for user in ["\"ro\"ot\"", "ro\\ot", "$(id -u)"] {
        let checked = run(
            "user-odd",
            "Dockerfile",
            &format!("FROM alpine:3.20\nUSER {user}\nCMD [\"sh\"]\n"),
        );
        let root = of(&checked, CONTAINER_ROOT.id);
        assert_eq!(root.outcome.name(), "not assessed", "USER {user}: {root:?}");
    }
}

#[test]
fn a_compose_user_that_is_root_under_another_spelling_is_never_credited() {
    for user in ["\"0\"", "\"00\"", "root", "\"0:0\""] {
        let checked = run(
            "compose",
            "compose.yaml",
            &format!("services:\n  web:\n    image: nginx:1.27\n    user: {user}\n"),
        );
        let root = of(&checked, CONTAINER_ROOT.id);
        assert_eq!(root.outcome.name(), "set, unsafe", "user: {user}: {root:?}");
    }
}
