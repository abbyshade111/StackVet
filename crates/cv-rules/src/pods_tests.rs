//! Kubernetes' Pod Security Standards, control by control (backlog 0904). The control for the whole file is
//! [`a_pod_that_meets_the_restricted_level_draws_no_finding`]: each other test changes one thing in that pod.

use crate::defaults::Table;
use crate::outcome::Assessed;
use crate::rules::*;
use crate::{Checked, check};

/// What the restricted level asks of a container, and nothing else.
const GOOD: &str = "{runAsUser: 1000, allowPrivilegeEscalation: false, seccompProfile: {type: RuntimeDefault}, \
                    capabilities: {drop: [ALL]}}";

const LISTS: [&str; 3] = ["containers", "initContainers", "ephemeralContainers"];

fn run(test: &str, manifest: &str) -> Checked {
    let root = sv_frameworks::scratch::Scratch::unmade(format!(
        "cv-rules-pods-{test}-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    std::fs::write(root.join("deploy.yaml"), manifest).unwrap();
    let checked = check(&root, &Table::load().expect("the table of defaults loads"));
    let _ = std::fs::remove_dir_all(&root);
    assert!(
        checked.unread.is_empty(),
        "the manifest was read: {:?}\n{manifest}",
        checked.unread
    );
    checked
}

/// A Deployment of one container `app`, with more in its pod's spec (`pod`), its `securityContext`, and beside that in
/// the container (`more`). Each line of `pod` and `more` is at its own list's indent.
fn deployment(pod: &str, security: &str, more: &str) -> String {
    let indented =
        |text: &str, by: &str| -> String { text.lines().map(|l| format!("{by}{l}\n")).collect() };
    format!(
        "apiVersion: apps/v1\nkind: Deployment\nmetadata:\n  name: web\nspec:\n  template:\n    metadata:\n      \
         labels:\n        app: web\n    spec:\n{}      containers:\n        - name: app\n          image: shop:1\n          \
         securityContext: {security}\n{}",
        indented(pod, "      "),
        indented(more, "          ")
    )
}

/// `GOOD` with one more setting in it, or with one of its own replaced.
fn good_with(setting: &str) -> String {
    GOOD.replacen('{', &format!("{{{setting}, "), 1)
}

fn of<'a>(checked: &'a Checked, rule: &crate::outcome::Rule) -> Vec<&'a Assessed> {
    checked
        .assessed
        .iter()
        .filter(|a| a.rule_id == rule.id)
        .collect()
}

/// The one answer the rule gave, as its outcome's name and everything it said.
fn answer(checked: &Checked, rule: &crate::outcome::Rule) -> (&'static str, String) {
    let all = of(checked, rule);
    assert_eq!(all.len(), 1, "{}: {all:?}", rule.id);
    (all[0].outcome.name(), format!("{:?}", all[0]))
}

fn found_by(checked: &Checked) -> Vec<&str> {
    checked
        .evidence
        .findings
        .iter()
        .map(|f| f.rule_id.as_str())
        .collect()
}

#[test]
fn a_pod_that_meets_the_restricted_level_draws_no_finding() {
    let checked = run("good", &deployment("", GOOD, ""));
    assert!(found_by(&checked).is_empty(), "{:?}", found_by(&checked));
    for rule in [
        &KUBERNETES_ESCALATION,
        &KUBERNETES_NO_SECCOMP,
        &KUBERNETES_CAPABILITIES_KEPT,
        &CONTAINER_ROOT,
    ] {
        assert_eq!(answer(&checked, rule).0, "set, safe", "{}", rule.id);
    }
    assert!(
        checked
            .evidence
            .verified
            .iter()
            .all(|v| v.requirement_ids.is_empty()),
        "none of these is evidence for a requirement: {:?}",
        checked.evidence.verified
    );
}

