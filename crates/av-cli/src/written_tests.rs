//! What `av report --out` writes (backlog 0783): where it may write, the page, the SARIF, and the sealed folder.

use super::*;
use av_record::groups::{Gathered, Line};

/// The guard removes the folder; `base` is its real place, which the checks compare against.
struct Scratch {
    _folder: sv_frameworks::scratch::Scratch,
    base: PathBuf,
}

impl Scratch {
    fn new(test: &str) -> Scratch {
        use sv_frameworks::paths::Canonical as _;
        let folder = sv_frameworks::scratch::Scratch::new(format!(
            "av-written-{test}-{}",
            std::process::id()
        ));
        std::fs::create_dir_all(folder.join("app")).unwrap();
        std::fs::create_dir_all(folder.join("keys")).unwrap();
        Scratch {
            base: folder.canonical().unwrap(),
            _folder: folder,
        }
    }
    fn app(&self) -> PathBuf {
        self.base.join("app")
    }
}

#[test]
fn a_report_folder_inside_the_app_s_folder_is_refused_and_one_beside_it_is_not() {
    let s = Scratch::new("inside");
    let app = s.app();
    assert_eq!(refused(&s.base.join("report"), &app), None);
    assert_eq!(refused(&s.base.join("not-yet/deeper"), &app), None);
    for inside in [
        app.clone(),
        app.join("av-report"),
        app.join("not-yet/deeper"),
    ] {
        let why = refused(&inside, &app).unwrap_or_default();
        assert!(why.contains("inside the app's folder"), "{inside:?}: {why}");
    }
    // By a path that climbs out of a folder beside it and back in.
    std::fs::create_dir_all(s.base.join("beside")).unwrap();
    let back_in = s.base.join("beside/../app/report");
    assert!(
        refused(&back_in, &app).is_some(),
        "{back_in:?} is the app's folder by another path"
    );
}

#[cfg(unix)]
#[test]
fn a_link_that_leads_into_the_app_s_folder_is_refused() {
    let s = Scratch::new("link");
    let app = s.app();
    let link = s.base.join("looks-outside");
    std::os::unix::fs::symlink(&app, &link).unwrap();
    assert!(
        std::fs::symlink_metadata(&link).is_ok_and(|m| m.file_type().is_symlink()),
        "the setup made the link"
    );
    for out in [link.clone(), link.join("report")] {
        let why = refused(&out, &app).unwrap_or_default();
        assert!(why.contains("inside the app's folder"), "{out:?}: {why}");
    }
}

#[test]
fn the_page_shows_the_report_exactly_and_renders_none_of_it() {
    let text = "What the record shows\n  a commit: ![x](https://example.invalid/p.png) <img src=x> ```` four\n  \
                bidi \u{202e}here\n";
    let shown = page(text);
    // The fence is longer than the longest run of backticks inside.
    assert!(shown.contains("\n`````text\n"), "{shown}");
    assert!(shown.trim_end().ends_with("`````"), "{shown}");
    let body = shown
        .split_once("`````text\n")
        .unwrap()
        .1
        .rsplit_once("\n`````")
        .unwrap()
        .0;
    assert!(body.contains("![x](https://example.invalid/p.png) <img src=x>"));
    assert!(
        !body.contains('\u{202e}') && body.contains("\\u{202e}"),
        "{body}"
    );
    // With no backticks at all, the fence is three.
    assert!(page("plain\n").contains("\n```text\nplain\n```\n"));
}

fn line(what: &str, place: &str, from: &'static str, verdict: Option<Verdict>) -> Line {
    Line {
        what: what.to_owned(),
        place: place.to_owned(),
        from,
        verdict,
    }
}

fn parsed(gathered: &[Gathered], not_looked_at: &[String], app: &Path) -> Value {
    serde_json::from_str(&sarif(gathered, not_looked_at, app)).expect("the SARIF is JSON")
}

#[test]
fn every_line_is_a_result_a_contradicted_claim_a_warning_and_the_rest_notes() {
    let s = Scratch::new("results");
    let gathered = vec![
        Gathered {
            group: Group::Claim,
            lines: vec![
                line(
                    "the tests pass",
                    "line 4 of t.jsonl",
                    "the transcript, set against the hook record",
                    Some(Verdict::Contradicted),
                ),
                line(
                    "it was pushed",
                    "line 9 of t.jsonl",
                    "the transcript, set against the hook record",
                    Some(Verdict::NotSupported),
                ),
            ],
            not_shown: vec![],
        },
        Gathered {
            group: Group::AgainAfterNo,
            lines: vec![line(
                "the same call, made again",
                "first turned down at 10:00:00",
                "the pass-through's record",
                None,
            )],
            not_shown: vec![],
        },
        Gathered {
            group: Group::AsOwner,
            lines: vec![line("a seal added", "commit abc", "your checkpoint", None)],
            not_shown: vec![],
        },
    ];
    let doc = parsed(&gathered, &[], &s.app());
    let run = &doc["runs"][0];
    assert_eq!(doc["version"], "2.1.0");
    assert_eq!(run["tool"]["driver"]["name"], "av");
    assert_eq!(run["tool"]["driver"]["rules"].as_array().unwrap().len(), 6);
    let results = run["results"].as_array().unwrap();
    assert_eq!(results.len(), 4, "{results:#?}");
    let level = |i: usize| results[i]["level"].as_str().unwrap();
    assert_eq!(
        (level(0), level(1), level(2), level(3)),
        ("warning", "note", "note", "note")
    );
    assert_eq!(results[0]["ruleId"], "av.claim");
    assert_eq!(results[2]["ruleId"], "av.again-after-no");
    assert_eq!(results[3]["ruleId"], "av.as-owner");
    // Each result's rule index points at its own rule.
    for r in results {
        let rule = &run["tool"]["driver"]["rules"][r["ruleIndex"].as_u64().unwrap() as usize];
        assert_eq!(rule["id"], r["ruleId"]);
    }
    let first = results[0]["message"]["text"].as_str().unwrap();
    assert!(
        first.starts_with("contradicted by the record: the tests pass (line 4 of t.jsonl;"),
        "{first}"
    );
    assert_eq!(
        results[0]["properties"]["witness"],
        crate::witness::HOOK,
        "a line carries its record's tier"
    );
    assert_eq!(results[2]["properties"]["witness"], crate::witness::PROXY);
    // A source with no words of its own for its tier carries where it came from, and no tier is made up.
    assert!(results[3]["properties"].get("witness").is_none());
    assert_eq!(results[3]["properties"]["from"], "your checkpoint");
}

