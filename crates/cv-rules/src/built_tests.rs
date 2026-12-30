//! Manifests that Helm or Kustomize finishes (backlog 0905): what is said of them, and what is not.

use crate::defaults::Table;
use crate::outcome::Rule;
use crate::rules::*;
use crate::unit::Layer;
use crate::{Checked, check};
use sv_core::Confidence;
use sv_frameworks::scratch::Scratch;

fn checked(files: &[(&str, &str)]) -> Checked {
    let folder = Scratch::new("cv-built");
    for (name, text) in files {
        let path = folder.path().join(name);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }
    check(folder.path(), &Table::load().unwrap())
}

const CHART: (&str, &str) = (
    "web/Chart.yaml",
    "apiVersion: v2\nname: web\nversion: 0.1.0\n",
);

fn deployment(pod: &str, container: &str) -> String {
    format!(
        "apiVersion: apps/v1\nkind: Deployment\nmetadata:\n  name: web\nspec:\n  template:\n    spec:\n{pod}      \
         containers:\n        - name: app\n          image: shop:1\n{container}"
    )
}

/// The rules that found something in the folder, in order.
fn found(checked: &Checked) -> Vec<&str> {
    let mut ids: Vec<&str> = checked
        .evidence
        .findings
        .iter()
        .map(|f| f.rule_id.as_str())
        .collect();
    ids.sort_unstable();
    ids
}

fn why(checked: &Checked, rule: &Rule) -> String {
    checked
        .evidence
        .not_assessed
        .iter()
        .find(|n| n.rule_id == rule.id)
        .unwrap_or_else(|| panic!("{} was not among what was not assessed", rule.id))
        .why
        .clone()
}

fn in_part(checked: &Checked, file: &str, part: &str) -> bool {
    checked
        .in_part
        .iter()
        .any(|p| p.file == file && p.part.contains(part))
}

const SAFE: &str = "          securityContext:\n            runAsUser: 1000\n            privileged: false\n            \
                    allowPrivilegeEscalation: false\n            seccompProfile: {type: RuntimeDefault}\n            \
                    capabilities: {drop: [ALL]}\n";

/// The same manifest is judged whole when it is a manifest, and proves nothing safe or missing when it is a template.
#[test]
fn a_template_is_credited_with_nothing_and_blamed_for_nothing_it_leaves_out() {
    let template = |container: &str| {
        deployment("", container).replace("name: web", "name: {{ .Release.Name }}")
    };
    // The setup: as a plain manifest, the first is credited and the second is not.
    let plain = checked(&[("web.yaml", &deployment("", SAFE))]);
    assert!(
        plain.evidence.verified.len() >= 4,
        "{:?}",
        plain.evidence.verified
    );
    assert_eq!(
        found(&checked(&[("web.yaml", &deployment("", ""))])).len(),
        3
    );
    for container in [SAFE, ""] {
        let read = checked(&[CHART, ("web/templates/web.yaml", &template(container))]);
        assert_eq!(read.read[0].0, Layer::HelmTemplate);
        // The folder `cv` is given may be the chart itself.
        let own = checked(&[
            ("Chart.yaml", CHART.1),
            ("templates/a/web.yaml", &template(container)),
        ]);
        assert_eq!(own.read[0].0, Layer::HelmTemplate);
        assert!(read.evidence.findings.is_empty(), "{:?}", found(&read));
        assert!(
            read.evidence.verified.is_empty(),
            "{:?}",
            read.evidence.verified
        );
        assert!(why(&read, &KUBERNETES_ESCALATION).contains("Helm fills this template in"));
        assert!(in_part(
            &read,
            "web/Chart.yaml",
            "what Helm makes of its templates"
        ));
        assert!(read.unread.is_empty(), "{:?}", read.unread);
    }
}

