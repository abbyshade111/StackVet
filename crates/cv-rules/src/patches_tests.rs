//! Patches written inside a `kustomization.yaml`, and patches that are lists of changes (backlog 1037): what each writes out
//! unsafe is a finding on its own line, and nothing else is said of it.

use crate::defaults::Table;
use crate::unit::Layer;
use crate::{Checked, check};
use sv_core::Confidence;
use sv_frameworks::scratch::Scratch;

fn checked(files: &[(&str, &str)]) -> Checked {
    let folder = Scratch::new("cv-patches");
    for (name, text) in files {
        let path = folder.path().join(name);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }
    check(folder.path(), &Table::load().unwrap())
}

/// Each finding: its rule, file, and line.
fn found(checked: &Checked) -> Vec<String> {
    let mut all: Vec<String> = checked
        .evidence
        .findings
        .iter()
        .map(|f| format!("{} {}:{}", f.rule_id, f.location.file, f.location.line))
        .collect();
    all.sort_unstable();
    all
}

/// The findings of an overlay that holds `text` alone, and that nothing in it earned a credit.
fn of(text: &str) -> Vec<String> {
    let read = checked(&[("k/kustomization.yaml", text)]);
    assert!(read.evidence.verified.is_empty(), "{text}");
    for finding in &read.evidence.findings {
        assert_eq!(finding.confidence, Confidence::Medium, "{text}");
        assert!(
            finding.description.contains("what is deployed may differ"),
            "{}",
            finding.description
        );
    }
    found(&read)
}

/// The names of what the findings are about.
fn about(text: &str) -> Vec<String> {
    let read = checked(&[("k/kustomization.yaml", text)]);
    let assessed = read.assessed.iter();
    let mut names: Vec<String> = assessed
        .map(|a| a.unit.split(" in ").next().unwrap_or_default().to_owned())
        .collect();
    names.sort_unstable();
    names.dedup();
    names
}

const MANIFEST: &str = "patches:
  - target: {kind: Deployment, name: web}
    patch: |-
      # A note.
      apiVersion: apps/v1
      kind: Deployment
      metadata:
        name: not-important
      spec:
        template:
          spec:
            hostNetwork: true
            containers:
              - name: app
                securityContext:
                  privileged: true
";

const PRIVILEGED: &str = "cv.kubernetes-privileged";

#[test]
fn a_manifest_s_patch_written_in_the_overlay_is_found_on_its_own_line() {
    let expected = |lines: &[usize]| -> Vec<String> {
        lines
            .iter()
            .map(|line| format!("{PRIVILEGED} k/kustomization.yaml:{line}"))
            .collect()
    };
    let one = of(MANIFEST);
    assert!(
        one.contains(&expected(&[16])[0]) || one.contains(&expected(&[12])[0]),
        "{one:?}"
    );
    // The older list holds the text itself, or the name of a file.
    let older = "patchesStrategicMerge:
- |-
  apiVersion: v1
  kind: Pod
  metadata: {name: web}
  spec:
    hostPID: true
    containers: [{name: app}]
";
    assert_eq!(of(older), expected(&[7]));
    // The name is what it is laid over, and not what the patch calls itself.
    let names = about(MANIFEST);
    assert!(
        names.contains(&"container `app` of Deployment `web`".to_owned()),
        "{names:?}"
    );
    assert!(
        !names.iter().any(|n| n.contains("not-important")),
        "{names:?}"
    );
}

/// One change, as each way of writing the patch has it.
fn change(op: &str, path: &str, value: &str) -> String {
    format!(
        "patches:\n  - target: {{kind: Deployment, name: web}}\n    patch: |-\n      - op: {op}\n        path: {path}\n        \
         value: {value}\n"
    )
}

