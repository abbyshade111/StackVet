//! One protection at a time is taken out of an app `sv` credits, and the requirement it served must stop being
//! credited (backlog 0973). `cargo mutants` changes `sv`'s own lines to see whether its tests notice; this changes
//! the app `sv` reads, to see whether `sv` does. The app is `examples/notes-with-users`, copied, never changed itself.
//!
//! A removal that broke the app would lose the credit too, and prove nothing. So each row names the finding `sv` must
//! make, and a second requirement that must still be credited, which shows the app still ran and signed people in. Where
//! `sv` cannot call the absence a fault (a line missing from a log may be written elsewhere), the row says so, and the
//! credit must drop from whole to part.
//!
//! A handful, not all of them: which others were tried by hand, and which never were, is in the backlog item.

#![cfg(unix)]

use serde_json::Value;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};

struct Protection {
    name: &'static str,
    /// The text to take out of `app.py`, there exactly once, and what stands in its place.
    out: &'static str,
    left: &'static str,
    requirement: &'static str,
    /// The check that must find it; `None` where the credit must drop from whole to part and nothing is found.
    finding: Option<&'static str>,
    /// Credited before and after: the app still works.
    still: &'static str,
}

const STARTED: &[Protection] = &[
    Protection {
        name: "nosniff-header",
        out: "        self.send_header(\"X-Content-Type-Options\", \"nosniff\")\n",
        left: "",
        requirement: "V3.4.4",
        finding: Some("probe.security-headers"),
        still: "V7.4.1",
    },
    Protection {
        name: "cookie-httponly",
        out: "; HttpOnly",
        left: "",
        requirement: "V3.3.4",
        finding: Some("probe.session-cookie-attributes"),
        still: "V7.4.1",
    },
    Protection {
        name: "private-pages-not-stored",
        out: "return [(\"Cache-Control\", \"no-store\"), *extra]",
        left: "return [*extra]",
        requirement: "V14.3.2",
        finding: Some("probe.private-page-cached"),
        still: "V7.4.1",
    },
    Protection {
        name: "note-belongs-to-its-owner",
        out: "\"select text from notes where id = ? and owner = ?\",\n                (self.path.rsplit(\"/\", 1)[1], email),",
        left: "\"select text from notes where id = ?\",\n                (self.path.rsplit(\"/\", 1)[1],),",
        requirement: "V8.2.2",
        finding: Some("probe.other-users-data"),
        still: "V7.4.1",
    },
    Protection {
        name: "admin-page-for-admins",
        out: "if not admin or not admin[0]:",
        left: "if False:",
        requirement: "V8.2.1",
        finding: Some("probe.admin-page-ordinary-user"),
        still: "V7.4.1",
    },
    Protection {
        name: "common-passwords-refused",
        out: "if len(password) < 8 or password in COMMON:",
        left: "if len(password) < 8:",
        requirement: "V6.2.4",
        finding: Some("probe.common-password-accepted"),
        still: "V7.4.1",
    },
    Protection {
        name: "common-passwords-refused-at-a-change",
        out: "if len(new) < 8 or new in COMMON:",
        left: "if len(new) < 8:",
        requirement: "V6.2.4",
        finding: Some("probe.common-password-accepted"),
        still: "V7.4.1",
    },
    Protection {
        name: "short-passwords-refused-at-a-change",
        out: "if len(new) < 8 or new in COMMON:",
        left: "if new in COMMON:",
        requirement: "V6.2.1",
        finding: Some("probe.short-password-accepted"),
        still: "V7.4.1",
    },
    Protection {
        name: "sign-out-ends-the-session",
        out: "if self.path == \"/logout\":\n            with db() as conn:\n                conn.execute(\"delete from sessions where id = ?\", (sid,))",
        left: "if self.path == \"/logout\":",
        requirement: "V7.4.1",
        finding: Some("probe.logout-keeps-session"),
        still: "V8.2.1",
    },
    Protection {
        name: "forms-from-other-sites-refused",
        out: "    def forged(self, form, csrf):\n",
        left: "    def forged(self, form, csrf):\n        return False\n",
        requirement: "V3.5.1",
        finding: Some("probe.cross-site-request-accepted"),
        still: "V7.4.1",
    },
    Protection {
        name: "upload-contents-looked-at",
        out: "if name.lower().endswith(\".gif\") and",
        left: "if False and",
        requirement: "V5.2.2",
        finding: Some("probe.file-contents-unchecked"),
        still: "V7.4.1",
    },
    Protection {
        name: "refusal-of-a-signed-in-user-logged",
        out: "self.event(\"authorization-refused\", account=email, status=403)",
        left: "pass",
        requirement: "V16.3.2",
        finding: None,
        still: "V7.4.1",
    },
];

/// Read from the code alone, so this one is tried on every computer.
const READ: Protection = Protection {
    name: "sql-with-its-values-apart",
    out: "\"select admin from users where email = ?\", (email,)",
    left: "f\"select admin from users where email = '{email}'\"",
    requirement: "V1.2.4",
    finding: Some("ast.sql-built-by-hand"),
    still: "V1.5.2",
};

/// At once, in this test: each starts an app and its helpers, and Docker's machine on a Mac may have 2 GB.
const AT_ONCE: usize = 2;

/// A copy of the example in Cargo's scratch folder, with `protection` taken out.
fn copy(tag: &str, protection: Option<&Protection>) -> PathBuf {
    let example = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/notes-with-users");
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("sv-one-out-{tag}-{}", std::process::id()));
    std::fs::remove_dir_all(&dir).ok();
    std::fs::create_dir_all(&dir).unwrap();
    for file in ["app.py", "seed.py", "common-passwords.txt", "stackvet.toml"] {
        std::fs::copy(example.join(file), dir.join(file)).unwrap();
    }
    // No row here needs the browser, and drawing the pages adds a third to each run.
    replace_once(
        &dir.join("stackvet.toml"),
        "browser = { text-form = \"/notes\" }\n",
        "",
    );
    if let Some(p) = protection {
        replace_once(&dir.join("app.py"), p.out, p.left);
    }
    dir
}

