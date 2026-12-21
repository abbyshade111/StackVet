//! Every section of `stackvet_check` carries its entries in the structured result, not only in its text (backlog
//! 0840). Claude Code hands the model the structured result when a tool sends one, so a section built as text alone
//! (set aside, not counted, contradicted, threats, tests) reached it with its count and no entries: the owner's AI
//! tool could not say which of their reviews counted, or why the rest did not.

use super::since_tests::{check, recipes};
use super::tests::{examples, text};
use super::*;

/// A person's false-alarm entry for `finding`, sealed as `sv review` seals it, by `by`; unsealed when `sealed` is false.
fn review(app: &Path, finding: &Value, by: &str, sealed: bool) -> String {
    let (rule, file, fingerprint) = (
        finding["rule_id"].as_str().unwrap(),
        finding["location"]["file"].as_str().unwrap(),
        finding["fingerprint"].as_str().unwrap(),
    );
    let on = sv_check::advisories::Day::today().unwrap().show();
    let why = "Checked by hand: the value comes from our own list.";
    let entry = sv_manifest::FindingReview {
        rule: rule.into(),
        file: file.into(),
        fingerprint: fingerprint.into(),
        verdict: "false-alarm".into(),
        why: why.into(),
        by: Some(by.into()),
        on: Some(on.clone()),
        seal: None,
    };
    let seal = if sealed {
        let folder = sv_check::seal::Key::folder().expect("the tests' key folder");
        let key = sv_check::seal::Key::load_or_make_in(&folder)
            .unwrap()
            .0
            .for_app(&sv_check::seal::App::of(app).unwrap());
        format!(
            "seal = \"{}\"\n",
            key.seal(&sv_check::seal::as_strs(
                &sv_check::seal::finding_review_fields(&entry)
            ))
        )
    } else {
        String::new()
    };
    format!(
        "\n[[finding-review]]\nrule = \"{rule}\"\nfile = \"{file}\"\nfingerprint = \"{fingerprint}\"\n\
         verdict = \"false-alarm\"\nwhy = \"{why}\"\nby = \"{by}\"\non = \"{on}\"\n{seal}"
    )
}

/// The entries a section's text lists: its lines that start an entry, less the line that only counts the rest, and
/// before the list of the answer's parts.
fn listed(t: &str) -> usize {
    t.split("[the parts of this answer]")
        .next()
        .unwrap_or_default()
        .lines()
        .filter(|l| l.starts_with("- ") && !l.starts_with("- and "))
        .count()
}

/// Asks `server` for each section of the check of `path`, and holds the entries its text lists to those its
/// structured result carries.
fn holds(server: &Server, path: &str, sections: &[(&str, &str)]) {
    for (section, field) in sections {
        // `check` also holds the structured result to the tool's declared output schema.
        let result = check(server, json!({ "path": path, "section": section }));
        let shown = listed(text(&result));
        let given = result["structuredContent"][*field]
            .as_array()
            .map_or(0, Vec::len);
        assert!(
            shown > 0,
            "the setup: {section} lists nothing:\n{}",
            text(&result)
        );
        assert_eq!(given, shown, "{section}: {}", result["structuredContent"]);
    }
}

#[test]
fn a_set_aside_and_a_not_counted_review_are_in_the_structured_result() {
    let root = recipes("sections", 1);
    let app = root.join("app");
    let server = Server::new(&root).unwrap();
    let found = check(&server, json!({ "path": "app", "section": "findings" }));
    let findings = found["structuredContent"]["findings"].as_array().unwrap();
    assert!(findings.len() >= 2, "the setup: {}", text(&found));
    // One review the owner sealed, which is set aside, and one the AI tool only proposed, which is not counted.
    let mut manifest = std::fs::read_to_string(app.join("stackvet.toml")).unwrap();
    manifest.push_str(&review(&app, &findings[0], "owner", true));
    manifest.push_str(&review(&app, &findings[1], "ai-tool", false));
    std::fs::write(app.join("stackvet.toml"), manifest).unwrap();
    holds(
        &server,
        "app",
        &[("set-aside", "setAside"), ("not-counted", "notCounted")],
    );
}

#[test]
fn contradictions_threats_and_tests_are_in_the_structured_result() {
    let server = Server::new(&examples()).unwrap();
    holds(
        &server,
        "flask-booking",
        &[
            ("contradicted", "contradicted"),
            ("threats", "threats"),
            ("tests", "tests"),
        ],
    );
}
