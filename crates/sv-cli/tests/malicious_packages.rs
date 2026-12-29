//! A dependency recorded as malicious (backlog 0891), end to end through the binary: `sv audit` prints it before every
//! vulnerability, however serious and however late, and both files say so for a program to read (ADR-181).

use serde_json::Value;

fn record(id: &str, name: &str, rest: &str) -> String {
    format!(
        r#"{{"id":"{id}","summary":"About {name}.","published":"2020-07-15T00:00:00Z"{rest},
            "affected":[{{"package":{{"ecosystem":"npm","name":"{name}"}},
            "ranges":[{{"type":"SEMVER","events":[{{"introduced":"0"}}]}}]}}]}}"#
    )
}

#[test]
fn a_malicious_package_is_said_first_and_told_apart_in_both_files() {
    let root = sv_frameworks::scratch::Scratch::new("sv-malicious-packages");
    let (dir, osv, out) = (root.join("app"), root.join("osv"), root.join("out"));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::create_dir_all(&osv).unwrap();
    let write = |at: std::path::PathBuf, text: &str| std::fs::write(at, text).unwrap();
    write(
        dir.join("package.json"),
        r#"{"name":"demo","version":"1.0.0","dependencies":{"aaa":"1.0.0","loadsh":"1.0.0"}}"#,
    );
    write(
        dir.join("package-lock.json"),
        r#"{"name":"demo","version":"1.0.0","lockfileVersion":3,"packages":{"":{"name":"demo","version":"1.0.0"},
           "node_modules/aaa":{"version":"1.0.0"},"node_modules/loadsh":{"version":"1.0.0"}}}"#,
    );
    write(
        dir.join("stackvet.toml"),
        "[app]\nname = \"demo\"\n\n[policy]\nfix-within-days = { critical = 30, high = 30, medium = 36500, low = 36500 }\n",
    );
    let critical = r#","severity":[{"type":"CVSS_V3","score":"CVSS:3.1/AV:N/AC:L/PR:N/UI:N/S:U/C:H/I:H/A:H"}]"#;
    write(osv.join("a.json"), &record("GHSA-late", "aaa", critical));
    write(osv.join("b.json"), &record("MAL-2020-1", "loadsh", ""));

    let sv = |args: &[&str]| {
        let said = sv_cli::test_support::sv_command(env!("CARGO_BIN_EXE_sv"))
            .args(args)
            .env_remove("SV_ADVISORY_DIR")
            .output()
            .unwrap();
        String::from_utf8_lossy(&said.stdout).into_owned()
    };
    let (d, o) = (dir.to_str().unwrap(), osv.to_str().unwrap());
    let printed = sv(&[
        "audit",
        d,
        "--advisories",
        o,
        "--out",
        out.to_str().unwrap(),
    ]);
    sv(&["report", d, "--advisories", o]);

    assert!(
        printed.contains("1 record of a malicious package and 1 known vulnerability:"),
        "{printed}"
    );
    let at = |text: &str| {
        printed
            .find(text)
            .unwrap_or_else(|| panic!("no {text:?} in {printed}"))
    };
    assert!(at("Malicious, to be taken out now") < at("loadsh 1.0.0 is known to be malicious"));
    assert!(at("loadsh 1.0.0 is known to be malicious") < at("Past the time frame you set"));
    assert!(at("Past the time frame you set") < at("aaa 1.0.0 has a known vulnerability"));

    for file in [
        out.join("audit.json"),
        sv_scan::ecosystems::default_report_dir_in(&dir).join("report.json"),
    ] {
        let read: Value = serde_json::from_str(&std::fs::read_to_string(&file).unwrap()).unwrap();
        let mut said: Vec<(String, bool, bool, String)> = read["findings"]
            .as_array()
            .unwrap()
            .iter()
            .filter_map(|f| f.get("vulnerability").map(|v| (f, v)))
            .map(|(f, v)| {
                (
                    v["package"].as_str().unwrap().to_owned(),
                    v["malicious"].as_bool().unwrap(),
                    v.get("due").is_some(),
                    f["severity"].as_str().unwrap().to_owned(),
                )
            })
            .collect();
        said.sort();
        assert_eq!(
            said,
            [
                ("aaa".to_owned(), false, true, "critical".to_owned()),
                ("loadsh".to_owned(), true, false, "critical".to_owned()),
            ],
            "{}",
            file.display()
        );
    }
}
