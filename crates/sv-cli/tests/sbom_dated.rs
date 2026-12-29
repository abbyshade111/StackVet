//! `sv sbom` says when its list of packages was made, from which commit, and what app it is about, in the same words as the
//! lists beside it, so a program can match them (backlog 1023).

use serde_json::Value;
use sv_frameworks::scratch::Scratch;

#[path = "fixtures/cyclonedx-1.6/check.rs"]
mod cyclonedx_schema;
use cyclonedx_schema::schema_errors;

const LISTS: [&[&str]; 4] = [&[], &["--crypto"], &["--models"], &["--services"]];

fn list(dir: &Scratch, which: &[&str]) -> Value {
    let out = sv_cli::test_support::sv_command(env!("CARGO_BIN_EXE_sv"))
        .args(["sbom", dir.to_str().unwrap()])
        .args(which)
        .output()
        .expect("sv runs");
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    serde_json::from_slice(&out.stdout).expect("CycloneDX JSON")
}

fn app(label: &str, manifest: Option<&str>) -> Scratch {
    let dir = Scratch::unmade(format!("sv-sbom-dated-{label}-{}", std::process::id()));
    std::fs::remove_dir_all(&dir).ok();
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("requirements.txt"), "flask==3.0.0\n").unwrap();
    if let Some(text) = manifest {
        std::fs::write(dir.join("stackvet.toml"), text).unwrap();
    }
    dir
}

fn git(dir: &Scratch, args: &[&str]) -> String {
    let run = std::process::Command::new("git")
        .args(["-c", "user.name=t", "-c", "user.email=t@example.com"])
        .args(["-c", "commit.gpgsign=false"])
        .args(args)
        .current_dir(dir)
        .output()
        .unwrap();
    assert!(
        run.status.success(),
        "{}",
        String::from_utf8_lossy(&run.stderr)
    );
    String::from_utf8(run.stdout).unwrap().trim().to_owned()
}

/// Every list's subject, which has to be one and the same.
fn subject(dir: &Scratch) -> Value {
    let all: Vec<Value> = (LISTS.iter())
        .map(|which| list(dir, which)["metadata"]["component"].clone())
        .collect();
    assert!(all.iter().all(|one| *one == all[0]), "{all:#?}");
    all[0].clone()
}

#[test]
fn the_lists_of_one_app_at_one_commit_are_about_the_same_thing() {
    let dir = app(
        "same",
        Some("manifest-version = 1\n[app]\nname = \"Example\"\nlevel = 1\n"),
    );
    assert_eq!(
        subject(&dir),
        serde_json::json!({ "type": "application", "bom-ref": "app:Example", "name": "Example" }),
        "not a git checkout, so no version"
    );
    git(&dir, &["init", "-q"]);
    git(&dir, &["add", "-A"]);
    git(&dir, &["commit", "-q", "-m", "one"]);
    let commit = git(&dir, &["rev-parse", "HEAD"]);
    assert_eq!(subject(&dir)["version"], commit.as_str());
    std::fs::write(dir.join("requirements.txt"), "flask==3.0.1\n").unwrap();
    assert!(subject(&dir)["version"].is_null());
    let changed = list(&dir, &[]).to_string();
    assert!(
        changed.contains(&commit) && changed.contains("not of that commit alone"),
        "{changed}"
    );
}

/// ADR-169: the folder is in a git checkout, and the commit has none of the app.
#[test]
fn an_app_git_does_not_hold_is_not_given_the_commit_of_the_project_around_it() {
    let dir = app("around", None);
    git(&dir, &["init", "-q"]);
    git(&dir, &["add", "-A"]);
    git(&dir, &["commit", "-q", "-m", "one"]);
    let inner = Scratch::unmade(dir.join("inner"));
    std::fs::create_dir_all(&inner).unwrap();
    std::fs::write(inner.join("requirements.txt"), "flask==3.0.0\n").unwrap();
    let commit = git(&inner, &["rev-parse", "HEAD"]);
    assert_eq!(commit.len(), 40, "the setup: git does give a commit there");
    for which in LISTS {
        let list = list(&inner, which).to_string();
        assert!(!list.contains(&commit), "{which:?}: {list}");
    }
}

#[test]
fn an_app_with_no_name_is_called_the_same_in_each() {
    let subject = subject(&app("no-name", None));
    assert_eq!(subject["name"], "The app (stackvet.toml gives no name)");
}

/// The schema kept here is 1.6's, and the list says 1.5. The two have these fields alike.
#[test]
fn it_is_right_by_cyclonedx_s_schema_and_each_has_a_serial_number_of_its_own() {
    let dir = app("schema", None);
    let (first, second) = (list(&dir, &[]), list(&dir, &[]));
    assert_eq!(first["specVersion"], "1.5");
    assert!(first["metadata"]["timestamp"].is_string());
    assert_eq!(schema_errors(&first), Vec::<String>::new());
    assert_ne!(first["serialNumber"], second["serialNumber"]);
    // The setup: the schema does turn away a time and a serial number not written as one.
    for part in ["/serialNumber", "/metadata/timestamp"] {
        let mut wrong = first.clone();
        *wrong.pointer_mut(part).unwrap() = "yesterday".into();
        assert!(!schema_errors(&wrong).is_empty(), "{part}");
    }
}
