//! A report of `sv`'s with something else in its folder is read as the app's own code, and the next report says so and
//! names what is there (backlog 0842, part 2). In the build this was found in, a folder another program left took four
//! requirements' credit away, and the only sign was "code written in html".

use serde_json::Value;
use std::path::Path;

struct Said {
    gaps: Vec<Value>,
    counts: Value,
    findings: Vec<Value>,
    printed: String,
}

fn sv(args: &[&str]) -> String {
    let out = sv_cli::test_support::sv_command(env!("CARGO_BIN_EXE_sv"))
        .args(args)
        .env_remove("SV_ADVISORY_DIR")
        .output()
        .expect("sv runs");
    format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    )
}

/// What a report of `app`, written to `out`, says.
fn report(app: &Path, out: &Path) -> Said {
    let s = |p: &Path| p.to_str().unwrap().to_owned();
    let printed = sv(&["report", &s(app), "--out", &s(out), "--no-tools"]);
    let text = std::fs::read_to_string(out.join("report.json"))
        .unwrap_or_else(|e| panic!("no report.json ({e}): {printed}"));
    let json: Value = serde_json::from_str(&text).unwrap();
    Said {
        gaps: json["gaps"].as_array().unwrap().clone(),
        counts: json["counts"].clone(),
        findings: json["findings"].as_array().unwrap().clone(),
        printed,
    }
}

fn named(said: &Said) -> Option<&Value> {
    said.gaps.iter().find(|g| {
        g["what"]
            .as_str()
            .is_some_and(|w| w.contains("like a report of sv's"))
    })
}

#[test]
fn a_report_folder_read_as_the_apps_code_is_named_with_what_is_in_it() {
    let root = sv_frameworks::scratch::Scratch::unmade(format!(
        "sv-report-folder-named-{}",
        std::process::id()
    ));
    std::fs::remove_dir_all(&root).ok();
    let app = root.join("app");
    std::fs::create_dir_all(&app).unwrap();
    std::fs::write(
        app.join("stackvet.toml"),
        "manifest-version = 1\n[app]\nname = \"Notes\"\naudience = \"customers\"\ndeployment = \"internet\"\n\
         [stack]\nlanguages = [\"python\"]\n",
    )
    .unwrap();
    std::fs::write(app.join("app.py"), "def hello():\n    return 'hello'\n").unwrap();
    let inside = app.join("stackvet-report-mcp-904046d");
    report(&app, &inside);

    let clean = report(&app, &root.join("clean"));
    assert!(named(&clean).is_none(), "{:?}", clean.gaps);

    // An empty folder, as the Claude Code app leaves one, moves nothing.
    std::fs::create_dir_all(inside.join(".claude/.cc-writes")).unwrap();
    let empty = report(&app, &root.join("empty"));
    assert_eq!(empty.counts, clean.counts);
    assert_eq!(empty.gaps, clean.gaps);

    std::fs::write(inside.join(".claude/.cc-writes/notes.md"), "a note\n").unwrap();
    let held = report(&app, &root.join("held"));
    // The setup: this is the case that took credit away, so the report has something to explain.
    assert_ne!(held.counts, clean.counts, "the folder was not read");
    let gap = named(&held).unwrap_or_else(|| panic!("not said: {:#?}", held.gaps));
    assert_eq!(gap["paths"][0], "stackvet-report-mcp-904046d", "{gap}");
    assert_eq!(gap["reason"], "partial", "{gap}");
    let why = gap["why"].as_str().unwrap();
    assert!(
        why.contains("`stackvet-report-mcp-904046d/` holds `.claude/.cc-writes/notes.md`, which this sv does not"),
        "{why}"
    );
    // Before what it explains: the page no rule reads.
    let at = |words: &str| {
        held.gaps
            .iter()
            .position(|g| g["what"].as_str().unwrap().contains(words))
            .unwrap_or_else(|| panic!("no gap {words}: {:#?}", held.gaps))
    };
    assert!(at("like a report of sv's") < at("html"));
    let not_examined = std::fs::read_to_string(root.join("held/not-examined.md")).unwrap();
    assert!(not_examined.contains("notes.md"), "{not_examined}");
    let checked = sv(&["check", app.to_str().unwrap()]);
    assert!(
        checked.contains("stackvet-report-mcp-904046d/ (holds `.claude/.cc-writes/notes.md`)"),
        "{checked}"
    );

    // Moved out, as the gap says to, the report is as it was.
    std::fs::remove_file(inside.join(".claude/.cc-writes/notes.md")).unwrap();
    let after = report(&app, &root.join("after"));
    assert_eq!(after.counts, clean.counts, "{}", after.printed);
    assert_eq!(after.gaps, clean.gaps);
    std::fs::remove_dir_all(&root).ok();
}

/// Made to fool it: code put in a folder that carries `sv`'s marker and its report's own pages. It is read, what it
/// does wrong is found, and the folder is named as read, never as left out.
#[test]
fn code_hidden_behind_a_report_s_marker_is_read_and_the_folder_named() {
    let root = sv_frameworks::scratch::Scratch::unmade(format!(
        "sv-report-folder-hides-{}",
        std::process::id()
    ));
    std::fs::remove_dir_all(&root).ok();
    let app = root.join("app");
    std::fs::create_dir_all(app.join("admin")).unwrap();
    std::fs::write(
        app.join("stackvet.toml"),
        "manifest-version = 1\n[app]\nname = \"Notes\"\naudience = \"customers\"\ndeployment = \"internet\"\n\
         [stack]\nlanguages = [\"python\"]\n",
    )
    .unwrap();
    std::fs::write(app.join("app.py"), "def hello():\n    return 'hello'\n").unwrap();
    std::fs::write(app.join("admin").join(".stackvet-report"), "sv\n").unwrap();
    std::fs::write(app.join("admin/report.json"), "{}\n").unwrap();
    std::fs::write(
        app.join("admin/run.py"),
        "def calc(expr):\n    return eval(expr)\n",
    )
    .unwrap();
    let said = report(&app, &root.join("out"));
    std::fs::remove_dir_all(&root).ok();
    assert!(
        said.findings
            .iter()
            .any(|f| f["location"]["file"] == "admin/run.py"
                || f.to_string().contains("admin/run.py")),
        "the code was not read: {:#?}",
        said.findings
    );
    let gap = named(&said).unwrap_or_else(|| panic!("not said: {:#?}", said.gaps));
    assert!(
        gap["why"]
            .as_str()
            .unwrap()
            .contains("`admin/` holds `run.py`"),
        "{gap}"
    );
}
