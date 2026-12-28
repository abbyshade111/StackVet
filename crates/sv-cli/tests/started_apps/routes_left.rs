//! A route in the code that no question reached leaves V8.2.1 checked in part (backlog 1002; ADR-173, Later), against a
//! real app: copies of `examples/notes-with-users`, whose own routes `sv` cannot read, each given a file that writes them as
//! Flask does. One names only pages the run asks for, and the others a page meant for everybody more, which leaves the
//! credit whole only when the app's owner confirmed it (backlog 1003; ADR-176). Real containers and the real binary. With no container backend, V8.2.1 must not be credited, and that is what is checked instead (a failure
//! under `SV_REQUIRE_BACKEND=1`).

#![cfg(unix)]

use serde_json::Value;
use std::path::{Path, PathBuf};

/// Pages the example's stackvet.toml names, so the run asks for each.
const ASKED: &[&str] = &["/account", "/notes", "/admin"];

/// A page the copy with it shows anybody, as the example shows its front page.
const PRICES: &str = "        if self.path == \"/prices\":\n            return self.send(200, page(\"Prices\", \"Free.\"))\n";

/// Lists `/prices` as meant for everybody, has the app serve it, and has the owner confirm it when `confirmed`, with a key
/// made in the folder this returns.
fn meant_for_everybody(app: &Path, confirmed: bool) -> PathBuf {
    let change = |file: &str, from: &str, to: &str| {
        let text = std::fs::read_to_string(app.join(file)).unwrap();
        assert!(text.contains(from), "the setup: {file} has {from:?}");
        std::fs::write(app.join(file), text.replacen(from, to, 1)).unwrap();
    };
    let front = "        if self.path == \"/\":\n";
    change("app.py", front, &format!("{PRICES}{front}"));
    change(
        "stackvet.toml",
        "\nprivate = [",
        "\npublic = [\"/prices\"]\nprivate = [",
    );
    let config = app.with_extension("config");
    std::fs::remove_dir_all(&config).ok();
    if confirmed {
        let folder = config.join(sv_frameworks::names::CONFIG_DIR);
        let key = sv_check::signed::SigningKey::make_in(&folder, None).unwrap();
        let of = sv_check::seal::App::of(app).unwrap();
        assert!(sv_check::signed::trust_here(&folder, &key, &of).unwrap());
        let entry = sv_manifest::PublicReview {
            pages: vec!["/prices".to_owned()],
            by: "owner".to_owned(),
            on: "2026-12-28".to_owned(),
            seal: None,
        };
        let fields = sv_check::seal::public_review_fields(&entry);
        let seal = key
            .for_app(&of)
            .seal(&sv_check::seal::as_strs(&fields))
            .unwrap();
        let path = app.join("stackvet.toml");
        let text = std::fs::read_to_string(&path).unwrap()
            + &format!(
                "\n[public-review]\npages = [\"/prices\"]\nby = \"owner\"\non = \"2026-12-28\"\nseal = \"{seal}\"\n"
            );
        std::fs::write(path, text).unwrap();
    }
    config
}

/// The example, copied into Cargo's scratch folder beside the build, which every Mac backend shares (see
/// `killed_run.rs`), with `routes` written in a file of its own that the app never loads.
fn app(tag: &str, routes: &[&str]) -> PathBuf {
    let example = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/notes-with-users");
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("sv-routes-left-{tag}-{}", std::process::id()));
    std::fs::remove_dir_all(&dir).ok();
    std::fs::create_dir_all(&dir).unwrap();
    for file in ["app.py", "seed.py", "common-passwords.txt", "stackvet.toml"] {
        std::fs::copy(example.join(file), dir.join(file)).unwrap();
    }
    let code: String = routes
        .iter()
        .enumerate()
        .map(|(n, path)| format!("@app.route(\"{path}\")\ndef page_{n}():\n    pass\n\n"))
        .collect();
    std::fs::write(dir.join("routes.py"), code).unwrap();
    // The setup: the folder reaches a container, or the test says why it cannot run here (backlog 0811).
    sv_run::test_support::assert_reaches_containers(&dir);
    dir
}

/// How many routes the report says were read and left, and what it says of V8.2.1; `None` for the last two when there
/// is no container backend.
fn reported(app: &Path, config: Option<&Path>) -> (u64, Option<(u64, String)>) {
    let mut sv = sv_cli::test_support::sv_command(env!("CARGO_BIN_EXE_sv"));
    if let Some(config) = config {
        sv.env_remove(sv_check::signed::TRUSTED_VARIABLE)
            .env("XDG_CONFIG_HOME", config);
    }
    let out = sv
        .args(["report", "--no-tools", "--run"])
        .arg(app)
        .output()
        .expect("sv runs");
    let text = std::fs::read_to_string(
        app.join(sv_scan::ecosystems::DEFAULT_REPORT_DIR)
            .join("report.json"),
    )
    .unwrap_or_else(|e| panic!("no report ({e}): {}", String::from_utf8_lossy(&out.stderr)));
    let json: Value = serde_json::from_str(&text).unwrap();
    let routes = &json["unasked_routes"];
    let read = routes["read"].as_u64().expect("how many were read");
    let status = json["requirements"]
        .as_array()
        .into_iter()
        .flatten()
        .find(|r| r["id"] == "V8.2.1")
        .and_then(|r| r["status"].as_str())
        .expect("V8.2.1 applies to an app with sign-in")
        .to_owned();
    if sv_run::detect().is_err() {
        assert_ne!(
            std::env::var("SV_REQUIRE_BACKEND").as_deref(),
            Ok("1"),
            "SV_REQUIRE_BACKEND=1 and there is no container backend here"
        );
        println!("no container backend here; checking the honest-absence path instead");
        sv_check::test_support::backend_may_be_absent();
        assert!(!status.starts_with("checked"), "{status}");
        return (read, None);
    }
    println!("container backend present; running the app for real");
    assert_eq!(routes["app_ran"], true, "{routes}");
    let left = routes["unasked"].as_u64().expect("how many were left");
    (read, Some((left, status)))
}

#[test]
fn every_route_asked_about_leaves_the_credit_whole() {
    let app = app("none", ASKED);
    let (read, ran) = reported(&app, None);
    assert_eq!(read, 3, "the setup: the routes written are read");
    if let Some(ran) = ran {
        assert_eq!(ran, (0, "checked".to_owned()));
    }
    std::fs::remove_dir_all(&app).ok();
}

/// One page more, shown to anybody and listed as meant for everybody: with nobody's word on it the credit is in part, and
/// with the owner's it is whole.
fn one_page_more(tag: &str, confirmed: bool, expected: (u64, &str)) {
    let app = app(tag, &[ASKED, &["/prices"]].concat());
    let config = meant_for_everybody(&app, confirmed);
    let (read, ran) = reported(&app, Some(&config));
    assert_eq!(read, 4, "the setup: the routes written are read");
    if let Some((left, status)) = ran {
        assert_eq!((left, status.as_str()), expected);
    }
    std::fs::remove_dir_all(&app).ok();
    std::fs::remove_dir_all(&config).ok();
}

#[test]
fn one_route_nothing_asked_about_makes_it_checked_in_part() {
    one_page_more("one", false, (1, "checked-in-part"));
}

#[test]
fn a_page_the_owner_confirmed_as_meant_for_everybody_leaves_it_whole() {
    one_page_more("everybody", true, (0, "checked"));
}
