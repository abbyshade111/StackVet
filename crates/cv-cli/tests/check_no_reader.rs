//! `cv check` on a folder deployed with a kind of file it has no reader for (backlog 1036): the file is named wherever the
//! report says what was not examined, and fails a build only where that is asked for, or where nothing else was read.

use std::path::Path;
use sv_frameworks::scratch::Scratch;

fn cv(root: &Path, more: &[&str]) -> (i32, String, serde_json::Value, String) {
    let out = root.join("out");
    let ran = sv_frameworks::test_home::command(env!("CARGO_BIN_EXE_cv"))
        .arg("check")
        .arg(root.join("app"))
        .arg("--out")
        .arg(&out)
        .arg("--no-tools")
        .args(more)
        .output()
        .unwrap();
    let report = std::fs::read_to_string(out.join("report.json")).unwrap();
    let page = std::fs::read_to_string(out.join("not-examined.md")).unwrap();
    (
        ran.status.code().unwrap(),
        String::from_utf8_lossy(&ran.stdout).into_owned(),
        serde_json::from_str(&report).unwrap(),
        page.split_whitespace().collect::<Vec<_>>().join(" "),
    )
}

fn folder(files: &[(&str, &str)]) -> Scratch {
    let root = Scratch::new("cv-cli-no-reader");
    std::fs::create_dir_all(root.path().join("app")).unwrap();
    for (name, text) in files {
        std::fs::write(root.path().join("app").join(name), text).unwrap();
    }
    root
}

const WRANGLER: (&str, &str) = ("wrangler.toml", "name = \"shop\"\n");
const SAID: &str = "wrangler.toml (Cloudflare wrangler configuration): cv has no reader for this kind of file, so \
                    nothing in it was assessed";

#[test]
fn one_beside_a_file_cv_reads_is_named_and_fails_only_when_asked() {
    // Nothing in it is a finding, and it sets nothing cv reads past.
    let root = folder(&[WRANGLER, ("Dockerfile", "FROM node:22\nUSER 1000\n")]);
    let (code, stdout, report, page) = cv(root.path(), &[]);
    assert_eq!(code, 0, "{stdout}");
    assert!(stdout.contains(SAID), "{stdout}");
    assert!(page.contains(SAID), "{page}");
    assert_eq!(report["checked"]["no_reader"][0]["file"], "wrangler.toml");
    let (code, stdout, ..) = cv(root.path(), &["--fail-on", "not-assessed"]);
    assert_ne!(code, 0, "{stdout}");
}

#[test]
fn a_folder_with_nothing_else_is_told_so_and_not_that_none_was_found() {
    let root = folder(&[WRANGLER]);
    let (code, stdout, _, page) = cv(root.path(), &[]);
    assert_ne!(code, 0, "nothing was assessed: {stdout}");
    assert!(
        stdout.contains(SAID) && page.contains(SAID),
        "{stdout}\n{page}"
    );
    assert!(
        !stdout.contains("was found, so no deployment setting"),
        "{stdout}"
    );
    // The other way round, so that the line above is one that is there to be missing.
    let (_, stdout, ..) = cv(folder(&[]).path(), &[]);
    assert!(
        stdout.contains("was found, so no deployment setting"),
        "{stdout}"
    );
}

#[test]
fn a_cloudformation_template_is_judged() {
    let text = "Resources:\n  Web:\n    Type: AWS::ECS::TaskDefinition\n    Properties:\n      ContainerDefinitions:\n        - {Name: web, Image: a, Privileged: true}\n";
    let root = folder(&[("template.yaml", text)]);
    let (_, stdout, report, _) = cv(root.path(), &[]);
    assert!(
        stdout.contains("template.yaml (CloudFormation template)"),
        "{stdout}"
    );
    assert!(
        stdout.contains("`privileged: true` at template.yaml line 6"),
        "{stdout}"
    );
    assert_eq!(report["checked"]["read"][0][0], "cloud-formation");
}
