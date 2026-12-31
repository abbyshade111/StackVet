//! `cv export --oscal` (backlog 0735; ADR-157, Later, 10 December 2026): a report of `cv check` whose seal holds, as
//! OSCAL assessment results, made by `sv`'s own builder, held to NIST's own schema for OSCAL 1.2.3 offline, in `cv`'s
//! name, and concluding no more than ADR-156 allows: *needs attention* is `not-satisfied`, *checked in part* and *not
//! verified* conclude nothing.

use serde_json::Value;
use std::path::PathBuf;

fn data(file: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../data")
        .join(file)
}

fn schema_errors(document: &Value) -> Vec<String> {
    let schema: Value = serde_json::from_str(
        &std::fs::read_to_string(data("oscal-assessment-results-1.2.3.schema.json")).unwrap(),
    )
    .unwrap();
    let id = schema["$id"]
        .as_str()
        .expect("the schema names itself")
        .to_owned();
    let mut schemas = boon::Schemas::new();
    let mut compiler = boon::Compiler::new();
    compiler.enable_format_assertions();
    compiler
        .add_resource(&id, schema)
        .expect("the schema loads");
    let index = compiler
        .compile(&id, &mut schemas)
        .expect("the schema compiles");
    match schemas.validate(document, index) {
        Ok(()) => Vec::new(),
        Err(e) => format!("{e:#}").lines().map(str::to_owned).collect(),
    }
}

struct Run {
    root: sv_frameworks::scratch::Scratch,
}

impl Run {
    /// `cv check` on a Django app with one cookie set safely and one not, sealed under the test's own key.
    fn new(test: &str) -> Run {
        let root = sv_frameworks::scratch::Scratch::unmade(format!(
            "cv-export-oscal-{test}-{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("shop/web")).unwrap();
        std::fs::create_dir_all(root.join("home")).unwrap();
        std::fs::write(root.join("shop/requirements.txt"), "Django==5.2\n").unwrap();
        std::fs::write(
            root.join("shop/web/settings.py"),
            "SESSION_COOKIE_SECURE = True\nCSRF_COOKIE_SECURE = False\n",
        )
        .unwrap();
        let run = Run { root };
        let ran = run.cv(&[
            "check",
            run.app().to_str().unwrap(),
            "--out",
            run.out().to_str().unwrap(),
            "--no-tools",
        ]);
        assert!(
            run.out().join(".configvet-report").is_file(),
            "the setup: the report was sealed: {}",
            ran.1
        );
        run
    }
    fn app(&self) -> PathBuf {
        self.root.join("shop")
    }
    fn out(&self) -> PathBuf {
        self.root.join("report")
    }
    fn cv(&self, args: &[&str]) -> (i32, String, String) {
        let ran = sv_frameworks::test_home::command(env!("CARGO_BIN_EXE_cv"))
            .args(args)
            .env("HOME", self.root.join("home"))
            .env_remove("XDG_CONFIG_HOME")
            .output()
            .unwrap();
        (
            ran.status.code().unwrap(),
            String::from_utf8_lossy(&ran.stdout).into_owned(),
            String::from_utf8_lossy(&ran.stderr).into_owned(),
        )
    }
    fn export(&self) -> (i32, String, String) {
        self.cv(&["export", "--oscal", self.out().to_str().unwrap()])
    }
}

fn status_of<'a>(report: &'a Value, id: &str) -> &'a str {
    report["requirements"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["id"] == id)
        .unwrap_or_else(|| panic!("no row for {id}"))["status"]
        .as_str()
        .unwrap()
}

#[test]
fn a_sealed_report_exports_to_a_document_nists_schema_accepts_in_cv_s_name() {
    let run = Run::new("valid");
    let (code, out, err) = run.export();
    assert_eq!(code, 0, "{err}");
    let document: Value = serde_json::from_str(&out).expect("the document is JSON");
    let errors = schema_errors(&document);
    assert!(errors.is_empty(), "NIST's schema: {errors:#?}");
    let meta = &document["assessment-results"]["metadata"];
    assert_eq!(
        meta["title"],
        "ConfigVet results for shop against OWASP ASVS 5.0.0"
    );
    assert!(
        meta["version"].as_str().unwrap().starts_with("cv "),
        "{}",
        meta["version"]
    );
    let props = meta["props"].to_string();
    assert!(
        props.contains("\"cv-version\"") && props.contains("\"report-seal\""),
        "{props}"
    );
    assert!(
        !props.contains("\"sv-"),
        "a cv document names nothing of sv's: {props}"
    );
    // Only cv's own component: the app's tests and the AI coding tool are sv's observers.
    let components =
        &document["assessment-results"]["results"][0]["local-definitions"]["components"];
    assert_eq!(components.as_array().unwrap().len(), 1, "{components}");
    assert_eq!(components[0]["title"], "cv (ConfigVet)");
}