/// Each control of the standard, broken alone: what is written in the pod, in the `securityContext`, and in the
/// container, the rule that finds it, and what its finding has to name.
#[test]
fn each_control_broken_alone_is_that_rules_finding_and_no_others() {
    let mounts = |path: &str, mode: &str| {
        (
            format!("volumes:\n  - name: v\n    hostPath:\n      path: {path}"),
            format!("volumeMounts:\n  - name: v\n    mountPath: /in\n{mode}"),
        )
    };
    let mut cases: Vec<(String, String, String, &crate::outcome::Rule, &str)> = Vec::new();
    for (path, mode, rule, says) in [
        // The standard forbids each; what one gives decides which rule has it.
        ("/etc", "", &KUBERNETES_HOST_PATH, "the host's settings"),
        (
            "/etc",
            "    readOnly: true\n",
            &KUBERNETES_NODE_FOLDER,
            "/etc, read-only",
        ),
        ("/srv/data", "", &KUBERNETES_NODE_FOLDER, "/srv/data"),
        (
            "/var/run/docker.sock",
            "    readOnly: true\n",
            &KUBERNETES_HOST_PATH,
            "container engine its orders",
        ),
        (
            "/run/containerd/containerd.sock",
            "",
            &KUBERNETES_HOST_PATH,
            "container engine its orders",
        ),
        (
            "/",
            "    readOnly: true\n",
            &KUBERNETES_HOST_PATH,
            "engine's socket",
        ),
        (
            "/home/ana/.ssh",
            "    readOnly: true\n",
            &KUBERNETES_HOST_PATH,
            "SSH keys",
        ),
        (
            "/var",
            "    subPath: lib/kubelet\n",
            &KUBERNETES_HOST_PATH,
            "/var/lib/kubelet",
        ),
    ] {
        let (pod, more) = mounts(path, mode);
        cases.push((pod, GOOD.to_owned(), more, rule, says));
    }
    for (pod, security, more, rule, says) in [
        (
            "",
            "hostCg",
            "hostCgroupNamespace: true",
            &KUBERNETES_PRIVILEGED,
            "hostCgroupNamespace: true",
        ),
        (
            "",
            "seccompProfile: {type: Unconfined}",
            "",
            &KUBERNETES_UNCONFINED,
            "seccompProfile: Unconfined",
        ),
        (
            "",
            "appArmorProfile: {type: Unconfined}",
            "",
            &KUBERNETES_UNCONFINED,
            "appArmorProfile: Unconfined",
        ),
        (
            "",
            "procMount: Unmasked",
            "",
            &KUBERNETES_UNCONFINED,
            "procMount: Unmasked",
        ),
        (
            "",
            "seLinuxOptions: {type: spc_t}",
            "",
            &KUBERNETES_UNCONFINED,
            "seLinuxOptions.type: spc_t",
        ),
        (
            "",
            "",
            "ports:\n  - containerPort: 80\n    hostPort: 80",
            &KUBERNETES_HOST_PORT,
            "`80`",
        ),
        (
            "securityContext:\n  sysctls:\n    - {name: kernel.msgmax, value: \"65536\"}\n    - {name: net.ipv4.tcp_syncookies, value: \"1\"}",
            "",
            "",
            &KUBERNETES_SYSCTLS,
            "`kernel.msgmax`",
        ),
        (
            "",
            "",
            "readinessProbe:\n  httpGet:\n    host: 169.254.169.254\n    port: 80",
            &KUBERNETES_PROBE_HOST,
            "readinessProbe.httpGet.host: 169.254.169.254",
        ),
        (
            "",
            "",
            "lifecycle:\n  preStop:\n    tcpSocket: {host: 10.0.0.1, port: 22}",
            &KUBERNETES_PROBE_HOST,
            "preStop.tcpSocket.host: 10.0.0.1",
        ),
        (
            "",
            "allowPrivilegeEscalation: true",
            "",
            &KUBERNETES_ESCALATION,
            "`true`",
        ),
        (
            "",
            "capabilities: {drop: [NET_RAW]}",
            "",
            &KUBERNETES_CAPABILITIES_KEPT,
            "NET_RAW",
        ),
        (
            "volumes:\n  - name: share\n    nfs: {server: files, path: /all}",
            "",
            "",
            &KUBERNETES_NOT_RESTRICTED,
            "volume `share` of type nfs",
        ),
        (
            "volumes:\n  - name: spare\n    hostPath: {path: /etc}",
            "",
            "",
            &KUBERNETES_NOT_RESTRICTED,
            "which no container mounts",
        ),
        (
            "",
            "cgroupOptions: {mountMode: ReadWrite}",
            "",
            &KUBERNETES_NOT_RESTRICTED,
            "mountMode: ReadWrite",
        ),
    ] {
        let security = match security {
            "" | "hostCg" => GOOD.to_owned(),
            // One of the pod's own settings, replaced where it stands.
            s if s.starts_with("allowPriv") => GOOD.replace("allowPrivilegeEscalation: false", s),
            s if s.starts_with("seccomp") => {
                GOOD.replace("seccompProfile: {type: RuntimeDefault}", s)
            }
            s if s.starts_with("capab") => GOOD.replace("capabilities: {drop: [ALL]}", s),
            s => good_with(s),
        };
        cases.push((pod.to_owned(), security, more.to_owned(), rule, says));
    }
    for (n, (pod, security, more, rule, says)) in cases.iter().enumerate() {
        let manifest = deployment(pod, security, more);
        let checked = run(&format!("each-{n}"), &manifest);
        assert_eq!(found_by(&checked), [rule.id], "{manifest}");
        let said = &checked.evidence.findings[0].description;
        assert!(said.contains(says), "{says}: {said}");
        assert!(
            checked.evidence.findings[0].location.line > 1,
            "the line of the setting, not the file's top: {said}"
        );
    }
}

