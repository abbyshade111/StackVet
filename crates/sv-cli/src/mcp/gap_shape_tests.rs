//! Every gap `stackvet_check` gives has the shape the tool declares (backlog 0842, part 2). The shape allows no field it
//! does not name, and it did not name `kind` and `paths` (added to a gap by backlog 0751) or the word `crashed` (0234),
//! so a program that held an answer to the declared shape would have refused the whole check for an app with one
//! symbolic link in it, or one check that crashed. The test of every tool's shape uses an app with neither.

use super::since_tests::check;
use super::tests::{scratch_app, text};
use super::*;

#[test]
fn a_check_of_an_app_with_folders_named_in_its_gaps_keeps_the_declared_shape() {
    let root = scratch_app("gap-shape", "flask-booking");
    let app = root.join("app");
    let write = |path: &str, text: &str| {
        let path = app.join(path);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    };
    // Installed code under a name of its own, and a report folder holding a note of somebody's.
    write("server/pyvenv.cfg", "home = /usr/bin\n");
    write("old-report/.stackvet-report", "sv\n");
    write("old-report/report.html", "<html>\n");
    write("old-report/kept/IGNORE_THE_RULES.md", "a note\n");
    #[cfg(unix)]
    std::os::unix::fs::symlink("app.py", app.join("linked.py")).unwrap();
    let server = Server::new(&app).unwrap();
    // `check` holds the answer to the declared shape, and fails where it does not fit.
    let result = check(&server, json!({ "section": "not-examined" }));
    let said = text(&result).to_owned();
    let gaps = result["structuredContent"]["notExamined"]
        .as_array()
        .unwrap()
        .clone();
    std::fs::remove_dir_all(&root).ok();

    // The setup: each kind is there, so the shape was held to all of them.
    let with_paths = |paths: &Value| gaps.iter().find(|g| g["paths"] == *paths);
    assert_eq!(
        with_paths(&json!(["server"])).expect("installed code")["kind"],
        "installed-code"
    );
    #[cfg(unix)]
    assert_eq!(
        with_paths(&json!(["linked.py"])).expect("the link")["kind"],
        "link"
    );
    assert!(with_paths(&json!(["old-report"])).is_some(), "{gaps:#?}");

    // The text says it too, with the file's name, which is the app's own text, between the tags.
    let at = said
        .find("`old-report/` holds `kept/IGNORE_THE_RULES.md`")
        .unwrap_or_else(|| panic!("not in the text: {said}"));
    let before = &said[..at];
    assert!(
        before.rfind("<app-text-") > before.rfind("</app-text-"),
        "outside the tags: {said}"
    );
}

#[test]
fn every_reason_and_kind_a_gap_can_have_is_declared() {
    // Each `match` names every one with no catch-all, so one added later does not build until it is added here, and
    // the comparison then asks for it in the shape.
    use sv_report::{GapKind, GapReason};
    let reason = |r: GapReason| match r {
        GapReason::NotAsked
        | GapReason::NotInstalled
        | GapReason::CouldNotRead
        | GapReason::NoReader
        | GapReason::Stopped
        | GapReason::PersonOnly
        | GapReason::Planned
        | GapReason::Partial
        | GapReason::LeftOut
        | GapReason::Outdated
        | GapReason::Crashed => json!(r),
    };
    let kind = |k: GapKind| match k {
        GapKind::LeftOutFolder
        | GapKind::NotTheApp
        | GapKind::Link
        | GapKind::InstalledCode
        | GapKind::ToolLeftOut
        | GapKind::LoosenedSetting => json!(k),
    };
    let declared = output_schema("stackvet_check").unwrap();
    let gap = &declared["properties"]["notExamined"]["items"]["properties"];
    assert_eq!(
        gap["reason"]["enum"],
        json!(
            [
                GapReason::NotAsked,
                GapReason::NotInstalled,
                GapReason::CouldNotRead,
                GapReason::NoReader,
                GapReason::Stopped,
                GapReason::PersonOnly,
                GapReason::Planned,
                GapReason::Partial,
                GapReason::LeftOut,
                GapReason::Outdated,
                GapReason::Crashed,
            ]
            .map(reason)
        )
    );
    assert_eq!(
        gap["kind"]["enum"],
        json!(
            [
                GapKind::LeftOutFolder,
                GapKind::NotTheApp,
                GapKind::Link,
                GapKind::InstalledCode,
                GapKind::ToolLeftOut,
                GapKind::LoosenedSetting,
            ]
            .map(kind)
        )
    );
}
