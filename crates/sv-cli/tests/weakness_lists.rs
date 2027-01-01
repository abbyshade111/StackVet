//! `sv export --weaknesses` (ADR-193, backlog 1093) with the real `sv`, and the two lists it reads, held to the counts
//! their publishers give. What the page says of a report made by hand is in `sv-report`'s own tests.

use serde_json::Value;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use sv_frameworks::scratch::Scratch;

fn data(file: &str) -> Value {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../data")
        .join(file);
    serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
}

fn strings(value: &Value) -> Vec<String> {
    value
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_str().unwrap().to_owned())
        .collect()
}

/// `CWE-89`: a number written any other way would match no finding, and its heading would look empty.
fn is_a_number(cwe: &str) -> bool {
    cwe.strip_prefix("CWE-").is_some_and(|n| {
        !n.is_empty() && !n.starts_with('0') && n.bytes().all(|b| b.is_ascii_digit())
    })
}

#[test]
fn each_list_holds_as_many_as_its_publisher_says_and_none_twice() {
    let lists = data("weakness-lists.json");
    let lists = lists["lists"].as_array().unwrap();
    let ids: Vec<&str> = lists.iter().map(|l| l["id"].as_str().unwrap()).collect();
    assert_eq!(ids, ["owasp-top-10", "cwe-top-25"]);
    for list in lists {
        let headings = list["headings"].as_array().unwrap();
        assert_eq!(headings.len() as u64, list["stated"].as_u64().unwrap());
        let mut seen = BTreeSet::new();
        for h in headings {
            let cwe = strings(&h["cwe"]);
            if let Some(stated) = h["stated"].as_u64() {
                assert_eq!(cwe.len() as u64, stated, "{}", h["id"]);
            }
            for c in cwe {
                assert!(is_a_number(&c), "{c}");
                assert!(seen.insert(c.clone()), "{c} is under two headings");
            }
        }
        for key in ["license", "url", "edition"] {
            assert!(!list[key].as_str().unwrap().is_empty(), "{key}");
        }
    }
    // Every category of the Top 10 gives its count on its own page, so each has one here to be held to.
    assert!(
        lists[0]["headings"]
            .as_array()
            .unwrap()
            .iter()
            .all(|h| h["stated"].is_u64())
    );
}

#[test]
fn every_rule_kept_as_data_names_its_weaknesses_as_the_lists_do() {
    let mut rules = 0;
    for file in ["ast-rules.json", "secret-rules.json"] {
        for rule in data(file)["rules"].as_array().unwrap() {
            let cwe = strings(&rule["cwe"]);
            assert!(!cwe.is_empty(), "{} names no weakness", rule["id"]);
            assert!(
                cwe.iter().all(|c| is_a_number(c)),
                "{}: {cwe:?}",
                rule["id"]
            );
            rules += 1;
        }
    }
    assert!(rules > 50, "only {rules} rules were read");
}

struct App {
    _root: Scratch,
    app: PathBuf,
    home: PathBuf,
}

impl App {
    /// An app that builds SQL from a value, in its own code and in a test, with a report `sv` wrote.
    fn reported(label: &str) -> Self {
        let root = Scratch::unmade(format!("sv-weaknesses-{label}-{}", std::process::id()));
        std::fs::remove_dir_all(&root).ok();
        let (app, home) = (root.join("app"), root.join("home"));
        std::fs::create_dir_all(app.join("tests")).unwrap();
        std::fs::create_dir_all(&home).unwrap();
        let sql = "import sqlite3\n\n\ndef find(db, name):\n    return db.execute(\"SELECT * FROM notes WHERE name = '\" + name + \"'\")\n";
        std::fs::write(app.join("notes.py"), sql).unwrap();
        std::fs::write(app.join("tests/test_notes.py"), sql).unwrap();
        std::fs::write(
            app.join("stackvet.toml"),
            "manifest-version = 1\n[app]\nname = \"Example\"\n",
        )
        .unwrap();
        let this = Self {
            _root: root,
            app,
            home,
        };
        let made = this.sv(&["report", ".", "--no-tools"]);
        assert!(
            matches!(made.status.code(), Some(0 | 2)),
            "{}",
            String::from_utf8_lossy(&made.stderr)
        );
        this
    }

    fn sv(&self, args: &[&str]) -> Output {
        Command::new(env!("CARGO_BIN_EXE_sv"))
            .args(args)
            .current_dir(&self.app)
            .env("HOME", &self.home)
            .env("USERPROFILE", &self.home)
            .env_remove("XDG_CONFIG_HOME")
            .output()
            .unwrap()
    }

    fn report(&self) -> PathBuf {
        self.app.join("stackvet-report")
    }
}

fn out(o: &Output) -> String {
    String::from_utf8_lossy(&o.stdout).into_owned()
}

