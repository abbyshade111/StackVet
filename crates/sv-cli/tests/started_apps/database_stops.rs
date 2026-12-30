//! What `sv report` writes when an app's database stops partway through the run (backlog 1050), with the real binary and real
//! containers. The app stops its own Redis when it is asked as an MCP server. With no container backend, the running app is
//! not assessed, and that is what is checked instead (a failure under `SV_REQUIRE_BACKEND=1`).

#![cfg(unix)]

use serde_json::Value;
use std::path::{Path, PathBuf};

fn app() -> PathBuf {
    let from = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../sv-run/tests/fixtures/stops-its-database-app");
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("sv-database-stops-{}", std::process::id()));
    std::fs::remove_dir_all(&dir).ok();
    std::fs::create_dir_all(&dir).unwrap();
    for file in ["server.sh", "answer.sh"] {
        std::fs::copy(from.join(file), dir.join(file)).unwrap();
    }
    let image = sv_run::services::Service::Redis.image();
    std::fs::write(
        dir.join("stackvet.toml"),
        format!(
            "manifest-version = 1\n[app]\nname = \"Counter\"\n[stack]\nlanguages = [\"shell\"]\n[stack.run]\n\
             image = \"{image}\"\nstart = \"sh server.sh\"\ntest = \"exit 1\"\nservices = [\"redis\"]\n\
             [stack.run.mcp-server]\npath = \"/mcp\"\npublic = true\n"
        ),
    )
    .unwrap();
    sv_run::test_support::assert_reaches_containers(&dir);
    dir
}

#[test]
fn the_report_names_the_database_and_blames_nothing_on_the_app() {
    let app = app();
    let out = sv_cli::test_support::sv_command(env!("CARGO_BIN_EXE_sv"))
        .args(["report", "--no-tools", "--run"])
        .arg(&app)
        .output()
        .expect("sv runs");
    let path = app
        .join(sv_scan::ecosystems::DEFAULT_REPORT_DIR)
        .join("report.json");
    let text = std::fs::read_to_string(path)
        .unwrap_or_else(|e| panic!("no report ({e}): {}", String::from_utf8_lossy(&out.stderr)));
    let json: Value = serde_json::from_str(&text).unwrap();
    std::fs::remove_dir_all(&app).ok();
    let status = &json["run_status"];
    if status["state"] == "could-not-start" {
        println!("no container backend here; checking the honest-absence path instead");
        sv_check::test_support::backend_may_be_absent();
        assert!(!text.contains("Redis had stopped"));
        return;
    }
    let when = "After asking the app as an MCP server, Redis had stopped (its container is `exited`, exit code 0)";
    assert_eq!(status["database_lost"], when, "{status}");
    assert_eq!(status["tests"], "database-stopped", "{status}");
    let said = String::from_utf8_lossy(&out.stdout);
    assert!(said.contains(when), "{said}");
    // The two that a lost database would have made up: the app's fault for falling over, and its tests' failure.
    let findings = json["findings"].as_array().expect("a list");
    assert!(
        !findings
            .iter()
            .any(|f| f["rule_id"] == "probe.app-stopped-during-questions"),
        "{findings:?}"
    );
    assert!(json["test_output"].is_null(), "{}", json["test_output"]);
    let gaps = json["gaps"].as_array().expect("a list");
    let about = |id: &str| {
        gaps.iter().any(|g| {
            g["requirements"]
                .as_array()
                .is_some_and(|r| r.iter().any(|r| r == id))
                && g["why"].as_str().is_some_and(|w| w.starts_with(when))
        })
    };
    assert!(about("V16.5.4") && about("C10.3.3"), "{gaps:#?}");
    assert!(
        gaps.iter()
            .any(|g| g["what"] == "V16.5.4, by looking at whether the running app stayed up"),
        "{gaps:#?}"
    );
    let whole = gaps.iter().any(|g| {
        g["what"] == "what the running app does, from the point where it lost its database"
    });
    assert!(whole, "{gaps:#?}");
}
