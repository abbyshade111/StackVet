//! `sv compare --json` on two real reports of an app that gained a sign-in, a kind of data, and an outside service
//! (backlog 0999).

use serde_json::{Value, json};
use sv_frameworks::scratch::Scratch;

const BEFORE: &str = r#"manifest-version = 1
[app]
name = "Example"
audience = "customers"
deployment = "internet"
[data]
categories = ["contact"]
[capabilities]
auth = false
oauth = false
external-apis = ["api.sendgrid.com"]
"#;

#[test]
fn a_change_the_security_plan_speaks_of_can_be_read_by_a_program() {
    let root = Scratch::unmade(format!("sv-compare-json-{}", std::process::id()));
    std::fs::remove_dir_all(&root).ok();
    let (app, home) = (root.join("app"), root.join("home"));
    std::fs::create_dir_all(&app).unwrap();
    std::fs::create_dir_all(&home).unwrap();
    std::fs::write(app.join("app.py"), "print('hello')\n").unwrap();
    let sv = |args: &[&str]| {
        sv_cli::test_support::sv_command(env!("CARGO_BIN_EXE_sv"))
            .args(args)
            .current_dir(&root)
            .env("HOME", &home)
            .env_remove("XDG_CONFIG_HOME")
            .output()
            .unwrap()
    };
    let report = |manifest: &str, out: &str| {
        std::fs::write(app.join("stackvet.toml"), manifest).unwrap();
        let made = sv(&["report", "app", "--no-tools", "--out", out]);
        let said = String::from_utf8_lossy(&made.stderr);
        assert!(matches!(made.status.code(), Some(0..=2)), "{said}");
    };
    report(BEFORE, "older");
    let after = BEFORE
        .replace("auth = false\noauth = false", "auth = true\noauth = true")
        .replace("[\"contact\"]", "[\"contact\", \"health\"]")
        .replace(
            "[\"api.sendgrid.com\"]",
            "[\"api.sendgrid.com\", \"https://oauth2.googleapis.com/?key=not-shown\"]",
        );
    report(&after, "newer");

    let out = sv(&["compare", "older", "newer", "--json"]);
    let printed = String::from_utf8_lossy(&out.stdout);
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let said: Value = serde_json::from_str(&printed).expect("JSON and nothing else");
    assert_eq!(
        (&said["kind"], &said["compare_format"]),
        (&json!("compare"), &json!(1))
    );
    assert_eq!(said["newer"]["sv_can_show_it_wrote_it"], true);

    let is = &said["what_the_app_is"];
    assert_eq!(is["data_categories"]["new"], json!(["health"]));
    assert_eq!(
        is["outside_services"]["new"],
        json!(["oauth2.googleapis.com"])
    );
    assert!(
        !printed.contains("not-shown"),
        "only the host's name is kept"
    );
    for report in ["older", "newer"] {
        let kept = std::fs::read_to_string(root.join(report).join("report.json")).unwrap();
        assert!(
            !kept.contains("not-shown"),
            "{report}: only the host's name is kept"
        );
    }
    let answers = is["answers"].as_array().unwrap();
    let oauth = answers
        .iter()
        .find(|a| a["name"] == "oauth")
        .expect("oauth changed");
    assert_eq!(oauth["then"]["stackvet_toml"], false);
    assert_eq!(oauth["now"]["stackvet_toml"], true);

    let began: Vec<&str> = (said["requirements"].as_array().unwrap().iter())
        .filter(|r| r["change"] == "began-to-apply")
        .filter_map(|r| r["id"].as_str())
        .collect();
    assert!(
        began.iter().any(|id| id.starts_with("V10.")),
        "OAuth's own chapter: {began:?}"
    );
    let again = said["read_again"].as_array().unwrap();
    assert!(
        again
            .iter()
            .any(|c| c["control"].as_str().unwrap().starts_with("ia-")),
        "{again:#?}"
    );

    // The words are for a person, and an option it does not know is refused.
    let words = sv(&["compare", "older", "newer"]);
    assert!(String::from_utf8_lossy(&words.stdout).starts_with("What changed between two reports"));
    let refused = sv(&["compare", "older", "newer", "--jsn"]);
    assert!(!refused.status.success() && refused.stdout.is_empty());
}