fn err(o: &Output) -> String {
    String::from_utf8_lossy(&o.stderr).into_owned()
}

#[test]
fn a_real_report_is_put_under_both_lists_and_left_as_it_was() {
    let app = App::reported("real");
    let file = app.report().join("report.json");
    let before = std::fs::read(&file).unwrap();
    let report: Value = serde_json::from_slice(&before).unwrap();
    let sql: Vec<(&str, &str)> = report["findings"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|f| f["cwe"].as_array().unwrap().iter().any(|c| c == "CWE-89"))
        .map(|f| {
            (
                f["location"]["file"].as_str().unwrap(),
                f["listed"].as_str().unwrap(),
            )
        })
        .collect();
    assert!(
        sql.contains(&("notes.py", "to-fix")) && sql.contains(&("tests/test_notes.py", "apart")),
        "the app was not found to have what this test is about: {sql:?}"
    );

    let page = app.sv(&["export", "--weaknesses"]);
    assert_eq!(page.status.code(), Some(0), "{}", err(&page));
    let page = out(&page);
    let row = |start: &str| {
        page.lines()
            .find(|l| l.starts_with(start))
            .unwrap_or_else(|| panic!("no row {start} in {page}"))
            .to_owned()
    };
    assert!(
        row("| A05 | Injection |").starts_with("| A05 | Injection | 1 | 1 | "),
        "{page}"
    );
    // A real rule of `sv`'s reads code for it, and it ran.
    assert!(
        row("| 3 | ").ends_with("(CWE-89) | 1 | 1 | yes |"),
        "{page}"
    );
    // The rules that find keys are counted with the rest: with neither file's alone is the row right.
    let of = |files: &[&str]| -> usize {
        let looked: BTreeSet<String> = files
            .iter()
            .flat_map(|f| data(f)["rules"].as_array().unwrap().clone())
            .flat_map(|r| strings(&r["cwe"]))
            .collect();
        let lists = data("weakness-lists.json");
        let a07 = strings(&lists["lists"][0]["headings"][6]["cwe"]);
        a07.iter().filter(|c| looked.contains(*c)).count()
    };
    let both = of(&["ast-rules.json", "secret-rules.json"]);
    assert!(both > of(&["ast-rules.json"]) && both > of(&["secret-rules.json"]));
    assert!(
        row("| A07 |").ends_with(&format!("| {both} of 36 |")),
        "{page}"
    );
    // What `sv` reads code for nothing of is said, with the real rules.
    assert!(row("| A09 |").ends_with("| none of 5 |"), "{page}");
    assert!(page.contains("`notes.py:5`"), "{page}");
    assert_eq!(std::fs::read(&file).unwrap(), before);

    // From the report folder itself, and into a file, the page is the same.
    let kept = app.home.join("page.md");
    let written = app.sv(&[
        "export",
        "--weaknesses",
        "stackvet-report",
        "--out",
        kept.to_str().unwrap(),
    ]);
    assert_eq!(written.status.code(), Some(0), "{}", err(&written));
    assert!(err(&written).contains("the page of weakness lists"));
    assert_eq!(std::fs::read_to_string(&kept).unwrap(), page);
}

#[test]
fn a_report_changed_since_and_a_file_inside_the_report_are_refused() {
    let app = App::reported("changed");
    let inside = app.report().join("page.md");
    let refused = app.sv(&["export", "--weaknesses", "--out", inside.to_str().unwrap()]);
    assert_eq!(refused.status.code(), Some(3));
    assert!(err(&refused).contains("inside the report folder"));
    assert!(!inside.exists());

    // A thing to fix called one listed apart, so that the page would count it as nothing to do.
    let file = app.report().join("report.json");
    let text = std::fs::read_to_string(&file).unwrap();
    let edited = text.replace("\"listed\": \"to-fix\"", "\"listed\": \"apart\"");
    assert_ne!(edited, text, "nothing was changed");
    std::fs::write(&file, edited).unwrap();
    let changed = app.sv(&["export", "--weaknesses"]);
    assert_eq!(changed.status.code(), Some(3));
    assert!(changed.stdout.is_empty(), "{}", out(&changed));
    assert!(
        err(&changed).contains("cannot show it wrote"),
        "{}",
        err(&changed)
    );
}

#[test]
fn one_format_is_asked_for_and_not_two() {
    let app = App::reported("formats");
    let two = app.sv(&["export", "--oscal", "--weaknesses"]);
    assert_eq!(two.status.code(), Some(3));
    assert!(err(&two).contains("one format at a time"), "{}", err(&two));
    let none = app.sv(&["export"]);
    assert_eq!(none.status.code(), Some(3));
    assert!(
        err(&none).contains("--oscal") && err(&none).contains("--weaknesses"),
        "{}",
        err(&none)
    );
}
