//! A tool's own list of what it read, handed back for whoever asked for the run to compare (backlog 1040): made in a step of
//! its own (ConfigVet's kube-linter), or written beside the report (its Checkov).

use super::*;

fn scratch(test: &str) -> sv_frameworks::scratch::Scratch {
    let dir = sv_frameworks::scratch::Scratch::unmade(format!(
        "sv-read-list-{test}-{}",
        std::process::id()
    ));
    std::fs::remove_dir_all(&dir).ok();
    std::fs::create_dir_all(dir.join("app/pkg")).unwrap();
    std::fs::write(dir.join("app/pkg/b.py"), "print(2)\n").unwrap();
    dir
}

/// Runs a stand-in whose steps are these lines of shell, with `$out` the place given to each.
fn ran(dir: &Path, list: &str, run: &str, more: serde_json::Value) -> (Outcome, ToolRun) {
    let tool = dir.join("faketool");
    let empty = r#"{"version":"2.1.0","runs":[{"tool":{"driver":{"name":"Fake","rules":[]}},"results":[]}]}"#;
    crate::test_support::executable(
        &tool,
        &format!(
            "#!/bin/sh\nstep=\"$1\"; out=\"$2\"; [ $# -ge 2 ] && shift 2\ncase \"$step\" in\n--version) echo 1.0; exit 0 ;;\n\
             list) {list} ;;\nrun) echo '{empty}' > \"$out\"\n{run} ;;\nesac\n"
        ),
    );
    let tool = tool.display().to_string();
    let mut entry = serde_json::json!({
        "id": "fake",
        "name": "Fake",
        "language": "python",
        "version": { "command": tool, "args": ["--version"] },
        "run": { "command": tool, "args": ["run", "{output}", "{database}", "--", "{files}"] },
        "working_directory": "{dir}",
        "install": "get fake",
        "finished_exits": [0, 1],
        "scanned_is": "for_the_caller",
        "rules": {},
    });
    for (key, value) in more.as_object().unwrap() {
        entry[key] = value.clone();
    }
    if let Some(prepare) = entry.get_mut("prepare") {
        prepare["command"] = tool.into();
    }
    let adapter: Adapter = serde_json::from_value(entry).unwrap();
    let rules = SecretRules::load(&sv_frameworks::data::file("secret-rules.json")).unwrap();
    let reports = dir.join("reports");
    std::fs::create_dir_all(&reports).unwrap();
    run_one_handed(
        &adapter,
        &sv_scan::files::Listing::of(&dir.join("app")),
        &["pkg/b.py".to_owned()],
        &reports.join("fake.sarif"),
        &rules,
    )
}

fn list_step() -> serde_json::Value {
    serde_json::json!({
        "prepare": { "command": "", "args": ["list", "{scanned}", "{list_config}", "--", "{files}"] },
        "list_settings": "only: this\n",
        "prepare_exits": [3],
    })
}

#[cfg(unix)]
#[test]
fn a_step_that_lists_is_given_the_files_and_its_own_settings_and_may_say_it_found_something() {
    let dir = scratch("step");
    let list = r#"{ echo "$PWD/pkg/b.py"; cat "$1"; shift 2; echo "$*"; } > "$out"; exit 3"#;
    let (outcome, record) = ran(&dir, list, "exit 0", list_step());
    assert!(
        matches!(&outcome, Outcome::Ran { looked_away, .. } if looked_away.is_empty()),
        "{outcome:?}"
    );
    assert_eq!(
        record.read_list.as_deref(),
        Some("pkg/b.py\nonly: this\n./pkg/b.py\n"),
        "from the copy, whose name is left out"
    );
    // It names what is in the app, so no report of the run holds it.
    assert!(
        !serde_json::to_string(&record).unwrap().contains("pkg/b.py"),
        "{record:?}"
    );
}

#[cfg(unix)]
#[test]
fn a_step_that_failed_is_a_tool_that_did_not_run_and_one_that_wrote_nothing_has_no_list() {
    let dir = scratch("failed");
    // 1 is how the run itself says that it finished, and not how this step does.
    for code in [1, 5] {
        let list = format!("echo no >&2; exit {code}");
        let (outcome, _) = ran(&dir, &list, "exit 0", list_step());
        assert!(matches!(outcome, Outcome::NotRun { .. }), "{outcome:?}");
    }
    let (outcome, record) = ran(&dir, "exit 0", "exit 0", list_step());
    assert!(matches!(outcome, Outcome::Ran { .. }), "{outcome:?}");
    assert_eq!(record.read_list, None);
}

#[cfg(unix)]
#[test]
fn a_list_written_beside_the_report_is_handed_back() {
    let dir = scratch("beside");
    let beside = serde_json::json!({ "list_in_database": "list.json" });
    let writes = r#"mkdir -p "$1"; echo mine > "$1/list.json""#;
    let (outcome, record) = ran(&dir, "exit 9", writes, beside.clone());
    assert!(matches!(outcome, Outcome::Ran { .. }), "{outcome:?}");
    assert_eq!(record.read_list.as_deref(), Some("mine\n"));
    let (_, record) = ran(&dir, "exit 9", "exit 0", beside);
    assert_eq!(record.read_list, None, "none left from the run before");
}

/// An entry that asks for a list with no way to make it, or nowhere to find it, would leave every silence unsaid.
#[test]
fn an_entry_whose_list_could_not_be_made_is_refused() {
    let dir = scratch("refused");
    let file = std::fs::read_to_string(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/cv-adapters.json"),
    )
    .unwrap();
    let path = dir.join("adapters.json");
    std::fs::write(&path, &file).unwrap();
    Adapters::load(&path).expect("the setup: as it is written, it loads");
    for (from, to, says) in [
        (
            "\"list_in_database\": \"results_cyclonedx.json\",",
            "",
            "has no {scanned} for one",
        ),
        ("\"{database}\"", "\"{output}\"", "is given no {database}"),
        ("\"{list_config}\"", "\"{config}\"", "no {list_config}"),
    ] {
        let doctored = file.replacen(from, to, 1);
        assert_ne!(doctored, file, "{from} is there to doctor");
        std::fs::write(&path, doctored).unwrap();
        let err = Adapters::load(&path).expect_err(from).to_string();
        assert!(err.contains(says), "{from}: {err}");
    }
    let mut entries: serde_json::Value = serde_json::from_str(&file).unwrap();
    let kube_linter = entries["adapters"]
        .as_array_mut()
        .unwrap()
        .iter_mut()
        .find(|a| a["id"] == "kube-linter")
        .unwrap();
    let taken = kube_linter.as_object_mut().unwrap().remove("list_settings");
    assert!(taken.is_some(), "its settings are there to take out");
    std::fs::write(&path, entries.to_string()).unwrap();
    let err = Adapters::load(&path).expect_err("refused").to_string();
    assert!(err.contains("no {list_config}"), "{err}");
}