#[test]
fn a_setting_left_out_is_a_finding_that_names_its_source() {
    let checked = run("missing", &deployment("", "{runAsUser: 1000}", ""));
    assert_eq!(
        found_by(&checked),
        [
            KUBERNETES_ESCALATION.id,
            KUBERNETES_NO_SECCOMP.id,
            KUBERNETES_CAPABILITIES_KEPT.id
        ]
    );
    for finding in &checked.evidence.findings {
        assert!(
            finding.description.contains("https://kubernetes.io/docs/"),
            "{}",
            finding.description
        );
        assert_eq!(finding.severity, sv_core::Severity::Low);
        assert_eq!(finding.confidence, sv_core::Confidence::Medium);
    }
}

#[test]
fn every_list_of_containers_is_read_and_each_is_named_for_what_it_is() {
    for list in LISTS {
        let manifest = format!(
            "apiVersion: v1\nkind: Pod\nmetadata:\n  name: p\nspec:\n  {list}:\n    - name: a\n      image: a:1\n      \
             securityContext: {{privileged: true, runAsUser: 0}}\n      ports:\n        - hostPort: 80\n"
        );
        let checked = run(&format!("list-{list}"), &manifest);
        assert_eq!(
            found_by(&checked),
            [KUBERNETES_PRIVILEGED.id, KUBERNETES_HOST_PORT.id],
            "{list}"
        );
        let name = match list {
            "containers" => "container `a` of Pod `p`",
            "initContainers" => "init container `a` of Pod `p`",
            _ => "ephemeral container `a` of Pod `p`",
        };
        for a in &checked.assessed {
            assert_eq!(a.unit, format!("{name} in deploy.yaml"), "{a:?}");
        }
    }
}

