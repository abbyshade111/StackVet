//! Backlog 0824, through the whole command: each way in that `[stack.auth] pathways` does not name is in
//! `report.json` with a title and a fingerprint of its own, so one `sv review` verdict answers for one route; and the
//! route that revokes a token is not flagged beside the route that makes one.

const APP: &str = "\
from flask import Flask
app = Flask(__name__)

@app.post(\"/login\")
def login():
    return \"signed in\"

@app.post(\"/setup/token\")
def make_token():
    return \"a token\"

@app.post(\"/setup/token/revoke\")
def revoke_token():
    return \"revoked\"

@app.post(\"/auth/magic\")
def magic():
    return \"a link\"
";

const RULE: &str = "config.sign-in-pathway-not-listed";

#[test]
fn two_ways_in_one_file_are_two_findings_a_review_can_tell_apart() {
    let dir = sv_frameworks::scratch::Scratch::unmade(format!(
        "sv-pathways-one-each-{}",
        std::process::id()
    ));
    std::fs::remove_dir_all(&dir).ok();
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("app.py"), APP).unwrap();
    std::fs::write(
        dir.join("stackvet.toml"),
        "manifest-version = 1\n\n[app]\nname = \"Notes\"\naudience = \"customers\"\n\
         deployment = \"local-only\"\n\n[stack]\nlanguages = [\"python\"]\n\n\
         [stack.auth]\npathways = [\"/login\"]\n\n[capabilities]\nauth = true\n",
    )
    .unwrap();
    let out_dir = dir.join("report");
    let out = sv_cli::test_support::sv_command(env!("CARGO_BIN_EXE_sv"))
        .args(["report", dir.to_str().unwrap(), "--no-tools", "--out"])
        .arg(&out_dir)
        .output()
        .expect("sv runs");
    let json = std::fs::read_to_string(out_dir.join("report.json")).unwrap_or_default();
    std::fs::remove_dir_all(&dir).ok();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let report: serde_json::Value = serde_json::from_str(&json).expect("report.json is JSON");
    let found: Vec<(String, String, u64)> = report["findings"]
        .as_array()
        .expect("findings")
        .iter()
        .filter(|f| f["rule_id"] == RULE)
        .map(|f| {
            (
                f["title"].as_str().unwrap_or("").to_owned(),
                f["fingerprint"].as_str().unwrap_or("").to_owned(),
                f["location"]["line"].as_u64().unwrap_or(0),
            )
        })
        .collect();
    // The route that makes a token and the magic link; not `/login`, which the list names, and not the route that
    // revokes a token, which lets nobody in.
    let titles: Vec<&str> = found.iter().map(|(title, _, _)| title.as_str()).collect();
    assert_eq!(
        titles,
        [
            "A way into the app is not in stackvet.toml's list of sign-in pathways: a route, POST /setup/token",
            "A way into the app is not in stackvet.toml's list of sign-in pathways: a route, POST /auth/magic",
        ],
        "{found:?}"
    );
    assert_eq!(found[0].2, 8, "{found:?}");
    assert!(!found[0].1.is_empty(), "{found:?}");
    assert_ne!(found[0].1, found[1].1, "one fingerprint for two routes");
}
