//! Backlog 0931: a start command that hands over to a package.json script is followed to the folder the command
//! runs in (the image's `WORKDIR`, a `cd` before it, a folder its own flag names), and where the script still cannot
//! be found the check is not assessed. Until 26 December 2026 only the start file's folder and the top were looked
//! in, and a script not found read as a command that starts no development server: a pass.

use super::*;
use crate::test_support::scratch;

/// The check's report for an app with these files, each a path below the app and its text.
fn report_of(files: &[(&str, &str)]) -> ConfigReport {
    let dir = scratch("");
    for (path, text) in files {
        let path = dir.join(path);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }
    let mut report = ConfigReport::default();
    development_server(&Listing::of(&dir), &mut report);
    report
}

const DEV: &str = "{\"scripts\": {\"start\": \"nodemon index.js\", \"web\": \"next dev\"}}\n";
const PRODUCTION: &str = "{\"scripts\": {\"start\": \"node index.js\", \"web\": \"next start\"}}\n";

/// One finding, at `file`, and no pass.
fn found_at(report: &ConfigReport, file: &str) {
    assert!(report.passed.is_empty(), "{:?}", report.passed);
    let [finding] = report.findings.as_slice() else {
        panic!(
            "one finding: {:#?} {:?}",
            report.findings, report.not_assessed
        );
    };
    assert_eq!(finding.rule_id, DEV_SERVER);
    assert_eq!(finding.location.file, file);
}

/// A pass, and nothing else.
fn passes(report: &ConfigReport) {
    assert_eq!(report.passed.len(), 1, "{:?}", report.not_assessed);
    assert!(report.findings.is_empty(), "{:#?}", report.findings);
    assert!(report.not_assessed.is_empty(), "{:?}", report.not_assessed);
}

fn not_assessed(report: &ConfigReport) -> &str {
    assert!(report.passed.is_empty(), "{:?}", report.passed);
    assert!(report.findings.is_empty(), "{:#?}", report.findings);
    let [(id, why)] = report.not_assessed.as_slice() else {
        panic!("one line: {:?}", report.not_assessed);
    };
    assert_eq!(id, DEV_SERVER);
    why
}

#[test]
fn the_images_working_folder_is_followed_to_the_package_json() {
    let dockerfile = "FROM node:22\nWORKDIR /app/web\nCOPY . /app\nCMD [\"npm\", \"start\"]\n";
    found_at(
        &report_of(&[("Dockerfile", dockerfile), ("web/package.json", DEV)]),
        "Dockerfile",
    );
    // The control: the same app with a production script passes, so the finding came from the script.
    passes(&report_of(&[
        ("Dockerfile", dockerfile),
        ("web/package.json", PRODUCTION),
    ]));
    // And the package.json in the working folder is the one read, not the one at the top.
    found_at(
        &report_of(&[
            ("Dockerfile", dockerfile),
            ("web/package.json", DEV),
            ("package.json", PRODUCTION),
        ]),
        "Dockerfile",
    );
}

#[test]
fn a_working_folder_given_in_steps_and_one_of_an_earlier_stage() {
    // `WORKDIR web` after `WORKDIR /srv` is `/srv/web`.
    let steps = "FROM node:22\nWORKDIR /srv\nWORKDIR web\nCMD npm run web\n";
    found_at(
        &report_of(&[("Dockerfile", steps), ("web/package.json", DEV)]),
        "Dockerfile",
    );
    // A new stage starts again: the build stage's folder is not where the last stage runs.
    let stages =
        "FROM node:22 AS build\nWORKDIR /app/web\nRUN npm ci\nFROM node:22\nCMD npm run web\n";
    passes(&report_of(&[
        ("Dockerfile", stages),
        ("web/package.json", DEV),
        ("package.json", PRODUCTION),
    ]));
}

#[test]
fn a_folder_the_command_changes_into_or_names_is_followed() {
    for command in [
        "cd web && npm start",
        "cd ./web; npm start",
        "npm --prefix web start",
        "npm --prefix=web run web",
        "yarn --cwd web start",
        "pnpm -C web start",
    ] {
        let procfile = format!("web: {command}\n");
        found_at(
            &report_of(&[("Procfile", &procfile), ("web/package.json", DEV)]),
            "Procfile",
        );
        passes(&report_of(&[
            ("Procfile", &procfile),
            ("web/package.json", PRODUCTION),
        ]));
    }
}

#[test]
fn a_script_that_cannot_be_found_is_not_assessed_and_says_where_it_looked() {
    // No package.json anywhere `sv` looks: the image's folder is not one of the app's.
    let dockerfile = "FROM node:22\nWORKDIR /srv/site\nCMD [\"npm\", \"start\"]\n";
    let report = report_of(&[("Dockerfile", dockerfile), ("client/package.json", DEV)]);
    let why = not_assessed(&report);
    for said in [
        "`Dockerfile` starts the app with `npm start`",
        "found no `start` script",
        "`srv/site/package.json`",
        "`site/package.json`",
        "`package.json`",
        "is not known",
    ] {
        assert!(why.contains(said), "{said}: {why}");
    }
    // A script asked for by name that the package.json found does not have.
    let report = report_of(&[
        ("Procfile", "web: npm run serve\n"),
        ("package.json", PRODUCTION),
    ]);
    assert!(
        not_assessed(&report).contains("found no `serve` script"),
        "{:?}",
        report.not_assessed
    );
}

#[test]
fn what_is_not_surely_a_script_reads_as_it_did() {
    for command in [
        // A file, or a program, not a script.
        "bun server.js",
        "bun run server.ts",
        "yarn node server.js",
        "pnpm exec next start",
        // Not scripts at all.
        "npm ci",
        "npm install",
    ] {
        let procfile = format!("web: {command}\n");
        let report = report_of(&[("Procfile", &procfile)]);
        assert!(
            report.not_assessed.is_empty() && report.findings.is_empty(),
            "{command}: {:?} {:#?}",
            report.not_assessed,
            report.findings
        );
        assert_eq!(report.passed.len(), 1, "{command}");
    }
    // `npm start` where the package.json has scripts and no `start`: npm runs `node server.js` itself.
    passes(&report_of(&[
        ("Procfile", "web: npm start\n"),
        (
            "package.json",
            "{\"scripts\": {\"build\": \"next build\"}}\n",
        ),
    ]));
}

#[test]
fn the_folders_looked_in_are_each_ending_of_the_path_longest_first() {
    assert_eq!(script_folders("Dockerfile", None), [""]);
    assert_eq!(script_folders("api/Dockerfile", None), ["api", ""]);
    assert_eq!(
        script_folders("Dockerfile", Some("/app/web")),
        ["app/web", "web", ""]
    );
    assert_eq!(
        script_folders("api/Dockerfile", Some("/app/./web/../site")),
        ["api/app/site", "app/site", "api/site", "site", "api", ""]
    );
}