#[test]
fn an_unsafe_setting_a_template_writes_out_is_a_finding_on_its_own_line() {
    let text = "{{- if .Values.enabled }}\napiVersion: apps/v1\nkind: Deployment\nmetadata:\n  name: {{ include \"web.name\" . }}\n  \
                labels:\n    {{- include \"web.labels\" . | nindent 4 }}\nspec:\n  template:\n    spec:\n      hostNetwork: true\n      \
                containers:\n        - name: app\n          image: \"{{ .Values.image }}:{{ .Values.tag }}\"\n          \
                securityContext:\n            {{- toYaml .Values.securityContext | nindent 12 }}\n{{- end }}\n";
    let read = checked(&[CHART, ("web/templates/web.yaml", text)]);
    assert_eq!(found(&read), [KUBERNETES_PRIVILEGED.id]);
    let finding = &read.evidence.findings[0];
    assert_eq!(
        (finding.location.line, finding.confidence),
        (11, Confidence::High)
    );
    assert!(
        finding
            .description
            .contains("Deployment `{{ include \"web.name\" . }}`"),
        "{}",
        finding.description
    );
}

/// What could look unsafe, or safe, in a template and is not known to be: none of it is a finding or a credit.
#[test]
fn what_helm_may_decide_is_neither_a_finding_nor_a_credit() {
    for (what, pod, container, rule) in [
        (
            "a setting written under a condition",
            "      {{- if .Values.host }}\n      hostNetwork: true\n      {{- end }}\n",
            "",
            &KUBERNETES_PRIVILEGED,
        ),
        (
            "a value Helm fills in",
            "",
            "          securityContext:\n            privileged: {{ .Values.privileged }}\n",
            &KUBERNETES_PRIVILEGED,
        ),
        (
            "a user Helm fills in",
            "",
            "          securityContext:\n            runAsUser: {{ .Values.user }}\n",
            &CONTAINER_ROOT,
        ),
        (
            "the pod's user, which the container's own may replace",
            "      securityContext:\n        runAsUser: 0\n",
            "          securityContext:\n            {{- toYaml .Values.securityContext | nindent 12 }}\n",
            &CONTAINER_ROOT,
        ),
        (
            "a list of dropped capabilities Helm adds to",
            "",
            "          securityContext:\n            capabilities:\n              drop:\n                - NET_RAW\n                \
             {{- toYaml .Values.drop | nindent 16 }}\n",
            &KUBERNETES_CAPABILITIES_KEPT,
        ),
        (
            "a folder of the node Helm names",
            "      volumes:\n        - name: data\n          hostPath: {path: \"{{ .Values.path }}\"}\n",
            "          volumeMounts:\n            - {name: data, mountPath: /data}\n",
            &KUBERNETES_NODE_FOLDER,
        ),
    ] {
        let text = deployment(pod, container);
        assert!(text.contains("{{"), "{what}");
        let read = checked(&[CHART, ("web/templates/web.yaml", &text)]);
        assert!(read.unread.is_empty(), "{what}: {:?}", read.unread);
        assert!(
            read.evidence.findings.is_empty(),
            "{what}: {:?}",
            found(&read)
        );
        assert!(read.evidence.verified.is_empty(), "{what}");
        let why = why(&read, rule);
        assert!(
            !why.contains('\u{E000}'),
            "{what}: a mark is left in: {why}"
        );
    }
}

/// The pod's own user is the container's when nothing Helm writes in the container could replace it.
#[test]
fn a_pod_s_root_user_is_a_finding_where_helm_adds_only_other_settings() {
    let text = deployment(
        "      securityContext:\n        runAsUser: 0\n",
        "          resources:\n            {{- toYaml .Values.resources | nindent 12 }}\n",
    );
    let read = checked(&[CHART, ("web/templates/web.yaml", &text)]);
    assert_eq!(found(&read), [CONTAINER_ROOT.id]);
}

/// Only a chart's own templates are Helm's: braces in a plain manifest are a value like any other, and a chart's
/// manifest with none in it is deployed as it stands.
#[test]
fn a_plain_manifest_is_judged_whole_whatever_is_beside_it() {
    let braces = deployment("", SAFE).replace(
        "    spec:\n      containers",
        "    metadata:\n      annotations:\n        inject: '{{ with secret \"a\" }}'\n    spec:\n      containers",
    );
    assert!(braces.contains("{{"));
    for files in [
        vec![("web.yaml", braces.as_str())],
        vec![CHART, ("web/web.yaml", &braces)],
        vec![CHART, ("web/files/web.yaml", &braces)],
        vec![("web/templates/web.yaml", &braces)],
    ] {
        let read = checked(&files);
        assert!(read.evidence.verified.len() >= 4, "{files:?}");
        assert!(read.in_part.is_empty(), "{:?}", read.in_part);
    }
    let plain = deployment("", "");
    let read = checked(&[CHART, ("web/templates/deep/web.yaml", &plain)]);
    assert_eq!(found(&read).len(), 3);
    assert!(read.in_part.is_empty(), "{:?}", read.in_part);
}

