//! Backlog 1029: an app of many projects with no lockfile. Each one's list is read once and its packages counted once.

use super::*;
use sv_frameworks::scratch::Scratch;

fn run(files: &[(String, String)]) -> ConfigReport {
    let dir = Scratch::new("rich-text-many");
    for (path, text) in files {
        let path = dir.path().join(path);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }
    let listing = Listing::of(dir.path());
    let sbom = crate::sbom::build_in(&listing);
    assert!(!sbom.unread.is_empty(), "the setup: there is no lockfile");
    let mut report = ConfigReport::default();
    check(&listing, &sbom, &mut report);
    report
}

fn npm(at: &str, packages: &str) -> (String, String) {
    (
        format!("{at}/package.json"),
        format!("{{\"dependencies\": {{{packages}}}}}"),
    )
}

#[test]
fn packages_are_counted_once_however_many_projects_ask_for_them() {
    let mut files: Vec<(String, String)> = (0..5)
        .map(|i| {
            npm(
                &format!("p{i}"),
                &format!("\"a{i}\": \"1\", \"b{i}\": \"1\""),
            )
        })
        .collect();
    files.push(("api/requirements.txt".into(), "flask\nredis\n".into()));
    let report = run(&files);
    let [passed] = report.passed.as_slice() else {
        panic!("{:?}", report.not_assessed);
    };
    assert!(
        passed
            .scope
            .contains("12 of them as the manifest declares them"),
        "{}",
        passed.scope
    );
}

#[test]
fn an_editor_in_the_last_of_many_projects_is_found() {
    let mut files: Vec<(String, String)> = (0..5)
        .map(|i| npm(&format!("p{i}"), "\"express\": \"4\""))
        .collect();
    files.push(npm("z", "\"quill\": \"2\""));
    assert_eq!(run(&files).findings.len(), 1);
}

#[test]
fn a_kind_whose_lists_cannot_be_read_is_still_said_beside_one_whose_lists_can() {
    let files = [
        npm("one", "\"express\": \"4\""),
        ("two/pyproject.toml".into(), "not toml [".into()),
    ];
    let report = run(&files);
    assert!(report.passed.is_empty(), "{:?}", report.passed);
    let [(_, why)] = report.not_assessed.as_slice() else {
        panic!("{:?}", report.not_assessed);
    };
    assert!(why.contains("could not read Python ("), "{why}");
    assert!(!why.contains("npm"), "{why}");
}
