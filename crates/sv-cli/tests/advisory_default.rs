//! The default folder of downloaded vulnerability data, end to end through the binary (backlog 0893, ADR-179): named once in a
//! file, used by `sv audit`, `sv report`, and the MCP server, and not used, or not credited, when it should not be.

use serde_json::{Value, json};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use sv_check::advisories::Day;
use sv_frameworks::scratch::Scratch;

/// A folder with an npm app in `app`, a folder of data in `osv`, and a home of its own in `home`.
struct Setup(Scratch);

impl Setup {
    fn new(name: &str) -> Self {
        let dir = Scratch::new(format!("advisory-default-{name}"));
        let app = dir.path().join("app");
        std::fs::create_dir_all(app.join("osv")).unwrap();
        std::fs::create_dir_all(dir.path().join("osv")).unwrap();
        let config = dir
            .path()
            .join("home/.config")
            .join(sv_frameworks::names::CONFIG_DIR);
        std::fs::create_dir_all(config).unwrap();
        let example = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../examples/tested-notes/stackvet.toml");
        std::fs::copy(example, app.join("stackvet.toml")).unwrap();
        std::fs::write(
            app.join("package.json"),
            r#"{"name":"demo","version":"1.0.0","dependencies":{"lodash":"4.17.15"}}"#,
        )
        .unwrap();
        std::fs::write(
            app.join("package-lock.json"),
            r#"{"name":"demo","version":"1.0.0","lockfileVersion":3,"packages":{"":{"name":"demo"},
               "node_modules/lodash":{"version":"4.17.15"}}}"#,
        )
        .unwrap();
        Self(dir)
    }

    fn app(&self) -> PathBuf {
        self.0.path().join("app")
    }

    fn osv(&self) -> PathBuf {
        self.0.path().join("osv")
    }

    /// The default folder named, as the guide says to.
    fn name_default(&self, folder: &Path) {
        let config = self
            .0
            .path()
            .join("home/.config")
            .join(sv_frameworks::names::CONFIG_DIR);
        std::fs::write(
            config.join("advisory-folder"),
            format!("{}\n", folder.display()),
        )
        .unwrap();
    }

    fn sv(&self) -> Command {
        let mut sv = sv_cli::test_support::sv_command(env!("CARGO_BIN_EXE_sv"));
        sv.env_remove("XDG_CONFIG_HOME")
            .env("HOME", self.0.path().join("home"));
        sv
    }

    fn audit(&self, more: &[&str]) -> (i32, String) {
        said(
            self.sv()
                .arg("audit")
                .arg(self.app())
                .args(more)
                .output()
                .unwrap(),
        )
    }

    fn report(&self) -> Value {
        let out = self.0.path().join("report");
        let (code, text) = said(
            self.sv()
                .arg("report")
                .arg(self.app())
                .arg("--out")
                .arg(&out)
                .output()
                .unwrap(),
        );
        assert_eq!(code, 0, "{text}");
        serde_json::from_str(&std::fs::read_to_string(out.join("report.json")).unwrap()).unwrap()
    }

    /// What the MCP server answers `stackvet_check` with, whole.
    fn check_through_mcp(&self) -> String {
        let mut server = self
            .sv()
            .args(["mcp", "--root"])
            .arg(self.app())
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .unwrap();
        let mut stdin = server.stdin.take().unwrap();
        for message in [
            json!({"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-06-18","capabilities":{},"clientInfo":{"name":"t","version":"1"}}}),
            json!({"jsonrpc":"2.0","method":"notifications/initialized"}),
            json!({"jsonrpc":"2.0","id":2,"method":"tools/call","params":{"name":"stackvet_check","arguments":{}}}),
        ] {
            writeln!(stdin, "{message}").unwrap();
        }
        drop(stdin);
        let out = String::from_utf8(server.wait_with_output().unwrap().stdout).unwrap();
        let answer = out
            .lines()
            .filter_map(|line| serde_json::from_str::<Value>(line).ok())
            .find(|answer| answer["id"] == 2)
            .unwrap_or_else(|| panic!("no answer: {out}"));
        assert_ne!(answer["result"]["isError"], true, "{answer}");
        answer["result"].to_string()
    }
}

fn said(out: Output) -> (i32, String) {
    let text = format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    (out.status.code().unwrap(), text)
}

/// A record in `folder` about `package`, published `days` days ago.
fn record(folder: &Path, id: &str, package: &str, days: i64) {
    let published = Day(Day::today().unwrap().0 - days).show();
    let text = json!({
        "id": id, "summary": "A vulnerability.", "published": format!("{published}T00:00:00Z"),
        "affected": [{"package": {"ecosystem": "npm", "name": package},
            "ranges": [{"type": "ECOSYSTEM", "events": [{"introduced": "0"}, {"fixed": "99.0.0"}]}]}]
    });
    std::fs::write(folder.join(format!("{id}.json")), text.to_string()).unwrap();
}