#[test]
fn what_a_chart_holds_and_cv_cannot_read_is_said() {
    let chart = "apiVersion: v2\nname: web\ndependencies:\n  - name: postgresql\n    repository: https://example.com\n  - \
                 name: cache\n    repository: file://charts/cache\n";
    let read = checked(&[
        ("web/Chart.yaml", chart),
        ("web/charts/cache/Chart.yaml", "name: cache\n"),
        // No `kind:` of its own: another chart's helper writes all of it.
        (
            "web/templates/all.yaml",
            "{{- include \"common.deployment\" . }}\n",
        ),
        (
            "web/templates/kind.yaml",
            "apiVersion: apps/v1\nkind: {{ .Values.kind }}\nspec:\n  template: {}\n",
        ),
        (
            "web/templates/broken.yaml",
            "apiVersion: v1\nkind: Pod\n{{ if .x }}\n",
        ),
        (
            "web/templates/odd.yaml",
            "apiVersion: v1\nkind: Pod\nspec: [{{ .x }}\n",
        ),
    ]);
    assert!(in_part(&read, "web/Chart.yaml", "`postgresql`"));
    assert!(
        !in_part(&read, "web/Chart.yaml", "`cache`"),
        "it is in the folder"
    );
    assert!(in_part(&read, "web/Chart.yaml", "what Helm makes"));
    assert!(in_part(
        &read,
        "web/templates/kind.yaml",
        "`{{ .Values.kind }}`"
    ));
    let unread: Vec<&str> = read.unread.iter().map(|u| u.file.as_str()).collect();
    assert_eq!(
        unread,
        ["web/templates/broken.yaml", "web/templates/odd.yaml"]
    );
}

const BASE: (&str, &str) = ("k/base/kustomization.yaml", "resources: [web.yaml]\n");

/// A base that nothing patches is deployed as it says; one an overlay patches, however far off, is not known to be.
#[test]
fn a_manifest_is_judged_whole_until_an_overlay_patches_it() {
    let (bare, safe) = (deployment("", ""), deployment("", SAFE));
    let names = "namePrefix: prod-\nresources:\n  - ../../base\nlabels: []\npatches: []\n";
    let whole = checked(&[
        BASE,
        ("k/base/web.yaml", &bare),
        ("k/overlays/prod/kustomization.yaml", names),
    ]);
    assert_eq!(found(&whole).len(), 3, "{:?}", whole.in_part);
    assert!(whole.in_part.is_empty(), "{:?}", whole.in_part);
    let credited = checked(&[BASE, ("k/base/web.yaml", &safe)]);
    assert!(credited.evidence.verified.len() >= 4);

    let inline = "patches:\n  - patch: |-\n      - {op: add, path: /spec, value: 1}\n    target: {kind: Deployment}\n";
    let patched = format!("resources: [../middle]\n{inline}");
    let component = format!("kind: Component\n{inline}");
    for (what, overlay) in [
        (
            "two overlays up",
            vec![("k/overlays/prod/kustomization.yaml", patched.as_str())],
        ),
        (
            "by a component beside it",
            vec![
                (
                    "k/overlays/prod/kustomization.yaml",
                    "resources: [../middle]\ncomponents: [../../extra]\n",
                ),
                ("k/extra/kustomization.yml", &component),
            ],
        ),
        (
            "by a replacement",
            vec![(
                "k/overlays/prod/Kustomization",
                "bases: [../middle/]\nreplacements: [{path: r.yaml}]\n",
            )],
        ),
    ] {
        for text in [&bare, &safe] {
            let mut files = vec![
                BASE,
                ("k/base/web.yaml", text.as_str()),
                (
                    "k/overlays/middle/kustomization.yaml",
                    "resources: [../../base]\n",
                ),
            ];
            files.extend(&overlay);
            let read = checked(&files);
            assert!(
                read.evidence.findings.is_empty(),
                "{what}: {:?}",
                found(&read)
            );
            assert!(read.evidence.verified.is_empty(), "{what}");
            assert!(
                why(&read, &KUBERNETES_ESCALATION).contains("cv does not apply"),
                "{what}"
            );
            assert!(
                read.in_part.iter().any(|p| p.part.contains("would change")),
                "{what}"
            );
        }
    }
}

