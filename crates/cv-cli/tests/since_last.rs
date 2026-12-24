//! `cv check` says what changed since the report that was in its folder (backlog 0900), run as a person runs it: only
//! when it can show it wrote that report, here, of the same folder.

use std::path::Path;

fn cv(root: &Path, args: &[&dyn AsRef<std::ffi::OsStr>]) -> (i32, String) {
    let out = sv_frameworks::test_home::command(env!("CARGO_BIN_EXE_cv"))
        .args(args.iter().map(|a| a.as_ref()))
        .env("HOME", root.join("home"))
        .env_remove("XDG_CONFIG_HOME")
        .output()
        .expect("cv runs");
    (
        out.status.code().unwrap_or(-1),
        format!(
            "{}{}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        ),
    )
}

const HEADING: &str = "Since the last report in this folder";
const SAFE: &str = "FROM alpine:3.20\nUSER app\n";
const UNSAFE: &str = "FROM alpine:3.20\nUSER root\n";

/// A scratch folder with a home and an app whose Dockerfile runs as `app`.
fn scratch(name: &str) -> (sv_frameworks::scratch::Scratch, std::path::PathBuf) {
    let root = sv_frameworks::scratch::Scratch::new_canonical(format!(
        "cv-since-{name}-{}",
        std::process::id()
    ));
    let app = root.join("app");
    std::fs::create_dir_all(&app).unwrap();
    std::fs::create_dir_all(root.join("home")).unwrap();
    std::fs::write(app.join("Dockerfile"), SAFE).unwrap();
    (root, app)
}

fn since_last(report: &Path) -> serde_json::Value {
    let data: serde_json::Value =
        serde_json::from_slice(&std::fs::read(report.join("report.json")).unwrap()).unwrap();
    data["since_last"].clone()
}

fn page(report: &Path, name: &str) -> String {
    std::fs::read_to_string(report.join(name)).unwrap()
}

#[test]
fn a_first_report_says_nothing_and_the_next_says_what_changed() {
    let (root, app) = scratch("changed");
    let report = app.join("cv-report");

    let (_, said) = cv(&root, &[&"check", &app, &"--no-tools"]);
    assert!(
        said.contains("Wrote "),
        "the setup: a report is written: {said}"
    );
    assert!(!said.contains(HEADING), "{said}");
    assert!(since_last(&report).is_null());
    assert!(!page(&report, "security.md").contains(HEADING));
    assert!(!page(&report, "report.html").contains(HEADING));

    // The same folder again: compared, and nothing changed.
    let (_, said) = cv(&root, &[&"check", &app, &"--no-tools"]);
    assert!(said.contains(HEADING), "{said}");
    assert!(said.contains("Nothing changed in what cv found"), "{said}");
    assert_eq!(since_last(&report)["compared"], true);

    // The Dockerfile is changed for the worse, a line lower than it was.
    std::fs::write(app.join("Dockerfile"), format!("# a note\n{UNSAFE}")).unwrap();
    let (_, said) = cv(&root, &[&"check", &app, &"--no-tools"]);
    assert!(
        said.contains("  new to fix: A container runs as root"),
        "{said}"
    );
    assert!(
        said.contains("  no longer credited: `cv.container-root`"),
        "{said}"
    );
    assert!(!said.contains("Nothing changed"), "{said}");
    let since = since_last(&report);
    assert_eq!(since["compared"], true);
    assert_eq!(since["new_findings"].as_array().unwrap().len(), 1);
    assert_eq!(since["credits_gone"].as_array().unwrap().len(), 1);
    assert_eq!(since["findings_gone"].as_array().unwrap().len(), 0);
    for name in ["security.md", "report.html"] {
        let text = page(&report, name);
        assert!(text.contains(HEADING), "{name}: {text}");
        assert!(text.to_lowercase().contains("new to fix"), "{name}: {text}");
    }
    // What was added is sealed with the rest.
    let (code, said) = cv(&root, &[&"verify", &report]);
    assert_eq!(code, 0, "{said}");

    // Put right again: the finding is gone, and is not called fixed.
    std::fs::write(app.join("Dockerfile"), SAFE).unwrap();
    let (_, said) = cv(&root, &[&"check", &app, &"--no-tools"]);
    assert!(
        said.contains("  no longer found: A container runs as root"),
        "{said}"
    );
    assert!(said.contains("was not shown to be fixed"), "{said}");
}

#[test]
fn a_report_cv_cannot_show_it_wrote_here_is_not_compared() {
    let (root, app) = scratch("not-compared");
    let report = app.join("cv-report");
    cv(&root, &[&"check", &app, &"--no-tools"]);
    let (code, said) = cv(&root, &[&"verify", &report]);
    assert_eq!(code, 0, "the setup: the first report verifies: {said}");

    // Its data changed by hand: a credit turned into nothing, which would read as a credit gone.
    let json = report.join("report.json");
    let text = std::fs::read_to_string(&json).unwrap();
    assert!(
        text.contains("cv.container-root"),
        "the setup: the report holds the credit"
    );
    std::fs::write(
        &json,
        text.replace("cv.container-root", "cv.something-else"),
    )
    .unwrap();
    let (_, said) = cv(&root, &[&"check", &app, &"--no-tools"]);
    assert!(said.contains("was not compared with the one that was in this folder: cv cannot show it wrote that report"), "{said}");
    assert!(!said.contains("no longer credited"), "{said}");
    let since = since_last(&report);
    assert_eq!(since["compared"], false);
    assert!(
        since["why_not"]
            .as_str()
            .unwrap()
            .starts_with("cv cannot show")
    );
    assert!(page(&report, "security.md").contains("was not compared"));

    // Its marker gone: a report with no seal.
    std::fs::remove_file(report.join(".configvet-report")).unwrap();
    let (_, said) = cv(&root, &[&"check", &app, &"--no-tools"]);
    assert!(
        said.contains("cv cannot show it wrote that report: the folder holds no .configvet-report"),
        "{said}"
    );

    // Another folder's report, copied here whole: its seal holds, and it is not this folder's.
    let other = root.join("other");
    std::fs::create_dir_all(&other).unwrap();
    std::fs::write(other.join("Dockerfile"), UNSAFE).unwrap();
    cv(&root, &[&"check", &other, &"--no-tools"]);
    for entry in std::fs::read_dir(other.join("cv-report"))
        .unwrap()
        .flatten()
    {
        std::fs::copy(entry.path(), report.join(entry.file_name())).unwrap();
    }
    let (code, said) = cv(&root, &[&"verify", &report]);
    assert_eq!(code, 0, "the setup: the copied report's seal holds: {said}");
    assert!(
        said.contains("another folder")
            || said.contains("a different folder")
            || said.contains("not in this folder"),
        "the setup: it is known to be from elsewhere: {said}"
    );
    let (_, said) = cv(&root, &[&"check", &app, &"--no-tools"]);
    assert!(
        said.contains("that report was sealed in another folder"),
        "{said}"
    );
    assert!(!said.contains("no longer found"), "{said}");
}

#[test]
fn an_earlier_report_put_back_is_not_compared() {
    let (root, app) = scratch("put-back");
    let report = app.join("cv-report");
    cv(&root, &[&"check", &app, &"--no-tools"]);
    let first: Vec<_> = std::fs::read_dir(&report)
        .unwrap()
        .flatten()
        .map(|e| (e.file_name(), std::fs::read(e.path()).unwrap()))
        .collect();
    std::fs::write(app.join("Dockerfile"), UNSAFE).unwrap();
    cv(&root, &[&"check", &app, &"--no-tools"]);
    for (name, bytes) in &first {
        std::fs::write(report.join(name), bytes).unwrap();
    }
    // The folder is as the second run found it, and the report beside it is the first's: compared, it would say
    // nothing changed since a report that showed no finding.
    let (_, said) = cv(&root, &[&"check", &app, &"--no-tools"]);
    assert!(
        said.contains("that report is not the newest one cv sealed in this folder"),
        "{said}"
    );
    assert!(!said.contains("new to fix"), "{said}");
}

#[test]
fn a_report_of_another_folder_written_into_the_same_place_is_not_compared() {
    let (root, app) = scratch("subject");
    let other = root.join("other");
    std::fs::create_dir_all(&other).unwrap();
    std::fs::write(other.join("Dockerfile"), UNSAFE).unwrap();
    let out = root.join("reports");
    cv(&root, &[&"check", &app, &"--no-tools", &"--out", &out]);
    let (_, said) = cv(&root, &[&"check", &other, &"--no-tools", &"--out", &out]);
    assert!(
        said.contains("that report is of the configuration files in app, and this one is of the configuration files in other"),
        "{said}"
    );
    assert!(!said.contains("new to fix"), "{said}");
}