fn status(report: &Value, id: &str) -> String {
    fn walk<'a>(v: &'a Value, id: &str) -> Option<&'a str> {
        match v {
            Value::Object(m)
                if m.get("id").and_then(Value::as_str) == Some(id) && m.contains_key("status") =>
            {
                m["status"].as_str()
            }
            Value::Object(m) => m.values().find_map(|x| walk(x, id)),
            Value::Array(a) => a.iter().find_map(|x| walk(x, id)),
            _ => None,
        }
    }
    walk(report, id)
        .unwrap_or_else(|| panic!("{id} is not in the report"))
        .to_owned()
}

fn examined(report: &Value) -> &Value {
    report["examined"]
        .as_array()
        .unwrap()
        .iter()
        .find(|e| e["rules"] == "advisory.")
        .expect("the comparison is in the report either way")
}

#[test]
fn a_folder_named_once_is_used_by_the_audit_the_report_and_the_mcp_server() {
    let s = Setup::new("used");
    record(&s.osv(), "GHSA-in-lodash", "lodash", 3);
    let (code, text) = s.audit(&[]);
    assert!(
        code == 2 && text.contains("advisory-folder"),
        "the setup, and how to set one: {text}"
    );
    assert!(
        !s.check_through_mcp().contains("GHSA-in-lodash"),
        "the setup"
    );

    s.name_default(&s.osv());
    let (code, text) = s.audit(&[]);
    assert_eq!(code, 1, "{text}");
    assert!(
        text.contains("your default folder") && text.contains("GHSA-in-lodash"),
        "{text}"
    );
    let report = s.report();
    assert!(
        report["findings"]
            .to_string()
            .contains("advisory.GHSA-in-lodash")
    );
    // Not among the options `sv review` repeats: it is read afresh, whatever it names by then.
    assert!(
        !report["run_record"]["options"]
            .to_string()
            .contains("--advisories")
    );
    let answer = s.check_through_mcp();
    assert!(answer.contains("GHSA-in-lodash"), "{answer}");
}

#[test]
fn a_recent_default_can_credit_and_one_a_month_old_cannot() {
    let s = Setup::new("old");
    s.name_default(&s.osv());
    record(&s.osv(), "GHSA-other", "not-in-this-app", 2);
    let (code, text) = s.audit(&[]);
    assert_eq!(code, 0, "{text}");
    let report = s.report();
    assert_eq!(status(&report, "V15.2.1"), "checked");
    assert_eq!(examined(&report)["state"], "ran");

    record(&s.osv(), "GHSA-other", "not-in-this-app", 45);
    let (code, text) = s.audit(&[]);
    assert_eq!(code, 2, "{text}");
    assert!(
        text.contains("more than 30 days ago") && text.contains("npm/all.zip"),
        "{text}"
    );
    let report = s.report();
    assert_eq!(status(&report, "V15.2.1"), "not-verified");
    let entry = examined(&report);
    assert!(
        entry["state"] == "partly" && entry["why"].to_string().contains("more than 30 days ago"),
        "{entry}"
    );
    assert!(
        report["gaps"]
            .to_string()
            .contains("published since the advisory data was downloaded")
    );
    // What it finds still stands.
    record(&s.osv(), "GHSA-in-lodash", "lodash", 45);
    assert_eq!(s.audit(&[]).0, 1);
    // Named for the run, the same folder is the person's choice, and its age is only said.
    std::fs::remove_file(s.osv().join("GHSA-in-lodash.json")).unwrap();
    let osv = s.osv();
    assert_eq!(s.audit(&["--advisories", osv.to_str().unwrap()]).0, 0);
}

/// Records about nothing, written into the app by the tool that writes the app.
#[test]
fn a_default_inside_the_app_earns_it_nothing() {
    let s = Setup::new("inside");
    let inside = s.app().join("osv");
    record(&inside, "GHSA-made-up", "not-in-this-app", 1);
    assert_eq!(
        s.audit(&["--advisories", inside.to_str().unwrap()]).0,
        0,
        "the setup: it looks clean"
    );
    s.name_default(&inside);
    let (code, text) = s.audit(&[]);
    assert!(
        code == 2 && text.contains("inside the app being checked"),
        "{text}"
    );
    let report = s.report();
    assert_eq!(status(&report, "V15.2.1"), "not-verified");
    assert_eq!(examined(&report)["state"], "not-run");
    assert!(
        report["gaps"]
            .to_string()
            .contains("inside the app being checked")
    );
}