#[test]
fn it_concludes_only_what_adr_156_allows() {
    let run = Run::new("concludes");
    let report: Value =
        serde_json::from_str(&std::fs::read_to_string(run.out().join("report.json")).unwrap())
            .unwrap();
    assert_eq!(
        status_of(&report, "V3.3.1"),
        "needs-attention",
        "the setup: the CSRF cookie is a finding"
    );
    assert!(
        report["requirements"]
            .as_array()
            .unwrap()
            .iter()
            .any(|r| r["status"] == "not-verified"),
        "the setup: something was not verified"
    );
    let (_, out, _) = run.export();
    let document: Value = serde_json::from_str(&out).unwrap();
    let result = &document["assessment-results"]["results"][0];
    let findings = result["findings"].as_array().unwrap();
    for f in findings {
        let target = f["target"]["target-id"].as_str().unwrap();
        let id = target.strip_suffix("_obj").unwrap().to_ascii_uppercase();
        let status = status_of(&report, &id);
        assert_eq!(
            status, "needs-attention",
            "only needs attention is concluded: {f}"
        );
        assert_eq!(f["target"]["status"]["state"], "not-satisfied", "{f}");
    }
    assert!(
        findings
            .iter()
            .any(|f| f["target"]["target-id"] == "v3.3.1_obj"),
        "{findings:?}"
    );
    // Nothing not verified is observed, let alone concluded.
    let observed = result["observations"].to_string();
    for row in report["requirements"].as_array().unwrap() {
        if row["status"] == "not-verified" {
            assert!(
                !observed.contains(&format!("\"{}: ", row["id"].as_str().unwrap())),
                "{row}"
            );
        }
    }
}

#[test]
fn a_changed_report_is_refused_and_the_file_never_goes_into_the_report_folder() {
    let run = Run::new("refused");
    let inside = run.out().join("results.oscal.json");
    let (code, _, err) = run.cv(&[
        "export",
        "--oscal",
        run.out().to_str().unwrap(),
        "--out",
        inside.to_str().unwrap(),
    ]);
    assert_eq!(code, 3, "{err}");
    assert!(err.contains("inside the report folder"), "{err}");
    assert!(!inside.exists());

    let elsewhere = run.root.join("results.oscal.json");
    let (code, out, err) = run.cv(&[
        "export",
        "--oscal",
        run.out().to_str().unwrap(),
        "--out",
        elsewhere.to_str().unwrap(),
    ]);
    assert_eq!(code, 0, "{err}");
    assert!(out.contains("Wrote"), "{out}");
    assert!(elsewhere.is_file());

    let report = std::fs::read_to_string(run.out().join("report.json")).unwrap();
    std::fs::write(
        run.out().join("report.json"),
        report.replacen("needs-attention", "checked", 1),
    )
    .unwrap();
    let (code, out, err) = run.export();
    // No result, so 3, as `sv export` ends (ADR-156; backlog 0872).
    assert_eq!(code, 3, "{out}{err}");
    assert!(
        out.is_empty(),
        "nothing exported from a changed report: {out}"
    );
    assert!(err.contains("cv cannot show it wrote the report"), "{err}");
}

#[test]
fn a_report_missing_its_sarif_file_is_refused() {
    // Without report.sarif the folder reads as a report of cv live, whose seal is over other files, so it does not
    // hold, and nothing is exported.
    let run = Run::new("partial");
    let partial = run.root.join("partial");
    std::fs::create_dir_all(&partial).unwrap();
    for f in ["report.json", ".configvet-report"] {
        std::fs::copy(run.out().join(f), partial.join(f)).unwrap();
    }
    let (code, out, err) = run.cv(&["export", "--oscal", partial.to_str().unwrap()]);
    // No result, so 3, as `sv export` ends (ADR-156; backlog 0872).
    assert_eq!(code, 3, "{err}");
    assert!(out.is_empty(), "{out}");
}

#[test]
fn a_real_report_of_cv_says_in_words_what_was_found_and_gives_each_its_title() {
    let run = Run::new("titles");
    let (code, out, err) = run.export();
    assert_eq!(code, 0, "{err}");
    let document: Value = serde_json::from_str(&out).unwrap();
    let result = &document["assessment-results"]["results"][0];
    let report: Value =
        serde_json::from_str(&std::fs::read_to_string(run.out().join("report.json")).unwrap())
            .unwrap();
    let found = report["checked"]["findings"].as_array().unwrap();
    assert!(!found.is_empty(), "the setup: cv found the unsafe cookie");
    for f in found {
        let (rule, fingerprint) = (
            f["rule_id"].as_str().unwrap(),
            f["fingerprint"].as_str().unwrap(),
        );
        let observation = result["observations"]
            .as_array()
            .unwrap()
            .iter()
            .find(|o| {
                o["props"].as_array().is_some_and(|all| {
                    all.iter()
                        .any(|p| p["name"] == "finding-title" && p["value"] == f["title"])
                })
            })
            .unwrap_or_else(|| panic!("no observation gives the title of {rule}"));
        let concluded = result["findings"]
            .as_array()
            .unwrap()
            .iter()
            .find(|c| c["title"] == observation["title"])
            .expect("the finding beside it");
        for of in [observation, concluded] {
            let says = of["description"].as_str().unwrap().replace('\\', "");
            assert!(says.contains(&format!("{rule} ({fingerprint})")), "{says}");
        }
    }
}
