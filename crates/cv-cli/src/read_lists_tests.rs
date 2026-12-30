//! What each tool's own list shows was not looked at. The lists here are cut from ones Checkov 3.4.6 and kube-linter 0.8.3
//! wrote on 30 December 2026.

use super::*;
use serde_json::json;

const TWO: &str = "apiVersion: v1\nkind: Pod\nmetadata: {name: one}\n---\napiVersion: v1\nkind: Pod\nmetadata: {name: two, namespace: shop}\n";

fn folder(test: &str, files: &[(&str, &str)]) -> sv_frameworks::scratch::Scratch {
    let root = sv_frameworks::scratch::Scratch::unmade(format!(
        "cv-read-lists-{test}-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&root);
    for (path, text) in files {
        let path = root.join(path);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }
    root
}

fn owned(files: &[&str]) -> Vec<String> {
    files.iter().map(|f| (*f).to_owned()).collect()
}

fn said(tool: &str, folder: &Path, files: &[&str], list: Option<&Value>) -> Vec<String> {
    let adapters = crate::tools::load().unwrap();
    let adapter = adapters.all().iter().find(|a| a.id == tool).unwrap();
    let (dockerfiles, manifests): (Vec<&str>, Vec<&str>) = files
        .iter()
        .partition(|f| f.contains("ockerfile") || f.contains("Containerfile"));
    let handed = Handed {
        manifests: &owned(&manifests),
        dockerfiles: &owned(&dockerfiles),
    };
    let list = list.map(Value::to_string);
    passed_over(adapter, folder, &handed, list.as_deref())
}

/// kube-linter's list, of a file, a kind, a namespace, and a name each.
fn kube_linter(objects: &[[&str; 4]]) -> Value {
    let reports: Vec<Value> = objects
        .iter()
        .map(|[file, kind, namespace, name]| {
            json!({"Check": "cv-read", "Object": {"Metadata": {"FilePath": file}, "K8sObject":
                {"Namespace": namespace, "Name": name, "GroupVersionKind": {"Group": "", "Version": "v1", "Kind": kind}}}})
        })
        .collect();
    json!({"Checks": [], "Reports": reports, "Summary": {}})
}

fn checkov(addresses: &[&str]) -> Value {
    let components: Vec<Value> = addresses
        .iter()
        .map(|a| json!({"name": "x", "purl": format!("pkg:{a}@sha1:76b2626ae45294d954c7dfedf8e7be19464a621e")}))
        .collect();
    json!({"bomFormat": "CycloneDX", "components": components})
}

#[test]
fn a_file_whose_every_object_is_named_was_read_and_one_left_out_is_said() {
    let app = folder("each", &[("k8s/a.yaml", TWO)]);
    let files = ["k8s/a.yaml"];
    let (one, two) = (
        ["k8s/a.yaml", "Pod", "", "one"],
        ["k8s/a.yaml", "Pod", "shop", "two"],
    );
    let (c_one, c_two) = (
        "kubernetes/cv/files/k8s/a.yaml/Pod.default.one",
        "kubernetes/cv/files/k8s/a.yaml/Pod.shop.two",
    );
    for (tool, whole, half, none) in [
        (
            "kube-linter",
            kube_linter(&[one, two]),
            kube_linter(&[one]),
            json!({"Checks": [], "Reports": null}),
        ),
        (
            "checkov",
            checkov(&[c_one, c_two]),
            checkov(&[c_one]),
            json!({"bomFormat": "CycloneDX"}),
        ),
    ] {
        assert_eq!(said(tool, &app, &files, Some(&whole)), [""; 0], "{tool}");
        let half = said(tool, &app, &files, Some(&half));
        assert_eq!(half.len(), 1, "{tool}: {half:?}");
        assert!(
            half[0].ends_with("not a clean result: k8s/a.yaml (1 of its 2 objects)"),
            "{half:?}"
        );
        let none = said(tool, &app, &files, Some(&none));
        assert!(none[0].ends_with("result: k8s/a.yaml"), "{tool}: {none:?}");
    }
}

/// Each names something, and none of it is the object `cv` read there.
#[test]
fn something_like_the_object_named_elsewhere_does_not_vouch_for_it() {
    let app = folder(
        "elsewhere",
        &[(
            "a.yaml",
            "apiVersion: v1\nkind: Pod\nmetadata: {name: one}\n",
        )],
    );
    for near in [
        ["k8s/a.yaml", "Pod", "", "one"],
        ["a.yaml", "Service", "", "one"],
        ["a.yaml", "Pod", "shop", "one"],
        ["a.yaml", "Pod", "", "one-more"],
    ] {
        let list = kube_linter(&[near]);
        assert_eq!(
            said("kube-linter", &app, &["a.yaml"], Some(&list)).len(),
            1,
            "{near:?}"
        );
        let [file, kind, namespace, name] = near;
        let namespace = if namespace.is_empty() {
            "default"
        } else {
            namespace
        };
        let list = checkov(&[&format!(
            "kubernetes/cv/files/{file}/{kind}.{namespace}.{name}"
        )]);
        assert_eq!(
            said("checkov", &app, &["a.yaml"], Some(&list)).len(),
            1,
            "{near:?}"
        );
    }
    // Another check's finding is not the listing check's, and a Dockerfile's name is not a manifest's.
    let mut other = kube_linter(&[["a.yaml", "Pod", "", "one"]]);
    other["Reports"][0]["Check"] = json!("latest-tag");
    assert_eq!(
        said("kube-linter", &app, &["a.yaml"], Some(&other)).len(),
        1
    );
    let list = checkov(&["dockerfile/cv/files/a.yaml/Pod.default.one"]);
    assert_eq!(said("checkov", &app, &["a.yaml"], Some(&list)).len(), 1);
}

/// An object made with `generateName` has none to look for, and Checkov leaves one without labels out.
#[test]
fn an_object_with_no_name_is_held_to_a_name_no_other_object_has() {
    let app = folder(
        "no-name",
        &[(
            "a.yaml",
            "apiVersion: batch/v1\nkind: Job\nmetadata: {name: one}\n---\napiVersion: batch/v1\nkind: Job\nmetadata: {generateName: go-, labels: {a: b}}\n",
        )],
    );
    let named = "kubernetes/cv/files/a.yaml/Job.default.one";
    let list = checkov(&[named]);
    let out = said("checkov", &app, &["a.yaml"], Some(&list));
    assert!(out[0].contains("(1 of its 2 objects)"), "{out:?}");
    let list = checkov(&[named, "kubernetes/cv/files/a.yaml/Job.default.a-b"]);
    assert_eq!(said("checkov", &app, &["a.yaml"], Some(&list)), [""; 0]);
    let list = kube_linter(&[["a.yaml", "Job", "", "one"], ["a.yaml", "Job", "", ""]]);
    assert_eq!(said("kube-linter", &app, &["a.yaml"], Some(&list)), [""; 0]);
    // One read does not stand for two.
    let nameless = "apiVersion: batch/v1\nkind: Job\nmetadata: {generateName: go-}\n";
    let app = folder(
        "two-nameless",
        &[("a.yaml", &format!("{nameless}---\n{nameless}"))],
    );
    let list = kube_linter(&[["a.yaml", "Job", "", ""]]);
    let out = said("kube-linter", &app, &["a.yaml"], Some(&list));
    assert!(out[0].contains("(1 of its 2 objects)"), "{out:?}");
}

/// A kind that is not plain text is an object no tool can have read, and a document of comments is no object.
#[test]
fn what_counts_as_an_object_is_what_says_it_is_one() {
    let app = folder(
        "kinds",
        &[
            ("a.yaml", "# kind: none\n---\na: b\n"),
            (
                "b.yaml",
                "apiVersion: v1\nkind: {{ .x }}\nmetadata: {name: one}\n",
            ),
        ],
    );
    let list = kube_linter(&[]);
    assert_eq!(said("kube-linter", &app, &["a.yaml"], Some(&list)), [""; 0]);
    assert_eq!(said("kube-linter", &app, &["b.yaml"], Some(&list)).len(), 1);
    // One that is gone by now is not vouched for.
    let gone = said("kube-linter", &app, &["gone.yaml"], Some(&list));
    assert!(gone[0].contains("could not read it again"), "{gone:?}");
}

#[test]
fn a_name_checkov_writes_with_percent_signs_is_the_file_s_own() {
    let name = "sp ace/g%d,é.yaml";
    let app = folder(
        "percent",
        &[(
            name,
            "apiVersion: v1\nkind: ClusterRole\nmetadata: {name: 'system:x.y'}\n",
        )],
    );
    let list = checkov(&[
        "kubernetes/cv/files/sp%20ace/g%25d%2C%C3%A9.yaml/ClusterRole.default.system%3Ax.y",
    ]);
    assert_eq!(said("checkov", &app, &[name], Some(&list)), [""; 0]);
    assert_eq!(decoded("100%, %zz, 5%2"), "100%, %zz, 5%2", "left as it is");
}

#[test]
fn a_dockerfile_checkov_does_not_name_is_said_with_why_where_its_name_is_why() {
    let app = folder("docker", &[]);
    let read = "dockerfile/cv/files/./web/Dockerfile/./web/Dockerfile.FROM";
    let list = checkov(&[read]);
    assert_eq!(
        said("checkov", &app, &["web/Dockerfile"], Some(&list)),
        [""; 0]
    );
    // One in another folder, and one whose name only begins the same way.
    let files = ["web/Dockerfile", "Dockerfile", "web/Dockerfile.prod"];
    let out = said("checkov", &app, &files, Some(&list));
    assert_eq!(out.len(), 1, "{out:?}");
    assert!(
        out[0].ends_with("not a clean result: Dockerfile, web/Dockerfile.prod"),
        "{out:?}"
    );
    let longer = checkov(&["dockerfile/cv/files/./web/Dockerfile.prod/./web/Dockerfile.prod.FROM"]);
    let out = said("checkov", &app, &["web/Dockerfile"], Some(&longer));
    assert_eq!(out.len(), 1, "{out:?}");
    let out = said("checkov", &app, &["Containerfile"], Some(&list));
    assert_eq!(out.len(), 1, "{out:?}");
    assert!(out[0].contains("only by a name like"), "{out:?}");
    // A Checkov that knows the name says so in its list, and that is believed.
    let knows = checkov(&["dockerfile/cv/files/./Containerfile/./Containerfile.FROM"]);
    assert_eq!(
        said("checkov", &app, &["Containerfile"], Some(&knows)),
        [""; 0]
    );
}

#[test]
fn with_no_list_nothing_is_vouched_for_and_a_tool_that_writes_none_is_not_asked() {
    let app = folder("none", &[("a.yaml", TWO)]);
    let not_one = [None, Some(json!({})), Some(json!([])), Some(json!("x"))];
    for list in &not_one {
        for tool in ["checkov", "kube-linter"] {
            let out = said(tool, &app, &["a.yaml"], list.as_ref());
            assert_eq!(out.len(), 1, "{tool}, {list:?}: {out:?}");
            assert!(out[0].contains("did not write the list"), "{out:?}");
            // Handed a Terraform plan alone, it has nothing its list could be held to.
            assert_eq!(said(tool, &app, &[], list.as_ref()), [""; 0], "{tool}");
        }
        for tool in ["hadolint", "trivy"] {
            assert_eq!(said(tool, &app, &["a.yaml"], list.as_ref()), [""; 0]);
        }
    }
    let out = said("checkov", &app, &["Containerfile"], None);
    assert_eq!(out.len(), 2, "{out:?}");
    // The other tool's list is not this one's.
    let theirs = checkov(&[]);
    assert!(said("kube-linter", &app, &["a.yaml"], Some(&theirs))[0].contains("did not write"),);
}