#[test]
fn an_init_container_that_runs_as_root_is_found_and_is_not_asked_how_the_app_runs() {
    let root = sv_frameworks::scratch::Scratch::unmade(format!(
        "cv-rules-pods-init-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    std::fs::write(
        root.join("package.json"),
        r#"{"dependencies":{"express":"^5.1.0"}}"#,
    )
    .unwrap();
    std::fs::write(
        root.join("deploy.yaml"),
        "apiVersion: v1\nkind: Pod\nmetadata:\n  name: p\nspec:\n  initContainers:\n    - name: migrate\n      image: \
         node:22\n      securityContext: {runAsUser: 0}\n  containers:\n    - name: app\n      image: node:22\n      env:\n        \
         - {name: NODE_ENV, value: production}\n      securityContext: {runAsUser: 1000}\n",
    )
    .unwrap();
    let checked = check(&root, &Table::load().unwrap());
    let _ = std::fs::remove_dir_all(&root);
    let env = of(&checked, &NODE_ENV);
    assert_eq!(env.len(), 1, "{env:?}");
    assert_eq!(env[0].outcome.name(), "set, safe", "the app's own: {env:?}");
    let users: Vec<&str> = of(&checked, &CONTAINER_ROOT)
        .iter()
        .map(|a| a.outcome.name())
        .collect();
    assert_eq!(users, ["set, safe", "set, unsafe"]);
}

/// What the credits rest on, and what could make each look right when it is not (ADR-169). Each of these writes the safe
/// setting, and none is credited with it.
#[test]
fn a_safe_setting_that_does_not_take_effect_is_not_credited() {
    for (n, (pod, security, rule)) in [
        // The container's own profile wins over its pod's.
        (
            "securityContext: {seccompProfile: {type: RuntimeDefault}}",
            GOOD.replace("RuntimeDefault", "Unconfined"),
            &KUBERNETES_NO_SECCOMP,
        ),
        // A privileged container has no filter, and can always gain privileges.
        ("", good_with("privileged: true"), &KUBERNETES_NO_SECCOMP),
        ("", good_with("privileged: \"yes\""), &KUBERNETES_ESCALATION),
        (
            "",
            good_with("privileged: true"),
            &KUBERNETES_CAPABILITIES_KEPT,
        ),
        (
            "",
            good_with("privileged: \"{{ .Values.p }}\""),
            &KUBERNETES_NO_SECCOMP,
        ),
        // Dropped, and added back.
        (
            "",
            GOOD.replace("drop: [ALL]", "drop: [ALL], add: [SYS_ADMIN]"),
            &KUBERNETES_CAPABILITIES_KEPT,
        ),
        (
            "",
            GOOD.replace("drop: [ALL]", "drop: [ALL], add: [SYS_ADMIN]"),
            &KUBERNETES_ESCALATION,
        ),
        (
            "",
            GOOD.replace("drop: [ALL]", "drop: [ALL], add: \"{{ .Values.caps }}\""),
            &KUBERNETES_CAPABILITIES_KEPT,
        ),
        // Not the word the standard takes.
        (
            "",
            GOOD.replace("[ALL]", "[all]"),
            &KUBERNETES_CAPABILITIES_KEPT,
        ),
        // A profile cv does not read, and one a template names.
        (
            "",
            GOOD.replace(
                "type: RuntimeDefault",
                "type: Localhost, localhostProfile: allow-everything.json",
            ),
            &KUBERNETES_NO_SECCOMP,
        ),
        (
            "",
            GOOD.replace("RuntimeDefault", "\"{{ .Values.profile }}\""),
            &KUBERNETES_NO_SECCOMP,
        ),
        (
            "",
            GOOD.replace(
                "{type: RuntimeDefault}",
                "{localhostProfile: RuntimeDefault}",
            ),
            &KUBERNETES_NO_SECCOMP,
        ),
        // Written on the pod, where Kubernetes has no such setting.
        (
            "securityContext: {allowPrivilegeEscalation: false}",
            GOOD.replace("allowPrivilegeEscalation: false, ", ""),
            &KUBERNETES_ESCALATION,
        ),
        // Neither on nor off.
        (
            "",
            GOOD.replace("Escalation: false", "Escalation: \"{{ .Values.e }}\""),
            &KUBERNETES_ESCALATION,
        ),
        // On Windows none of the three does anything.
        (
            "os: {name: windows}",
            GOOD.to_owned(),
            &KUBERNETES_ESCALATION,
        ),
    ]
    .into_iter()
    .enumerate()
    {
        let manifest = deployment(pod, &security, "");
        let checked = run(&format!("fooled-{n}"), &manifest);
        assert!(
            of(&checked, rule)
                .iter()
                .all(|a| a.outcome.name() != "set, safe"),
            "{}: {:?}\n{manifest}",
            rule.id,
            of(&checked, rule)
        );
        assert!(
            !checked
                .evidence
                .verified
                .iter()
                .any(|v| v.check_id == rule.id),
            "{manifest}"
        );
    }
}

/// A value `cv` cannot read or cannot judge is not assessed: neither a finding nor passed over.
#[test]
fn what_cannot_be_judged_is_not_assessed() {
    for (n, (pod, security, more, rule, says)) in [
        // A profile with no type is there, so it is not one left out.
        (
            "",
            GOOD.replace("{type: RuntimeDefault}", "{localhostProfile: mine}"),
            "",
            &KUBERNETES_NO_SECCOMP,
            "no type",
        ),
        (
            "",
            GOOD.replace("[ALL]", "[all]"),
            "",
            &KUBERNETES_CAPABILITIES_KEPT,
            "in capitals",
        ),
        (
            "",
            good_with("seLinuxOptions: {type: my_app_t}"),
            "",
            &KUBERNETES_UNCONFINED,
            "my_app_t",
        ),
        (
            "",
            good_with("seLinuxOptions: {role: system_r}"),
            "",
            &KUBERNETES_UNCONFINED,
            "system_r",
        ),
        (
            "",
            good_with("appArmorProfile: {type: Localhost, localhostProfile: mine}"),
            "",
            &KUBERNETES_UNCONFINED,
            "Localhost",
        ),
        (
            "",
            GOOD.to_owned(),
            "ports:\n  - hostPort: \"{{ .Values.port }}\"",
            &KUBERNETES_HOST_PORT,
            ".Values.port",
        ),
        (
            "securityContext:\n  sysctls:\n    - {name: \"{{ .Values.s }}\", value: \"1\"}",
            GOOD.to_owned(),
            "",
            &KUBERNETES_SYSCTLS,
            ".Values.s",
        ),
        (
            "securityContext:\n  sysctls:\n    - {value: \"1\"}",
            GOOD.to_owned(),
            "",
            &KUBERNETES_SYSCTLS,
            "no name",
        ),
    ]
    .into_iter()
    .enumerate()
    {
        let checked = run(&format!("unknown-{n}"), &deployment(pod, &security, more));
        let (outcome, said) = answer(&checked, rule);
        assert_eq!(outcome, "not assessed", "{said}");
        assert!(said.contains(says), "{says}: {said}");
        assert!(found_by(&checked).is_empty(), "{:?}", found_by(&checked));
    }
}

/// What the standard permits is not spoken of.
#[test]
fn what_the_standard_permits_is_no_finding() {
    let checked = run(
        "permitted",
        &deployment(
            "securityContext:\n  sysctls:\n    - {name: net/ipv4/ip_unprivileged_port_start, value: \"80\"}\nvolumes:\n  \
             - name: a\n    emptyDir: {}\n  - name: b\n    configMap: {name: c}\n  - name: c\n    persistentVolumeClaim: \
             {claimName: d}\n  - name: d",
            &GOOD.replace("drop: [ALL]", "drop: [ALL], add: [NET_BIND_SERVICE]"),
            "ports:\n  - containerPort: 80\n    hostPort: 0\nvolumeMounts:\n  - {name: a, mountPath: \
             /tmp}\nlivenessProbe:\n  httpGet: {path: /, port: 80, host: \"\"}",
        ),
    );
    assert!(
        found_by(&checked).is_empty(),
        "{:?}",
        checked.evidence.findings
    );
    assert_eq!(
        answer(&checked, &KUBERNETES_CAPABILITIES_KEPT).0,
        "set, safe"
    );
}

/// AppArmor was set by an annotation on the pod until Kubernetes 1.30, and still may be; it is the container it names
/// that it speaks of.
#[test]
fn an_apparmor_annotation_speaks_of_the_container_it_names() {
    let with = |container: &str| {
        deployment("", GOOD, "").replace(
            "      labels:\n",
            &format!(
                "      annotations:\n        container.apparmor.security.beta.kubernetes.io/{container}: unconfined\n      \
                 labels:\n"
            ),
        )
    };
    let named = run("annotated", &with("app"));
    assert_eq!(found_by(&named), [KUBERNETES_UNCONFINED.id]);
    let another = run("annotated-other", &with("sidecar"));
    assert!(found_by(&another).is_empty(), "{:?}", found_by(&another));
}

#[test]
fn a_list_and_a_replication_controller_are_read() {
    let item = "- apiVersion: v1\n  kind: ReplicationController\n  metadata:\n    name: old\n  spec:\n    template:\n      \
                spec:\n        hostPID: true\n        containers:\n          - name: a\n            image: a:1\n";
    let checked = run(
        "list-kind",
        &format!("apiVersion: v1\nkind: List\nitems:\n{item}"),
    );
    let (outcome, said) = answer(&checked, &KUBERNETES_PRIVILEGED);
    assert_eq!(outcome, "set, unsafe", "{said}");
    assert!(said.contains("ReplicationController `old`"), "{said}");
}

#[test]
fn what_is_still_read_past_is_named_and_what_is_read_is_not() {
    let checked = run(
        "past",
        &deployment(
            "",
            &good_with("readOnlyRootFilesystem: true"),
            "command: [run]\nlifecycle:\n  postStart:\n    exec: {command: [warm-up]}\nports:\n  - containerPort: 80",
        ),
    );
    let past: Vec<&[String]> = checked
        .read_past
        .iter()
        .map(|p| p.settings.as_slice())
        .collect();
    assert_eq!(
        past,
        [&[
            "command".to_owned(),
            "lifecycle.postStart.exec".to_owned(),
            "securityContext.readOnlyRootFilesystem".to_owned()
        ][..]]
    );
}

/// `GOOD`, which drops every capability, adding these back.
fn adding(back: &str) -> String {
    GOOD.replace("drop: [ALL]", &format!("drop: [ALL], add: [{back}]"))
}

/// Dropping every capability and adding back one that the baseline level allows was High, where dropping none was Low
/// (backlog 1083). The restricted level allows only `NET_BIND_SERVICE` back, so it is still a finding.
#[test]
fn adding_back_what_the_baseline_level_allows_is_one_low_finding() {
    for back in [
        "AUDIT_WRITE",
        "CHOWN",
        "DAC_OVERRIDE",
        "FOWNER",
        "FSETID",
        "KILL",
        "MKNOD",
        "SETFCAP",
        "SETGID",
        "SETPCAP",
        "SETUID",
        "SYS_CHROOT",
        // An engine reads these as the first two are read, or refuses them.
        "chown",
        "CAP_CHOWN",
        "NET_BIND_SERVICE, SETUID, SETGID",
    ] {
        let checked = run("back", &deployment("", &adding(back), ""));
        assert_eq!(
            found_by(&checked),
            [KUBERNETES_CAPABILITIES_KEPT.id],
            "{back}"
        );
        let finding = &checked.evidence.findings[0];
        assert_eq!(finding.severity, sv_core::Severity::Low);
        let named = back.trim_start_matches("NET_BIND_SERVICE, ");
        assert!(
            finding
                .description
                .contains(&format!("`ALL, with {named} added back`")),
            "{}",
            finding.description
        );
        assert_eq!(
            answer(&checked, &KUBERNETES_PRIVILEGED).0,
            "not assessed",
            "{back}"
        );
        // None of them undoes this one.
        assert_eq!(
            answer(&checked, &KUBERNETES_ESCALATION).0,
            "set, safe",
            "{back}"
        );
    }
}

/// Names beside, or made to look like, one the baseline level allows (ADR-169).
#[test]
fn a_capability_beyond_the_baseline_level_is_still_high_and_credits_nothing() {
    for back in [
        // Docker gives this one, and the baseline level does not allow it.
        "NET_RAW",
        "CHOWN, SYS_ADMIN",
        "SYS_ADMIN, CHOWN",
        "\"CHOWN,SYS_ADMIN\"",
        "\"CHOWN SYS_ADMIN\"",
        "CHOWNS",
        "CAP_CAP_CHOWN",
        "ALL",
        "CAP_SYS_CHROOT_ADMIN",
    ] {
        let checked = run("beyond", &deployment("", &adding(back), ""));
        assert_eq!(found_by(&checked), [KUBERNETES_PRIVILEGED.id], "{back}");
        assert_eq!(
            checked.evidence.findings[0].severity,
            sv_core::Severity::High
        );
        for rule in [&KUBERNETES_CAPABILITIES_KEPT, &KUBERNETES_ESCALATION] {
            assert_eq!(answer(&checked, rule).0, "not assessed", "{back}");
        }
    }
    let checked = run("beside", &deployment("", &adding("CHOWN, SYS_ADMIN"), ""));
    let said = answer(&checked, &KUBERNETES_PRIVILEGED).1;
    assert!(
        said.contains("add: SYS_ADMIN") && !said.contains("CHOWN"),
        "{said}"
    );
    // One that cannot be read may be any of them.
    let checked = run("unread", &deployment("", &adding("CHOWN, {a: b}"), ""));
    assert!(found_by(&checked).is_empty(), "{:?}", found_by(&checked));
    for rule in [&KUBERNETES_CAPABILITIES_KEPT, &KUBERNETES_ESCALATION] {
        assert_eq!(answer(&checked, rule).0, "not assessed");
    }
}

/// With nothing dropped, what is added is no worse than what is kept, and the finding is of what is kept.
#[test]
fn adding_one_with_nothing_dropped_is_the_finding_it_would_be_without() {
    let added = GOOD.replace("drop: [ALL]", "add: [CHOWN]");
    let checked = run("undropped", &deployment("", &added, ""));
    assert_eq!(found_by(&checked), [KUBERNETES_CAPABILITIES_KEPT.id]);
    assert_eq!(
        answer(&checked, &KUBERNETES_CAPABILITIES_KEPT).0,
        "missing, default unsafe"
    );
}
