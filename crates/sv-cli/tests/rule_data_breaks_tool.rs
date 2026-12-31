//! Backlog 0975, ADR-191: `tools/rule_data_breaks.py` changes one entry of the rule data at a time, on a copy, and lists
//! the changes no test notices. The whole run takes over an hour, so this runs the script's self-test, which holds that
//! a run that tested nothing, or never read the copy, gives no list; and checks that the script finds every entry.

use std::path::PathBuf;
use std::process::Command;

fn said(args: &[&str]) -> String {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let out = Command::new("python3")
        .arg("-I")
        .arg(root.join("tools/rule_data_breaks.py"))
        .args(args)
        .current_dir(&root)
        .output()
        .expect("python3 runs");
    let text = format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(out.status.success(), "{text}");
    text
}

fn entries(file: &str, list: &str) -> Vec<serde_json::Value> {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../data")
        .join(file);
    let text = std::fs::read_to_string(path).expect("the data file is read");
    let file: serde_json::Value = serde_json::from_str(&text).expect("the data file is JSON");
    file[list].as_array().expect("a list of entries").clone()
}

#[test]
fn a_run_that_learned_nothing_gives_no_list() {
    let text = said(&["--self-test"]);
    assert!(
        text.contains("rule_data_breaks: self-test passed"),
        "{text}"
    );
}

#[test]
fn every_rule_language_and_default_is_tried() {
    let text = said(&["--list"]);
    let tried = |kind: &str| text.lines().filter(|l| l.starts_with(kind)).count();
    let rules = entries("ast-rules.json", "rules");
    let defaults = entries("config-defaults.json", "defaults");
    assert!(!rules.is_empty() && !defaults.is_empty());
    let languages: usize = rules
        .iter()
        .map(|r| r["queries"].as_object().expect("a query a language").len())
        .filter(|n| *n > 1)
        .sum();
    assert_eq!(tried("rule "), rules.len(), "{text}");
    assert_eq!(tried("language "), languages, "{text}");
    assert_eq!(tried("default "), defaults.len(), "{text}");
    assert_eq!(tried("flip "), defaults.len(), "{text}");
}