#[test]
fn a_change_that_writes_an_unsafe_setting_is_found() {
    let pod = "/spec/template/spec";
    let app = format!("{pod}/containers/0/securityContext");
    for (op, path, value) in [
        ("add", format!("{pod}/hostNetwork"), "true"),
        ("replace", format!("{pod}/hostNetwork"), "true"),
        ("replace", format!("{app}/privileged"), "true"),
        ("add", app.clone(), "{privileged: true}"),
        ("add", format!("{app}/capabilities/add/-"), "SYS_ADMIN"),
        (
            "add",
            format!("{pod}/containers/-"),
            "{name: b, securityContext: {privileged: true}}",
        ),
        (
            "replace",
            format!("{pod}/containers"),
            "[{name: b, securityContext: {privileged: true}}]",
        ),
        (
            "replace",
            "/spec".to_owned(),
            "{template: {spec: {hostIPC: true, containers: [{name: a}]}}}",
        ),
    ] {
        let text = change(op, &path, value);
        let line = format!("{PRIVILEGED} k/kustomization.yaml:6");
        assert_eq!(of(&text), [line], "{text}");
    }
    let names = about(&change("add", &format!("{app}/privileged"), "true"));
    assert!(
        names.contains(&"container `containers/0` of Deployment `web`".to_owned()),
        "{names:?}"
    );
}

#[test]
fn a_change_that_writes_nothing_unsafe_is_not_found() {
    let at = "/spec/template/spec";
    for (op, path, value) in [
        ("add", format!("{at}/hostNetwork"), "false"),
        (
            "add",
            format!("{at}/containers/0/securityContext/runAsUser"),
            "1000",
        ),
        // Of another object, or another place.
        (
            "add",
            "/metadata/annotations/hostNetwork".to_owned(),
            "true",
        ),
        ("add", "/spec/replicas".to_owned(), "3"),
        ("add", "/spec/hostNetwork".to_owned(), "true"),
        // Nothing is written by these.
        ("test", format!("{at}/hostNetwork"), "true"),
        ("remove", format!("{at}/hostNetwork"), "true"),
    ] {
        let text = change(op, &path, value);
        assert_eq!(of(&text), [""; 0], "{text}");
    }
}

/// Changes to one place are taken in their order.
#[test]
fn the_last_change_to_a_place_is_the_one_that_counts() {
    let at = "/spec/template/spec";
    let list = |changes: &[&str]| {
        let changes: Vec<String> = changes
            .iter()
            .map(|c| format!("      - {{{c}}}\n"))
            .collect();
        format!(
            "patches:\n  - target: {{kind: Deployment}}\n    patch: |\n{}",
            changes.concat()
        )
    };
    let on = format!("op: add, path: {at}/hostPID, value: true");
    let off = format!("op: replace, path: {at}/hostPID, value: false");
    let gone = format!("op: remove, path: {at}/hostPID");
    assert_eq!(of(&list(&[&on])).len(), 1);
    assert_eq!(of(&list(&[&on, &off])), [""; 0]);
    assert_eq!(of(&list(&[&on, &gone])), [""; 0]);
    assert_eq!(of(&list(&[&off, &on])).len(), 1);
    // Two added at one place are two, and each stays.
    let first = format!(
        "op: add, path: {at}/containers/0, value: {{name: a, securityContext: {{privileged: true}}}}"
    );
    let second = format!("op: add, path: {at}/containers/0, value: {{name: b}}");
    let both = list(&[&first, &second]);
    assert_eq!(of(&both).len(), 1, "{both}");
    // And what is then changed at that place is of the later one.
    let last = format!(
        "op: replace, path: {at}/containers/0/securityContext, value: {{privileged: true}}"
    );
    let read = checked(&[("k/kustomization.yaml", &list(&[&second, &last]))]);
    assert!(
        read.evidence
            .findings
            .iter()
            .all(|f| f.description.contains("`b`")),
        "{:?}",
        read.evidence.findings
    );
    // One list written whole and then added to.
    let whole = format!("op: add, path: {at}/containers, value: [{{name: a}}]");
    let inside =
        format!("op: add, path: {at}/containers/0/securityContext/privileged, value: true");
    assert_eq!(of(&list(&[&whole, &inside])).len(), 1);
}

