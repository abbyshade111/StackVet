//! `cv check` writes four of `sv`'s report pages beside `report.json` and `report.sarif` (backlog 0735; ADR-157, Later,
//! 10 December 2026, the owner's choice): `report.html`, `security.md`, `fix-now.md`, and `not-examined.md`. Each is
//! sealed with the report, nothing not assessed reads as a pass on any of them, and none says what is true only of
//! `sv`'s reports.

use std::path::Path;

const PAGES: [&str; 4] = [
    "report.html",
    "security.md",
    "fix-now.md",
    "not-examined.md",
];

/// Words a `cv check` report of a folder with no `stackvet.toml` has no use for: nothing was set aside there, and a
/// `cv` report is no PDF. How to set a finding aside is said beside each one since backlog 0903.
const NOT_HERE: [&str; 3] = ["sv review", "Set aside in", "report.pdf"];

fn scratch(test: &str) -> sv_frameworks::scratch::Scratch {
    let root = sv_frameworks::scratch::Scratch::unmade(format!(
        "cv-report-pages-{test}-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(root.join("app/api")).unwrap();
    std::fs::create_dir_all(root.join("app/worker")).unwrap();
    std::fs::create_dir_all(root.join("home")).unwrap();
    root
}

fn check(root: &Path) -> serde_json::Value {
    let ran = sv_frameworks::test_home::command(env!("CARGO_BIN_EXE_cv"))
        .arg("check")
        .arg(root.join("app"))
        .arg("--out")
        .arg(root.join("out"))
        .arg("--no-tools")
        .env("HOME", root.join("home"))
        .env_remove("XDG_CONFIG_HOME")
        .output()
        .unwrap();
    let text = std::fs::read_to_string(root.join("out/report.json")).unwrap_or_else(|e| {
        panic!(
            "no report.json ({e}): {}",
            String::from_utf8_lossy(&ran.stderr)
        )
    });
    serde_json::from_str(&text).unwrap()
}

fn page(root: &Path, name: &str) -> String {
    std::fs::read_to_string(root.join("out").join(name)).unwrap_or_else(|e| panic!("{name}: {e}"))
}

/// The text of a page between a heading and the next of the same level, or to the end.
fn section<'a>(text: &'a str, start: &str, next: &str) -> &'a str {
    let from = text
        .find(start)
        .unwrap_or_else(|| panic!("no {start:?} in:\n{text}"));
    let rest = &text[from + start.len()..];
    &rest[..rest.find(next).unwrap_or(rest.len())]
}

fn verify(root: &Path) -> (i32, String) {
    let ran = sv_frameworks::test_home::command(env!("CARGO_BIN_EXE_cv"))
        .arg("verify")
        .arg(root.join("out"))
        .env("HOME", root.join("home"))
        .env_remove("XDG_CONFIG_HOME")
        .output()
        .unwrap();
    (
        ran.status.code().unwrap(),
        format!(
            "{}{}",
            String::from_utf8_lossy(&ran.stdout),
            String::from_utf8_lossy(&ran.stderr)
        ),
    )
}

