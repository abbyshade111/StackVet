//! `cv check` over a compose file that shares settings through an anchor (backlog 0750): the file is read in part, the
//! service that needs an alias is named as not read, and the run no longer exits 2 for it unless asked to with
//! `--fail-on not-assessed`, as for any other setting `cv` cannot settle.

use std::path::Path;
use std::process::Command;

const COMPOSE: &str = "x-env: &env\n  NODE_ENV: production\nservices:\n  api:\n    image: node:24-alpine\n    environment:\n      <<: *env\n  web:\n    image: node:24-alpine\n    user: node\n";

fn folder() -> sv_frameworks::scratch::Scratch {
    let root = sv_frameworks::scratch::Scratch::unmade(format!(
        "cv-compose-anchor-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(root.join("app")).unwrap();
    std::fs::write(root.join("app/compose.yaml"), COMPOSE).unwrap();
    root
}

fn cv(root: &Path, out: &str, more: &[&str]) -> (i32, String, serde_json::Value) {
    let out_dir = root.join(out);
    let ran = Command::new(env!("CARGO_BIN_EXE_cv"))
        .arg("check")
        .arg(root.join("app"))
        .arg("--out")
        .arg(&out_dir)
        .arg("--no-tools")
        .args(more)
        .output()
        .unwrap();
    let report = std::fs::read_to_string(out_dir.join("report.json")).unwrap_or_default();
    (
        ran.status.code().unwrap(),
        String::from_utf8_lossy(&ran.stdout).into_owned(),
        serde_json::from_str(&report).unwrap_or_default(),
    )
}

#[test]
fn a_compose_file_with_an_anchor_is_read_in_part_and_names_the_service_it_could_not_read() {
    let root = folder();
    let (code, said, report) = cv(&root, "plain", &[]);
    assert!(
        said.contains("Read compose.yaml in part: compose service `api`"),
        "{said}"
    );
    assert!(
        !said.contains("Could not read compose.yaml"),
        "the whole file was refused: {said}"
    );
    assert_eq!(
        code, 0,
        "one service with an alias made the whole run exit {code}: {said}"
    );
    let in_part = report["checked"]["in_part"]
        .as_array()
        .expect("report.json lists what was read in part");
    assert_eq!(in_part.len(), 1, "{in_part:?}");
    assert_eq!(in_part[0]["part"], "compose service `api`");

    // Asked to stop on anything not assessed, it does.
    let (code, said, _) = cv(&root, "strict", &["--fail-on", "not-assessed"]);
    assert_eq!(code, 2, "{said}");
}