#[test]
fn a_list_of_changes_is_read_however_it_is_written() {
    let change = r#"{"op": "add", "path": "/spec/template/spec/hostPID", "value": true}"#;
    let quoted = change.replace('"', "\\\"");
    for (text, line) in [
        (
            format!("patches:\n- target: {{kind: Deployment}}\n  patch: '[{change}]'\n"),
            3,
        ),
        (
            format!("patches:\n- target: {{kind: Deployment}}\n  patch: \"[{quoted}]\"\n"),
            3,
        ),
        (
            format!("patches:\n- target: {{kind: Deployment}}\n  patch: \"[\\n{quoted}\\n]\"\n"),
            3,
        ),
        (
            format!(
                "patches:\n- target: {{kind: Deployment}}\n  patch: |-\n\n    [\n      {change}\n    ]\n"
            ),
            6,
        ),
        (
            format!("patches:\n- target: {{kind: Deployment}}\n  patch: >-\n    [{change}]\n"),
            4,
        ),
        (
            format!(
                "patchesJson6902:\n- target: {{kind: Deployment, name: web}}\n  patch: |-\n    [{change}]\n"
            ),
            4,
        ),
    ] {
        assert_eq!(
            of(&text),
            [format!("{PRIVILEGED} k/kustomization.yaml:{line}")],
            "{text}"
        );
    }
}

/// What it is laid over may be named by a pattern, by its labels, or by its name alone: the path says what it can be.
#[test]
fn what_a_patch_is_laid_over_is_told_by_its_target_or_its_path() {
    let of_kind = |target: &str, path: &str| {
        format!(
            "patches:\n- {target}patch: |-\n    - {{op: add, path: {path}/containers/0/securityContext/privileged, value: true}}\n"
        )
    };
    let template = "/spec/template/spec";
    for (target, path, name) in [
        (
            "target: {kind: DaemonSet, name: logs}\n  ",
            template,
            "DaemonSet `logs`",
        ),
        (
            "target: {kind: Deployment|StatefulSet}\n  ",
            template,
            "workload `*`",
        ),
        (
            "target: {labelSelector: app=web}\n  ",
            template,
            "workload `*`",
        ),
        ("target: {name: web}\n  ", "/spec", "Pod `web`"),
        (
            "target: {name: web}\n  ",
            "/spec/jobTemplate/spec/template/spec",
            "CronJob `web`",
        ),
        (
            "target: {kind: CronJob}\n  ",
            "/spec/jobTemplate/spec/template/spec",
            "CronJob `*`",
        ),
    ] {
        let text = of_kind(target, path);
        assert_eq!(of(&text).len(), 1, "{text}");
        let name = format!("container `containers/0` of {name}");
        assert!(about(&text).contains(&name), "{name}: {:?}", about(&text));
    }
    // The same for a piece of a manifest, whose own kind says nothing once it has a target.
    for (target, spec, name) in [
        (
            "name: web",
            "template: {spec: {hostPID: true}}",
            "workload `web`",
        ),
        (
            "kind: Deployment|Job",
            "template: {spec: {hostPID: true}}",
            "workload `*`",
        ),
        ("name: web", "hostPID: true", "Pod `web`"),
        (
            "name: web",
            "schedule: x, jobTemplate: {spec: {template: {spec: {hostPID: true}}}}",
            "CronJob `web`",
        ),
    ] {
        let text = format!(
            "patches:\n- target: {{{target}}}\n  patch: |-\n    {{apiVersion: v1, kind: Nope, metadata: {{name: nope}}, spec: \
             {{{spec}}}}}\n"
        );
        assert_eq!(of(&text).len(), 1, "{text}");
        let name = format!("container `*` of {name}");
        assert!(about(&text).contains(&name), "{name}: {:?}", about(&text));
    }
    // One of a kind that runs nothing, whatever its path says.
    assert_eq!(
        of(&of_kind("target: {kind: Rollout}\n  ", template)),
        [""; 0]
    );
}