/// A patch is a piece of a manifest. What it leaves out is nothing missing, and what it writes out unsafe is a finding.
#[test]
fn a_patch_is_read_for_what_it_writes_out_unsafe() {
    let patch = deployment("      hostPID: true\n", SAFE);
    for list in [
        "patches:\n  - path: patch.yaml\n",
        "patchesStrategicMerge: [patch.yaml]\n",
        "patchesJson6902:\n  - {path: ./patch.yaml}\n",
    ] {
        let read = checked(&[("k/kustomization.yaml", list), ("k/patch.yaml", &patch)]);
        assert_eq!(found(&read), [KUBERNETES_PRIVILEGED.id], "{list}");
        let kinds: Vec<Layer> = read.read.iter().map(|(layer, _)| *layer).collect();
        assert_eq!(
            kinds,
            [Layer::Kustomization, Layer::KustomizePatch],
            "{list}"
        );
        let finding = &read.evidence.findings[0];
        assert_eq!(finding.confidence, Confidence::Medium);
        assert!(finding.description.contains("what is deployed may differ"));
        assert!(read.evidence.verified.is_empty(), "{list}");
    }
}

#[test]
fn what_an_overlay_brings_in_and_cv_cannot_read_is_said() {
    let text = "resources:\n  - https://example.com/a.yaml\n  - github.com/a/b?ref=v1\n  - gone.yaml\n  - ../../out\n  - \
                web.yaml\nhelmCharts:\n  - name: db\n";
    let read = checked(&[
        ("k/kustomization.yaml", text),
        ("k/web.yaml", &deployment("", "")),
        ("j/kustomization.yaml", "resources: [\n"),
    ]);
    for part in [
        "example.com",
        "github.com",
        "gone.yaml",
        "../../out",
        "`helmCharts`",
    ] {
        assert!(
            in_part(&read, "k/kustomization.yaml", part),
            "{part}: {:?}",
            read.in_part
        );
    }
    assert_eq!(read.in_part.len(), 5, "{:?}", read.in_part);
    assert_eq!(read.unread[0].file, "j/kustomization.yaml");
    assert_eq!(
        found(&read).len(),
        3,
        "what it names and patches nothing is judged whole"
    );
}

/// Two that build on each other are gone through once.
#[test]
fn overlays_in_a_circle_are_read() {
    let read = checked(&[
        (
            "a/kustomization.yaml",
            "resources: [../b, web.yaml]\ncomponents: [../b]\n",
        ),
        (
            "b/kustomization.yaml",
            "resources: [../a]\ncomponents: [../a]\npatches: [{path: p.yaml}]\n",
        ),
        ("a/web.yaml", &deployment("", "")),
    ]);
    assert!(read.evidence.findings.is_empty(), "{:?}", found(&read));
}

/// nginx's version is read from the image a manifest names, and an overlay can name another version of it.
#[test]
fn an_image_an_overlay_gives_another_version_tells_no_version() {
    let web = deployment("", "").replace("shop:1", "nginx:1.29.0");
    let conf = ("nginx.conf", "http { server { listen 443 ssl; } }\n");
    let of = |overlay: &str| {
        let read = checked(&[
            ("k/kustomization.yaml", overlay),
            ("k/web.yaml", &web),
            conf,
        ]);
        let folder = read.assessed;
        folder
            .into_iter()
            .filter(|a| a.unit_at.layer == Layer::Nginx)
            .map(|a| a.outcome)
            .collect::<Vec<_>>()
    };
    let plain = of("resources: [web.yaml]\n");
    let another = of("resources: [web.yaml]\nimages: [{name: nginx, newTag: \"1.10\"}]\n");
    assert!(!plain.is_empty());
    assert_ne!(plain, another);
}