/// The setup has to have worked: what is taken out is there, in one place.
fn replace_once(file: &Path, out: &str, left: &str) {
    let text = std::fs::read_to_string(file).unwrap();
    assert_eq!(
        text.matches(out).count(),
        1,
        "{} no longer has this once: {out}",
        file.display()
    );
    std::fs::write(file, text.replace(out, left)).unwrap();
}

fn report(app: &Path, run: bool) -> Value {
    let mut sv = sv_cli::test_support::sv_command(env!("CARGO_BIN_EXE_sv"));
    sv.arg("report").arg(app).arg("--no-tools");
    if run {
        sv.arg("--run");
    }
    let out = sv.output().expect("sv runs");
    let file = app
        .join(sv_scan::ecosystems::DEFAULT_REPORT_DIR)
        .join("report.json");
    let text = std::fs::read_to_string(&file).unwrap_or_else(|e| {
        panic!("no report ({e}): {}", String::from_utf8_lossy(&out.stderr));
    });
    serde_json::from_str(&text).unwrap()
}

/// The requirement's status, and the checks that found something against it.
fn requirement(json: &Value, id: &str) -> (String, Vec<String>) {
    let row = (json["requirements"].as_array().into_iter().flatten())
        .find(|r| r["id"] == id)
        .unwrap_or_else(|| panic!("{id} is not in the report"));
    let found = (row["findings"].as_array().into_iter().flatten())
        .filter_map(|f| f.as_str().map(str::to_owned))
        .collect();
    (row["status"].as_str().unwrap().to_owned(), found)
}

fn credited(json: &Value, id: &str) -> bool {
    ["checked", "checked-in-part"].contains(&requirement(json, id).0.as_str())
}

/// What is wrong with the reports before and after `p` was taken out; `None` when `sv` noticed.
fn unnoticed(p: &Protection, before: &Value, after: &Value) -> Option<String> {
    for id in [p.requirement, p.still] {
        if !credited(before, id) {
            let status = requirement(before, id).0;
            return Some(format!(
                "{}: setup: {id} is {status} in the untouched example, so nothing can be shown by it",
                p.name
            ));
        }
    }
    let (status, found) = requirement(after, p.requirement);
    let Some(finding) = p.finding else {
        let was = requirement(before, p.requirement).0;
        return if (was.as_str(), status.as_str()) != ("checked", "checked-in-part") {
            Some(format!(
                "{}: {} was {was} and is {status}, where checked and then checked-in-part was expected",
                p.name, p.requirement
            ))
        } else {
            broken(p, after)
        };
    };
    if credited(after, p.requirement) {
        return Some(format!(
            "{}: taken out, and {} is still {status}",
            p.name, p.requirement
        ));
    }
    if !found.iter().any(|f| f == finding) {
        return Some(format!(
            "{}: {} is {status}, but not for {finding}: {found:?}",
            p.name, p.requirement
        ));
    }
    broken(p, after)
}

/// Whether the removal broke the app, so that what it cost says nothing.
fn broken(p: &Protection, after: &Value) -> Option<String> {
    if !credited(after, p.still) {
        let status = requirement(after, p.still).0;
        return Some(format!(
            "{}: setup: {} is {status} too, so the removal may have broken the app",
            p.name, p.still
        ));
    }
    None
}

#[test]
fn a_protection_read_from_the_code_is_missed_when_it_is_gone() {
    let (whole, without) = (copy("read-whole", None), copy(READ.name, Some(&READ)));
    let wrong = unnoticed(&READ, &report(&whole, false), &report(&without, false));
    assert_eq!(wrong, None);
    for dir in [whole, without] {
        std::fs::remove_dir_all(dir).ok();
    }
}

#[test]
fn each_protection_of_the_running_app_is_missed_when_it_is_gone() {
    let whole = copy("whole", None);
    // The setup: the folder reaches a container, or the test says why it cannot run here (backlog 0811).
    sv_run::test_support::assert_reaches_containers(&whole);
    let before = report(&whole, true);
    if sv_run::detect().is_err() {
        assert_ne!(
            std::env::var("SV_REQUIRE_BACKEND").as_deref(),
            Ok("1"),
            "SV_REQUIRE_BACKEND=1 and there is no container backend here"
        );
        println!("no container backend here, so no protection of the running app was tried");
        sv_check::test_support::backend_may_be_absent();
        for p in STARTED {
            assert!(
                !credited(&before, p.requirement),
                "{} was credited with no app run",
                p.requirement
            );
        }
        std::fs::remove_dir_all(whole).ok();
        return;
    }
    let (next, wrong) = (AtomicUsize::new(0), Mutex::new(Vec::new()));
    std::thread::scope(|s| {
        for _ in 0..AT_ONCE {
            s.spawn(|| {
                while let Some(p) = STARTED.get(next.fetch_add(1, Ordering::Relaxed)) {
                    let app = copy(p.name, Some(p));
                    let after = report(&app, true);
                    match unnoticed(p, &before, &after) {
                        Some(why) => wrong.lock().unwrap().push(why),
                        None => println!("{}: noticed, {}", p.name, p.requirement),
                    }
                    std::fs::remove_dir_all(app).ok();
                }
            });
        }
    });
    let wrong = wrong.into_inner().unwrap();
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    std::fs::remove_dir_all(whole).ok();
}
