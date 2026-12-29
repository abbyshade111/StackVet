//! `sv sbom --services` prints the outside services an app depends on as CycloneDX 1.6 (backlog 1013, ADR-185): valid by
//! CycloneDX's own schema, only when asked, by host name alone, and with nothing credited for it, however full it is.

use serde_json::{Value, json};
use sv_frameworks::scratch::Scratch;

#[path = "fixtures/cyclonedx-1.6/check.rs"]
mod cyclonedx_schema;
use cyclonedx_schema::schema_errors;

fn sv(args: &[&str]) -> std::process::Output {
    sv_cli::test_support::sv_command(env!("CARGO_BIN_EXE_sv"))
        .args(args)
        .output()
        .expect("sv runs")
}

fn printed(args: &[&str]) -> (Value, String) {
    let out = sv(args);
    let said = String::from_utf8_lossy(&out.stderr).into_owned();
    assert!(out.status.success(), "{said}");
    (
        serde_json::from_slice(&out.stdout).expect("CycloneDX JSON"),
        said,
    )
}

fn secret() -> String {
    ["s3cr3t", "word"].concat()
}

fn settings(apis: &str, more: &str) -> String {
    format!(
        "manifest-version = 1\n[app]\nname = \"Example\"\nlevel = 3\n[capabilities]\n{apis}\n{more}"
    )
}

fn entry(name: &str) -> String {
    format!(
        "[[outside-service]]\nname = \"{name}\"\npurpose = \"payments\"\nsends = [\"email addresses\"]\n"
    )
}

/// An app with one of everything the list can hold.
fn everything(label: &str, toml: &str) -> Scratch {
    let dir = Scratch::unmade(format!("sv-services-cli-{label}-{}", std::process::id()));
    std::fs::remove_dir_all(&dir).ok();
    std::fs::create_dir_all(&dir).unwrap();
    let secret = secret();
    let code = format!(
        "await fetch('https://u:{secret}@api.a.io/{secret}?k={secret}');\nconst DB_URL = 'postgres://u:{secret}/x@db.a.io/app';\n\
         const BASE_URL = `https://${{ref}}.supabase.co`;\nfetch(`https://${{host}}`);\nconst all = ['https://e.io/{secret}'];\n"
    );
    for (name, text) in [
        ("stackvet.toml", toml),
        ("app.js", &code),
        (
            "package.json",
            r#"{"name": "x", "dependencies": {"stripe": "1.0.0"}}"#,
        ),
    ] {
        std::fs::write(dir.join(name), text).unwrap();
    }
    dir
}

#[test]
fn a_list_with_one_of_everything_is_valid_and_holds_no_part_of_an_address_but_its_host() {
    let toml = settings(
        "external-apis = [\"api.a.io\", \"named.io\"]",
        &entry("api.a.io"),
    );
    let dir = everything("valid", &toml);
    let out = sv(&["sbom", dir.to_str().unwrap(), "--services"]);
    let (list, said) = printed(&["sbom", dir.to_str().unwrap(), "--services"]);
    assert_eq!(schema_errors(&list), Vec::<String>::new());
    let names: Vec<&str> = (list["services"].as_array().unwrap().iter())
        .map(|s| s["name"].as_str().unwrap())
        .collect();
    // The setup: each kind is in it, so its being valid is about all of them.
    assert_eq!(
        names,
        [
            "*.supabase.co",
            "api.a.io",
            "api.stripe.com",
            "db.a.io",
            "named.io"
        ]
    );
    assert!(
        said.contains(
            "not named by `external-apis` in stackvet.toml: *.supabase.co, api.stripe.com, db.a.io"
        ),
        "{said}"
    );
    assert!(
        said.contains("and not seen: named.io") && said.contains("so not listed: e.io"),
        "{said}"
    );
    let all = format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(!all.contains(&secret()), "more than a host was written");
    // The check can fail: a word CycloneDX does not have is turned away.
    let mut wrong = list.clone();
    wrong["services"][0]["host"] = json!("a.io");
    assert!(!schema_errors(&wrong).is_empty());
}

#[test]
fn it_is_printed_only_when_asked_and_not_together_with_another_list() {
    let dir = everything("asked", &settings("", ""));
    let path = dir.to_str().unwrap();
    for other in [
        &["sbom", path][..],
        &["sbom", path, "--crypto"],
        &["sbom", path, "--models"],
    ] {
        assert!(printed(other).0["services"].is_null(), "{other:?}");
    }
    for other in ["--crypto", "--models"] {
        let both = sv(&["sbom", path, "--services", other]);
        assert!(!both.status.success() && both.stdout.is_empty(), "{other}");
    }
}

#[test]
fn a_settings_file_that_cannot_be_read_is_said() {
    let dir = everything(
        "broken",
        &settings("", "[[outside-service]]\nname = \"a.io\"\nfor = \"x\"\n"),
    );
    let (list, said) = printed(&["sbom", dir.to_str().unwrap(), "--services"]);
    assert!(
        said.contains("everything stackvet.toml gives, as it could not be read"),
        "{said}"
    );
    assert_eq!(list["compositions"][0]["aggregate"], "incomplete");
}

/// Every requirement's status in the report on `dir`.
fn statuses(dir: &Scratch) -> Value {
    let out = dir.join("report");
    std::fs::remove_dir_all(&out).ok();
    let run = sv(&[
        "report",
        dir.to_str().unwrap(),
        "--no-tools",
        "--out",
        out.to_str().unwrap(),
    ]);
    let report = std::fs::read_to_string(out.join("report.json"))
        .unwrap_or_else(|e| panic!("{e}: {}", String::from_utf8_lossy(&run.stderr)));
    std::fs::remove_dir_all(&out).ok();
    let report: Value = serde_json::from_str(&report).unwrap();
    let all: Vec<Value> = (report["requirements"]
        .as_array()
        .expect("requirements")
        .iter())
    .map(|r| json!([r["id"], r["status"]]))
    .collect();
    json!(all)
}

/// ADR-169: made to fool it. Every service has its entry, and the finished list is in the app's folder.
#[test]
fn a_full_list_and_full_entries_change_no_requirement_s_status() {
    let apis = "external-apis = [\"a.io\", \"stripe.com\", \"supabase.co\"]";
    let dir = everything("credit", &settings(apis, ""));
    let before = statuses(&dir);
    for id in ["V13.1.1", "V13.2.4"] {
        assert!(
            before.to_string().contains(id),
            "the setup: {id} is in the report"
        );
    }
    let entries: String = ["a.io", "stripe.com", "supabase.co"].map(entry).concat();
    std::fs::write(dir.join("stackvet.toml"), settings(apis, &entries)).unwrap();
    let list = sv(&["sbom", dir.to_str().unwrap(), "--services"]).stdout;
    let list = String::from_utf8(list).unwrap();
    assert!(
        !list.contains("not known for") && !list.contains("not-in-external-apis"),
        "the setup: {list}"
    );
    std::fs::write(
        dir.join("services.cdx.json"),
        list.replace("incomplete", "complete"),
    )
    .unwrap();
    assert_eq!(statuses(&dir), before);
}