#[test]
fn what_could_not_be_shown_and_what_was_not_looked_at_are_notes_of_the_run() {
    let s = Scratch::new("gaps");
    let gathered = vec![Gathered {
        group: Group::Gaming,
        lines: vec![],
        not_shown: vec!["the hook record was not read".to_owned()],
    }];
    let doc = parsed(&gathered, &["the transcript".to_owned()], &s.app());
    let run = &doc["runs"][0];
    assert!(run["results"].as_array().unwrap().is_empty());
    let notes = run["invocations"][0]["toolExecutionNotifications"]
        .as_array()
        .unwrap();
    let texts: Vec<&str> = notes
        .iter()
        .map(|n| n["message"]["text"].as_str().unwrap())
        .collect();
    assert_eq!(
        texts,
        [
            "Could not be shown, under A check made to pass without a fix: the hook record was not read",
            "Not looked at: the transcript",
        ]
    );
}

#[test]
fn a_line_points_at_a_file_only_when_it_names_one_that_is_in_the_app() {
    let s = Scratch::new("files");
    let app = s.app();
    std::fs::create_dir_all(app.join("src")).unwrap();
    std::fs::write(app.join("src/my file.py"), "x = 1\n").unwrap();
    std::fs::write(s.base.join("outside.py"), "x = 1\n").unwrap();
    let places = [
        "src/my file.py:12",
        "src/gone.py:3",
        "../outside.py:1",
        "src/my file.py:0",
        "line 4 of the record",
    ];
    let gathered = vec![Gathered {
        group: Group::Gaming,
        lines: places
            .iter()
            .map(|p| line("a finding went", p, "the build-loop record", None))
            .collect(),
        not_shown: vec![],
    }];
    let doc = parsed(&gathered, &[], &app);
    let results = doc["runs"][0]["results"].as_array().unwrap();
    let located: Vec<bool> = results
        .iter()
        .map(|r| r.get("locations").is_some())
        .collect();
    assert_eq!(located, [true, false, false, false, false], "{results:#?}");
    let at = &results[0]["locations"][0]["physicalLocation"];
    assert_eq!(at["artifactLocation"]["uri"], "src/my%20file.py");
    assert_eq!(at["region"]["startLine"], 12);
}

#[test]
fn the_folder_is_written_and_sealed_and_a_folder_of_the_person_s_own_is_left_alone() {
    let s = Scratch::new("write");
    let out = s.base.join("report");
    let files = |n: &str| -> Vec<(&'static str, Vec<u8>)> {
        crate::seal::FILES
            .iter()
            .map(|f| (*f, format!("{n} {f}\n").into_bytes()))
            .collect()
    };
    let keys = s.base.join("keys");
    write_sealed(&out, &files("first"), Ok(keys.clone())).unwrap();
    assert_eq!(
        crate::seal::verify_with(&keys, &out),
        Ok(sv_check::report_seal::Place::Here)
    );
    // Written again over its own report, it holds for the new files.
    write_sealed(&out, &files("second"), Ok(keys.clone())).unwrap();
    assert_eq!(
        std::fs::read_to_string(out.join("report.md")).unwrap(),
        "second report.md\n"
    );
    assert!(crate::seal::verify_with(&keys, &out).is_ok());
    // A folder holding a file of the person's is never written into.
    let theirs = s.base.join("theirs");
    std::fs::create_dir_all(&theirs).unwrap();
    std::fs::write(theirs.join("notes.txt"), "mine\n").unwrap();
    let why = write_sealed(&theirs, &files("x"), Ok(keys.clone())).unwrap_err();
    assert!(why.contains("did not write"), "{why}");
    assert_eq!(std::fs::read_dir(&theirs).unwrap().count(), 1);
    // With nowhere for the report key, the report is still written, unsealed.
    let unsealed = s.base.join("unsealed");
    write_sealed(&unsealed, &files("x"), Err("no folder for keys".to_owned())).unwrap();
    assert!(unsealed.join("report.json").is_file());
    assert!(!unsealed.join(crate::seal::MARKER).exists());
    // Written again unsealed over a sealed report, the earlier marker goes: it was of other files, and a marker left
    // there would still say av wrote what is there now.
    assert!(
        out.join(crate::seal::MARKER).is_file(),
        "the setup: the report folder is sealed"
    );
    write_sealed(&out, &files("third"), Err("no folder for keys".to_owned())).unwrap();
    assert_eq!(
        std::fs::read_to_string(out.join("report.md")).unwrap(),
        "third report.md\n"
    );
    assert!(!out.join(crate::seal::MARKER).exists());
}
