//! Java, .NET, and Swift apps compared with known vulnerabilities, end to end through the binary (backlog 0892; ADR-189): the
//! words and the exit status a pipeline sees, and what the report says of a comparison with a short list.

use std::path::Path;
use sv_frameworks::scratch::Scratch;

const PINS: &str = r#"{"pins":[{"identity":"swift-nio","kind":"remoteSourceControl",
    "location":"https://github.com/apple/swift-nio.git","state":{"revision":"a","version":"VERSION"}}],"version":2}"#;

/// An app with these files, beside a record for one package of each kind.
fn setup(name: &str, files: &[(&str, &str)]) -> Scratch {
    let root = Scratch::new(format!("sv-audit-more-kinds-{name}-{}", std::process::id()));
    let write = |path: &str, text: &str| {
        let path = root.path().join(path);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    };
    for (path, text) in files {
        write(&format!("app/{path}"), text);
    }
    write(
        "app/stackvet.toml",
        "manifest-version = 1\n[app]\nname = \"Audited\"\n",
    );
    for (id, osv, package, fixed) in [
        (
            "GHSA-java",
            "Maven",
            "org.apache.logging.log4j:log4j-core",
            "2.15.0",
        ),
        ("GHSA-net", "NuGet", "Newtonsoft.Json", "13.0.1"),
        (
            "GHSA-swift",
            "SwiftURL",
            "github.com/apple/swift-nio",
            "2.39.1",
        ),
    ] {
        write(
            &format!("osv/{id}.json"),
            &format!(
                r#"{{"id":"{id}","summary":"A vulnerability.","published":"2020-07-15T00:00:00Z",
                    "affected":[{{"package":{{"ecosystem":"{osv}","name":"{package}"}},
                    "ranges":[{{"type":"ECOSYSTEM","events":[{{"introduced":"0"}},{{"fixed":"{fixed}"}}]}}]}}]}}"#
            ),
        );
    }
    root
}

fn sv(command: &str, root: &Path) -> (Option<i32>, String) {
    let mut sv = sv_cli::test_support::sv_command(env!("CARGO_BIN_EXE_sv"));
    sv.arg(command).arg(root.join("app"));
    sv.arg("--advisories").arg(root.join("osv"));
    if command == "report" {
        sv.arg("--out").arg(root.join("report"));
    }
    let out = sv.output().expect("sv runs");
    let said = [out.stdout, out.stderr].map(|s| String::from_utf8_lossy(&s).into_owned());
    // Lines are folded for a terminal, and where is not what is asked.
    let words: Vec<&str> = said.iter().flat_map(|s| s.split_whitespace()).collect();
    (out.status.code(), words.join(" "))
}

fn nuget(version: &str) -> String {
    format!(
        r#"{{"version":1,"dependencies":{{"net8.0":{{"Newtonsoft.Json":{{"type":"Direct","resolved":"{version}"}}}}}}}}"#
    )
}

#[test]
fn a_dotnet_app_passes_on_its_lockfile_and_fails_on_an_old_package() {
    let app = setup(
        "net-old",
        &[
            ("Api.csproj", "<Project/>"),
            ("packages.lock.json", &nuget("12.0.3")),
        ],
    );
    let (code, said) = sv("audit", app.path());
    assert_eq!(code, Some(1), "{said}");
    assert!(
        said.contains("Newtonsoft.Json") && said.contains("13.0.1"),
        "{said}"
    );

    let app = setup(
        "net-new",
        &[
            ("Api.csproj", "<Project/>"),
            ("packages.lock.json", &nuget("13.0.3")),
        ],
    );
    let (code, said) = sv("audit", app.path());
    assert_eq!(code, Some(0), "{said}");
}

#[test]
fn an_old_log4j_written_in_a_pom_is_found_and_a_new_one_is_not_a_pass() {
    let pom = |version: &str| {
        format!(
            "<project><dependencies><dependency><groupId>org.apache.logging.log4j</groupId><artifactId>log4j-core</artifactId><version>{version}</version></dependency></dependencies></project>"
        )
    };
    let app = setup("pom-old", &[("pom.xml", &pom("2.14.1"))]);
    let (code, said) = sv("audit", app.path());
    assert_eq!(code, Some(1), "{said}");
    assert!(said.contains("log4j-core"), "{said}");

    let app = setup("pom-new", &[("pom.xml", &pom("2.17.1"))]);
    let (code, said) = sv("audit", app.path());
    assert_eq!(code, Some(2), "{said}");
    assert!(said.contains("Maven has no lockfile"), "{said}");
}

#[test]
fn a_swift_app_with_nothing_found_is_not_a_pass_and_says_why() {
    let app = setup(
        "swift",
        &[
            ("Package.swift", "//"),
            ("Package.resolved", &PINS.replace("VERSION", "2.40.0")),
        ],
    );
    let few = "only 1 record about Swift (Swift Package Manager)";
    let (code, said) = sv("audit", app.path());
    assert_eq!(code, Some(2), "{said}");
    assert!(said.contains(few), "{said}");

    let out = app.path().join("report");
    let (_, printed) = sv("report", app.path());
    let report = std::fs::read_to_string(out.join("report.json"))
        .unwrap_or_else(|e| panic!("{e}: {printed}"));
    let report: serde_json::Value = serde_json::from_str(&report).unwrap();
    let compared = (report["examined"].as_array().unwrap().iter())
        .find(|e| e["rules"] == "advisory.")
        .expect("the comparison is in the report");
    assert!(compared.to_string().contains(few), "{compared}");
    assert!(
        report["gaps"]
            .to_string()
            .contains("beyond the few on record"),
        "{}",
        report["gaps"]
    );

    let app = setup(
        "swift-old",
        &[
            ("Package.swift", "//"),
            ("Package.resolved", &PINS.replace("VERSION", "2.39.0")),
        ],
    );
    let (code, said) = sv("audit", app.path());
    assert_eq!(code, Some(1), "{said}");
}
