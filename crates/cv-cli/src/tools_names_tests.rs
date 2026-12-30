//! The names Checkov does not take for a Dockerfile's (backlog 1041), each as Checkov 3.4.6 took it on 29 December 2026.

use super::*;

#[test]
fn only_the_names_checkov_passes_over_are_said() {
    let adapters = load().unwrap();
    let by = |id: &str| adapters.all().iter().find(|a| a.id == id).unwrap();
    let known = [
        "Dockerfile",
        "a/dockerfile",
        "a/Dockerfile.prod",
        "web.dockerfile",
        "x.Dockerfile",
        ".x.Dockerfile",
        "x.Dockerfile.prod",
    ]
    .map(str::to_owned);
    assert_eq!(names_not_known(by("checkov"), &known), None);
    // The folder's name is no part of the file's.
    let passed_over = [
        "Dockerfile.d/Containerfile",
        "Containerfile.prod",
        "x.Containerfile",
        "Dockerfile-dev",
        "Dockerfile_dev",
        "DOCKERFILE",
        ".dockerfile",
        "Dockerfile.",
    ];
    for name in passed_over {
        let mut files = known.to_vec();
        files.push(name.to_owned());
        let said = names_not_known(by("checkov"), &files).unwrap_or_else(|| panic!("{name}"));
        assert!(said.ends_with(&format!("at these: {name}")), "{said}");
        for other in ["hadolint", "trivy", "kube-linter"] {
            assert_eq!(names_not_known(by(other), &files), None, "{other}");
        }
    }
}