#[test]
fn a_list_of_changes_in_a_file_of_its_own_is_read_there() {
    let json = r#"[
  {"op": "test", "path": "/kind", "value": "Deployment"},
  {"op": "add", "path": "/spec/template/spec/hostPID", "value": true}
]"#;
    let yaml = "# A note.\n---\n- op: add\n  path: /spec/template/spec/hostPID\n  value: true\n";
    // One that holds the two words a manifest is known by.
    let words = "- op: add\n  path: /spec/template/spec/hostPID\n  value: true\n- op: add\n  path: /spec/x\n  value: {apiVersion: v1, \
                 kind: Pod}\n";
    for (name, text, line) in [
        ("p.json", json, 3),
        ("p.yaml", yaml, 5),
        ("p.yaml", words, 3),
    ] {
        let overlay =
            format!("patches:\n- path: {name}\n  target: {{kind: Deployment, name: web}}\n");
        let read = checked(&[
            ("k/kustomization.yaml", &overlay),
            (&format!("k/{name}"), text),
        ]);
        assert_eq!(
            found(&read),
            [format!("{PRIVILEGED} k/{name}:{line}")],
            "{text}"
        );
        assert_eq!(
            read.read,
            [
                (Layer::Kustomization, "k/kustomization.yaml".to_owned()),
                (Layer::KustomizePatch, format!("k/{name}"))
            ]
        );
        assert!(read.evidence.verified.is_empty() && read.unread.is_empty());
    }
    // Named by two overlays for the same thing, it is one finding.
    let overlay = "patches:\n- path: ../p.yaml\n  target: {kind: Deployment, name: web}\n";
    let read = checked(&[
        ("k/a/kustomization.yaml", overlay),
        ("k/b/kustomization.yaml", overlay),
        ("k/p.yaml", yaml),
    ]);
    assert_eq!(found(&read), [format!("{PRIVILEGED} k/p.yaml:5")]);
}

#[test]
fn a_patch_that_cannot_be_read_is_said() {
    for (patch, why) in [
        ("|-\n    - {op: add}\n", "an `op` and a `path`"),
        ("|-\n    a: [\n", "not YAML"),
        ("{op: add}\n", "not written as text"),
    ] {
        let text = format!("patches:\n- target: {{kind: Deployment}}\n  patch: {patch}");
        let read = checked(&[("k/kustomization.yaml", &text)]);
        let said = read
            .in_part
            .iter()
            .find(|p| p.part == "a patch written in it");
        let said = said.unwrap_or_else(|| panic!("{text}: {:?}", read.in_part));
        assert!(said.why.contains(why), "{}", said.why);
        assert_eq!(said.line, 3, "{text}");
    }
    let overlay = "patches:\n- path: p.json\n";
    let read = checked(&[
        ("k/kustomization.yaml", overlay),
        ("k/p.json", "[{\"op\": 1}"),
    ]);
    assert_eq!(read.unread.len(), 1, "{:?}", read.unread);
}