#[test]
fn a_finding_a_credit_and_a_setting_not_assessed_each_land_where_they_belong() {
    let root = scratch("each");
    // A finding: an image with no user runs as root.
    std::fs::write(
        root.join("app/Dockerfile"),
        "FROM node:24-alpine@sha256:0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef\nCMD [\"node\", \"index.js\"]\n",
    )
    .unwrap();
    // A second finding, so a page that lists only the first is caught.
    std::fs::write(
        root.join("app/worker/Dockerfile"),
        "FROM node:24-bookworm-slim@sha256:0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef\nCMD [\"node\", \"worker.js\"]\n",
    )
    .unwrap();
    // A credit, in part: an image that names its user.
    std::fs::write(
        root.join("app/api/Dockerfile"),
        "FROM node:24-alpine@sha256:0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef\nUSER node\nCMD [\"node\", \"index.js\"]\n",
    )
    .unwrap();
    // Not assessed: the user and the rest come from variables. The service's name is markup, which no page may run.
    std::fs::write(
        root.join("app/compose.yaml"),
        "services:\n  \"<b>web</b>\":\n    image: ${IMAGE}\n    cap_drop: [\"${DROP}\"]\n    security_opt: [\"${OPT}\"]\n    user: ${RUN_AS}\n",
    )
    .unwrap();
    let report = check(&root);
    let checked = &report["checked"];
    let findings = checked["findings"].as_array().unwrap();
    let credits = checked["verified"].as_array().unwrap();
    let unassessed = checked["not_assessed"].as_array().unwrap();
    assert!(
        findings.len() >= 2 && !credits.is_empty() && !unassessed.is_empty(),
        "the setup made no finding, credit, or setting not assessed: {checked}"
    );

    let security = page(&root, "security.md");
    let fix_now = page(&root, "fix-now.md");
    let not_examined = page(&root, "not-examined.md");
    let html = page(&root, "report.html");

    for f in findings {
        let title = f["title"].as_str().unwrap();
        for (name, text) in [
            ("security.md", &security),
            ("fix-now.md", &fix_now),
            ("report.html", &html),
        ] {
            assert!(text.contains(title), "{name} leaves out {title:?}");
        }
    }
    // Each finding by where it is, since two can share a title.
    let wheres: Vec<String> = findings
        .iter()
        .map(|f| {
            format!(
                "{} line {}",
                f["location"]["file"].as_str().unwrap(),
                f["location"]["line"]
            )
        })
        .collect();
    let distinct: std::collections::BTreeSet<&String> = wheres.iter().collect();
    assert_eq!(
        distinct.len(),
        findings.len(),
        "two findings in one place: {wheres:?}"
    );
    for at in &wheres {
        let (file, line) = at.split_once(" line ").unwrap();
        let said = format!("`{file}` line {line}");
        assert!(fix_now.contains(&said), "fix-now.md leaves out {said}");
        assert!(security.contains(&said), "security.md leaves out {said}");
        assert!(
            html.contains(&format!("<code>{file}</code> line {line}")),
            "report.html leaves out {at}"
        );
    }

    // Every credit says it is in part, on every page that lists it.
    let md_credits = section(&security, "## What was checked, in part", "\n## ");
    let html_credits = section(&html, "<h2>What was checked, in part</h2>", "<h2>");
    let lines: Vec<&str> = md_credits.lines().filter(|l| l.starts_with("- ")).collect();
    assert_eq!(lines.len(), credits.len(), "{md_credits}");
    assert!(
        lines.iter().all(|l| l.contains("checked in part")),
        "{md_credits}"
    );
    assert_eq!(
        html_credits.matches("<li>").count(),
        html_credits.matches("checked in part").count()
    );

    // The setting not assessed is with what was not examined, and nowhere among the credits.
    for credits_text in [md_credits, html_credits] {
        assert!(!credits_text.contains("web"), "{credits_text}");
        assert!(!credits_text.contains("RUN_AS"), "{credits_text}");
    }
    let md_unexamined = section(&security, "## What was not examined", "\n## ");
    let html_unexamined = section(&html, "<h2>What was not examined</h2>", "<h2>");
    for text in [md_unexamined, not_examined.as_str(), html_unexamined] {
        assert!(text.contains("RUN_AS"), "{text}");
        assert!(text.contains("neither a pass nor a failure"), "{text}");
    }
    assert!(html_unexamined.contains("&lt;b&gt;web&lt;/b&gt;"));
    assert!(!html.contains("<b>web"));

    for name in PAGES {
        let text = page(&root, name);
        for not in NOT_HERE {
            assert!(!text.contains(not), "{name} says {not:?}");
        }
        // Each page that gives a finding in full gives the name an entry in `[[finding-review]]` uses, once each.
        let in_full = ["security.md", "report.html"].contains(&name);
        assert_eq!(
            text.matches("Fingerprint: `v2-").count(),
            if in_full { findings.len() } else { 0 },
            "{name}"
        );
        assert!(
            text.contains("cv check"),
            "{name} does not say what wrote it"
        );
    }
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn nothing_found_is_never_said_to_be_safe() {
    let root = scratch("nothing");
    std::fs::write(
        root.join("app/compose.yaml"),
        "services:\n  web:\n    image: node:24@sha256:0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef\n    cap_drop: [ALL]\n    security_opt: [no-new-privileges]\n    user: ${RUN_AS}\n",
    )
    .unwrap();
    let report = check(&root);
    assert_eq!(
        report["checked"]["findings"].as_array().map(Vec::len),
        Some(0)
    );
    for name in ["fix-now.md", "security.md", "report.html"] {
        let text = page(&root, name);
        assert!(
            text.contains("That is not the same as these files being safe"),
            "{name}:\n{text}"
        );
    }
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn every_page_is_sealed_with_the_report() {
    let root = scratch("seal");
    std::fs::write(root.join("app/Dockerfile"), "FROM node:24-alpine@sha256:0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef\n").unwrap();
    check(&root);
    let (code, words) = verify(&root);
    assert_eq!(code, 0, "{words}");
    for name in PAGES {
        let path = root.join("out").join(name);
        let kept = std::fs::read(&path).unwrap();
        // A page changed by one character no longer holds.
        let mut changed = kept.clone();
        changed.push(b' ');
        std::fs::write(&path, &changed).unwrap();
        let (code, words) = verify(&root);
        assert_eq!(code, 1, "{name} changed, and the seal held: {words}");
        // Nor does a page taken away.
        std::fs::remove_file(&path).unwrap();
        let (code, words) = verify(&root);
        assert_eq!(code, 1, "{name} removed, and the seal held: {words}");
        std::fs::write(&path, &kept).unwrap();
        assert_eq!(verify(&root).0, 0, "{name} put back");
    }
    let _ = std::fs::remove_dir_all(&root);
}

/// A page is read by an AI coding tool as often as by a person, with no tags round what it quotes (ADR-197, Later).
#[test]
fn every_page_in_words_says_what_it_quotes_is_no_instruction() {
    let root = scratch("quotes");
    check(&root);
    for name in PAGES.iter().filter(|name| name.ends_with(".md")) {
        let top: String = page(&root, name).lines().take(8).collect();
        assert!(top.contains(sv_report::fence::IN_A_FILE), "{name}: {top}");
    }
}