#[test]
fn a_default_that_is_gone_is_said_and_stops_no_report() {
    let s = Setup::new("gone");
    s.name_default(&s.0.path().join("gone"));
    let (code, text) = s.audit(&[]);
    assert!(
        code == 2 && text.contains("there is no such folder"),
        "{text}"
    );
    assert!(
        s.report()["gaps"]
            .to_string()
            .contains("there is no such folder")
    );
    assert!(s.check_through_mcp().contains("there is no such folder"));
    // Asked for, so a pipeline that will not have a check left out is told.
    let out = s.0.path().join("strict");
    let strict = |s: &Setup| {
        let run = s
            .sv()
            .arg("report")
            .arg(s.app())
            .arg("--out")
            .arg(&out)
            .args(["--fail-on", "not-assessed"])
            .output()
            .unwrap();
        said(run)
    };
    let (code, text) = strict(&s);
    assert!(code == 2 && text.contains("advisory did not run"), "{text}");
}

/// The app's own packages were compared with recent data, and the ones in a folder set apart were not.
#[test]
fn an_old_default_is_said_for_the_packages_in_a_folder_set_apart_too() {
    let s = Setup::new("apart");
    s.name_default(&s.osv());
    record(&s.osv(), "GHSA-other", "not-in-this-app", 2);
    let manifest = s.app().join("stackvet.toml");
    std::fs::write(
        &manifest,
        "manifest-version = 1\n[app]\nname = \"Audited\"\n[stack]\nlanguages = [\"javascript\", \"rust\"]\n\
         [repository]\nnot-the-app = [\"examples\"]\n",
    )
    .unwrap();
    std::fs::create_dir_all(s.app().join("examples")).unwrap();
    let examples = s.app().join("examples");
    std::fs::write(
        examples.join("Cargo.toml"),
        "[package]\nname = \"x\"\nversion = \"1.0.0\"\n[dependencies]\nserde = \"1\"\n",
    )
    .unwrap();
    std::fs::write(
        examples.join("Cargo.lock"),
        "version = 3\n[[package]]\nname = \"serde\"\nversion = \"1.0.0\"\n\
         source = \"registry+https://github.com/rust-lang/crates.io-index\"\n",
    )
    .unwrap();
    let rust = |days| {
        record(&s.osv(), "RUSTSEC-other", "not-in-this-app", days);
        let file = s.osv().join("RUSTSEC-other.json");
        let text = std::fs::read_to_string(&file)
            .unwrap()
            .replace("npm", "crates.io");
        std::fs::write(file, text).unwrap();
    };
    rust(2);
    let (code, text) = s.audit(&[]);
    assert!(
        code == 0 && text.contains("1 package compared, and none matches"),
        "the setup: {text}"
    );
    rust(45);
    let (code, text) = s.audit(&[]);
    assert_eq!(code, 2, "{text}");
    assert!(
        text.contains("What was published since the data was downloaded is not in it")
            && !text.contains("1 package compared, and none matches"),
        "{text}"
    );
}

#[cfg(unix)]
#[test]
fn a_default_that_cannot_be_opened_stops_no_report_and_one_named_for_the_run_does() {
    use std::os::unix::fs::PermissionsExt;
    let s = Setup::new("locked");
    s.name_default(&s.osv());
    let mode = |mode| std::fs::set_permissions(s.osv(), std::fs::Permissions::from_mode(mode));
    mode(0o000).unwrap();
    // The setup: as root every folder opens, and there is nothing to test.
    let really_locked = std::fs::read_dir(s.osv()).is_err();
    if really_locked {
        let (code, text) = s.audit(&[]);
        assert!(code == 2 && text.contains("could not be read"), "{text}");
        assert!(text.contains("default folder"), "{text}");
        let report = s.report();
        assert_eq!(examined(&report)["state"], "not-run");
        assert!(report["gaps"].to_string().contains("could not be read"));
        // Asked for by name, it is a mistake in the command, and nothing is written.
        let osv = s.osv();
        let (code, text) = s.audit(&["--advisories", osv.to_str().unwrap()]);
        assert!(
            code == 3 && text.contains("reading the advisory database"),
            "{text}"
        );
        let out = s.0.path().join("named");
        let mut report = s.sv();
        report.arg("report").arg(s.app()).arg("--out").arg(&out);
        let (code, text) = said(report.arg("--advisories").arg(&osv).output().unwrap());
        assert_eq!(code, 3, "{text}");
        assert!(!out.join("report.json").exists(), "{text}");
    } else {
        eprintln!("running as a user who can open any folder: the locked folder was not tested");
    }
    mode(0o755).unwrap();
}
