//! `cv check` says which compose and Dockerfile settings it read past, with no rule for them, so a reader does not take
//! them as checked (backlog 0820). They are listed with what was not examined and in `report.json`, never as credits,
//! and the exit code is as before.

use std::path::Path;

const COMPOSE: &str = "services:\n  web:\n    build: .\n    read_only: true\n    cap_drop: [ALL]\n    security_opt:\n      - no-new-privileges:true\n    ports:\n      - \"127.0.0.1:8770:8000\"\n    mem_limit: 512m\n    user: \"1000\"\n";
const DOCKERFILE: &str = "FROM python:3.12-slim\nWORKDIR /app\nCOPY . .\nRUN pip install -r requirements.txt\nUSER 1000\nEXPOSE 8000\nCMD [\"python\", \"app.py\"]\n";

fn folder() -> sv_frameworks::scratch::Scratch {
    let root =
        sv_frameworks::scratch::Scratch::unmade(format!("cv-read-past-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(root.join("app")).unwrap();
    std::fs::write(root.join("app/compose.yaml"), COMPOSE).unwrap();
    std::fs::write(root.join("app/Dockerfile"), DOCKERFILE).unwrap();
    root
}

fn cv(root: &Path) -> (i32, String, serde_json::Value, String) {
    let out_dir = root.join("out");
    let ran = sv_frameworks::test_home::command(env!("CARGO_BIN_EXE_cv"))
        .arg("check")
        .arg(root.join("app"))
        .arg("--out")
        .arg(&out_dir)
        .arg("--no-tools")
        .output()
        .unwrap();
    let report = std::fs::read_to_string(out_dir.join("report.json")).unwrap_or_default();
    let not_examined = std::fs::read_to_string(out_dir.join("not-examined.md")).unwrap_or_default();
    (
        ran.status.code().unwrap(),
        String::from_utf8_lossy(&ran.stdout).into_owned(),
        serde_json::from_str(&report).unwrap_or_default(),
        not_examined
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" "),
    )
}

#[test]
fn the_settings_cv_reads_past_are_named_as_not_assessed() {
    let root = folder();
    let (code, stdout, report, not_examined) = cv(&root);
    // `security_opt`, `read_only`, and `cap_drop` were once named here too; since backlogs 0921 and 0820 rules read them.
    let compose_said = "compose service `web` (line 3) sets `mem_limit`, which cv read past: it has no rule for it, so \
                        it was not assessed, safe or not";
    let docker_said = "the Dockerfile (line 2) sets `WORKDIR`, `COPY`, `RUN`, `EXPOSE`, `CMD`, which cv read past";
    let stdout_flat = stdout.split_whitespace().collect::<Vec<_>>().join(" ");
    assert!(
        stdout_flat.contains(&format!("Read past in compose.yaml: {compose_said}")),
        "{stdout}"
    );
    assert!(
        stdout_flat.contains(&format!("Read past in Dockerfile: {docker_said}")),
        "{stdout}"
    );
    assert!(not_examined.contains(compose_said), "{not_examined}");
    assert!(not_examined.contains(docker_said), "{not_examined}");
    let past = report["checked"]["read_past"]
        .as_array()
        .expect("report.json lists what was read past");
    assert_eq!(past.len(), 2, "{past:?}");
    let web = past.iter().find(|p| p["file"] == "compose.yaml").unwrap();
    assert_eq!(web["settings"], serde_json::json!(["mem_limit"]));
    // Each of the three is credited in part, and the image with no digest is the one finding.
    let credited: Vec<&str> = report["checked"]["verified"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|v| v["check_id"].as_str())
        .collect();
    for rule in [
        "cv.compose-capabilities-kept",
        "cv.compose-privilege-escalation",
        "cv.compose-read-only",
    ] {
        assert!(credited.contains(&rule), "{rule}: {credited:?}");
    }
    let found: Vec<&str> = report["checked"]["findings"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|f| f["rule_id"].as_str())
        .collect();
    assert_eq!(found, ["cv.image-no-digest"]);
    // The settings it does read are not said to be read past.
    for read in ["`build`", "`ports`", "`user`"] {
        assert!(!stdout_flat.contains(&format!("sets {read}")), "{stdout}");
    }
    // Neither a finding nor a credit, and the exit code is as it was: only --fail-on not-assessed asks about gaps.
    assert_ne!(code, 3, "{stdout}");
}

#[test]
fn a_dockerfile_of_from_env_and_user_alone_has_nothing_read_past() {
    let root = sv_frameworks::scratch::Scratch::unmade(format!(
        "cv-read-past-none-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(root.join("app")).unwrap();
    std::fs::write(
        root.join("app/Dockerfile"),
        "FROM node:24-alpine\nENV NODE_ENV=production\nUSER node\n",
    )
    .unwrap();
    let (_, stdout, report, _) = cv(&root);
    assert!(!stdout.contains("Read past in"), "{stdout}");
    assert_eq!(report["checked"]["read_past"], serde_json::json!([]));
}

#[test]
fn a_setting_read_past_counts_for_fail_on_not_assessed() {
    // Backlog 0848: what is listed as not examined counts for --fail-on not-assessed, a setting read past included,
    // and not by default.
    let root = sv_frameworks::scratch::Scratch::unmade(format!(
        "cv-read-past-exit-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(root.join("app")).unwrap();
    std::fs::write(
        root.join("app/Dockerfile"),
        "FROM node:24-alpine\nUSER node\nWORKDIR /app\n",
    )
    .unwrap();
    let run = |strict: bool| {
        let mut cmd = sv_frameworks::test_home::command(env!("CARGO_BIN_EXE_cv"));
        cmd.arg("check")
            .arg(root.join("app"))
            .arg("--out")
            .arg(root.join(if strict { "strict" } else { "plain" }))
            .arg("--no-tools");
        if strict {
            cmd.args(["--fail-on", "not-assessed"]);
        }
        let ran = cmd.output().unwrap();
        (
            ran.status.code().unwrap(),
            String::from_utf8_lossy(&ran.stdout).into_owned(),
        )
    };
    let (plain, said) = run(false);
    let (strict, strict_said) = run(true);
    let _ = std::fs::remove_dir_all(&root);
    // The setup: WORKDIR is read past, and nothing else is left unsettled.
    assert!(said.contains("Read past in Dockerfile"), "{said}");
    assert_eq!(plain, 0, "{said}");
    assert_eq!(strict, 2, "{strict_said}");
}

#[test]
fn a_proxy_s_settings_and_an_object_that_runs_nothing_are_in_the_report_without_their_values() {
    // Backlog 1082: the page that says it lists what has no rule said nothing of these.
    let root = sv_frameworks::scratch::Scratch::unmade(format!(
        "cv-read-past-more-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(root.join("app")).unwrap();
    for (file, text) in [
        (
            "nginx.conf",
            "http {\n  server_tokens off;\n  server {\n    listen 80;\n    location / {\n      proxy_pass https://a;\n      \
             proxy_ssl_verify off;\n      add_header X-Note never-said;\n    }\n  }\n}\n",
        ),
        (
            "all.yaml",
            "apiVersion: v1\nkind: Secret\nmetadata: {name: a}\nstringData: {key: never-said}\n",
        ),
    ] {
        std::fs::write(root.join("app").join(file), text).unwrap();
    }
    let (code, stdout, report, not_examined) = cv(&root);
    let stdout = stdout.split_whitespace().collect::<Vec<_>>().join(" ");
    let _ = std::fs::remove_dir_all(&root);
    assert_eq!(code, 0, "{stdout}");
    for said in [
        "the nginx configuration (line 7) sets `proxy_ssl_verify`, `add_header`, which cv read past",
        "the Kubernetes file (line 1) sets `Secret`, which cv read past",
    ] {
        assert!(stdout.contains(said), "{stdout}");
        assert!(not_examined.contains(said), "{not_examined}");
    }
    for page in [&stdout, &not_examined, &report.to_string()] {
        assert!(!page.contains("never-said"), "{page}");
    }
}