/// What a patch marks to be taken out is not there once it is applied, in a file or in the overlay.
#[test]
fn what_a_patch_takes_out_is_not_found() {
    let patch = |mark: &str| {
        format!(
            "apiVersion: apps/v1\nkind: Deployment\nmetadata: {{name: web}}\nspec: {{template: {{spec: {{containers: [{{name: app, \
             securityContext: {{privileged: true}}{mark}}}]}}}}}}\n"
        )
    };
    for (mark, count) in [("", 1), (", $patch: delete", 0), (", $patch: replace", 1)] {
        let text = patch(mark);
        let files = [
            ("k/kustomization.yaml", "patches: [{path: p.yaml}]\n"),
            ("k/p.yaml", &text),
        ];
        assert_eq!(found(&checked(&files)).len(), count, "{text}");
        let inside = format!(
            "patches:\n- patch: |-\n    {}",
            text.replace('\n', "\n    ")
        );
        assert_eq!(of(&inside).len(), count, "{inside}");
    }
    let whole = patch("").replace("kind: Deployment\n", "kind: Deployment\n$patch: delete\n");
    let files = [
        ("k/kustomization.yaml", "patches: [{path: p.yaml}]\n"),
        ("k/p.yaml", &whole),
    ];
    assert_eq!(found(&checked(&files)), [""; 0]);
}

/// A path as long as somebody cares to write, and more changes than anybody does, end soon.
#[test]
fn a_patch_made_to_be_slow_or_deep_ends() {
    let deep = "/a".repeat(200_000);
    let many = "    - {op: add, path: /spec/template/spec/containers/-/env/-, value: {name: A, value: b}}\n".repeat(4_000);
    let text = format!(
        "patches:\n- target: {{kind: Deployment}}\n  patch: |-\n    - {{op: add, path: {deep}, value: true}}\n{many}    - {{op: add, path: \
         /spec/template/spec/hostPID, value: true}}\n"
    );
    let began = std::time::Instant::now();
    assert!(!of(&text).is_empty());
    assert!(began.elapsed().as_secs() < 60, "{:?}", began.elapsed());
}

/// A pod's own setting holds for each of its containers, and a patch often names none of them.
#[test]
fn a_pod_s_own_setting_is_found_with_no_container_beside_it() {
    let patch = "apiVersion: batch/v1\nkind: CronJob\nmetadata: {name: web}\nspec:\n  jobTemplate:\n    spec:\n      template:\n        \
                 spec:\n          hostIPC: true\n";
    let overlay = ("k/kustomization.yaml", "patches: [{path: p.yaml}]\n");
    let read = checked(&[overlay, ("k/p.yaml", patch)]);
    assert_eq!(found(&read), [format!("{PRIVILEGED} k/p.yaml:9")]);
    assert!(
        read.evidence.findings[0]
            .description
            .contains("container `*` of CronJob `web`")
    );
    // One that says nothing of its own is not given a container to say so of.
    let other = patch.replace("hostIPC: true", "restartPolicy: Never");
    let read = checked(&[overlay, ("k/p.yaml", &other)]);
    assert!(!read.assessed.iter().any(|a| a.unit.contains("`*`")));
    // Nor is a manifest that is no patch.
    let read = checked(&[("k/p.yaml", patch)]);
    assert_eq!(found(&read), [""; 0]);
}

#[test]
fn a_patch_that_holds_two_objects_is_read_for_both() {
    let one = |kind: &str| {
        format!(
            "    apiVersion: v1\n    kind: {kind}\n    metadata: {{name: web}}\n    spec: {{template: {{spec: {{hostPID: true}}}}}}\n"
        )
    };
    let text = format!(
        "patches:\n- patch: |-\n{}    ---\n{}",
        one("Deployment"),
        one("DaemonSet")
    );
    let line = |n: usize| format!("{PRIVILEGED} k/kustomization.yaml:{n}");
    assert_eq!(of(&text), [line(11), line(6)], "{text}");
}

/// A slash in a name is written `~1` in a change's path.
#[test]
fn a_name_with_a_slash_in_it_is_read() {
    let text = change(
        "add",
        "/spec/template/metadata/annotations/container.apparmor.security.beta.kubernetes.io~1app",
        "unconfined",
    )
    .replace(
        "      - op",
        "      - {op: add, path: /spec/template/spec/containers/-, value: {name: app}}\n      - op",
    );
    let found = of(&text);
    assert_eq!(found.len(), 1, "{text}\n{found:?}");
    assert!(found[0].contains("unconfined"), "{found:?}");
}
