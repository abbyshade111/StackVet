//! A requirements list compiled under a lockfile's name other than `requirements.lock`, end to end
//! through the binary (backlog 0759).
//!
//! Before: `uv pip compile -o requirements-mirror.lock` wrote a list `sv` neither read nor named.
//! A package in it with a known advisory went unseen, and the bill of materials held only what
//! `requirements.lock` listed. Now each such list is read as a `requirements-dev.txt` is: one that
//! pins and hashes every package is compared with the advisories and named among the lockfiles
//! read, and one that does not is named as not read.

use std::path::Path;

/// A `pyproject.toml` project locked in `requirements.lock` to a Flask with no advisory, and a
/// database holding one record, about Django below 2.2.1.
fn app(name: &str) -> sv_frameworks::scratch::Scratch {
    let dir = sv_frameworks::scratch::Scratch::unmade(format!(
        "sv-req-lock-{name}-{}",
        std::process::id()
    ));
    std::fs::remove_dir_all(&dir).ok();
    std::fs::create_dir_all(dir.join("osv")).unwrap();
    write(
        &dir,
        "pyproject.toml",
        "[project]\nname = \"app\"\nversion = \"1.0.0\"\ndependencies = [\"flask\"]\n",
    );
    write(&dir, "requirements.lock", &hashed("flask", "3.0.0"));
    write(
        &dir,
        "osv/PYSEC-django.json",
        r#"{"id":"PYSEC-django","summary":"A vulnerability.","published":"2019-01-01T00:00:00Z",
            "affected":[{"package":{"ecosystem":"PyPI","name":"django"},
            "ranges":[{"type":"ECOSYSTEM","events":[{"introduced":"0"},{"fixed":"2.2.1"}]}]}]}"#,
    );
    dir
}

/// One package pinned and hashed, as `uv pip compile --generate-hashes` writes it.
fn hashed(package: &str, version: &str) -> String {
    format!(
        "{package}=={version} \\\n    --hash=sha256:{}\n",
        "0".repeat(64)
    )
}

fn write(dir: &Path, path: &str, text: &str) {
    let path = dir.join(path);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, text).unwrap();
}

fn audit(dir: &Path) -> String {
    let out = sv_cli::test_support::sv_command(env!("CARGO_BIN_EXE_sv"))
        .args([
            "audit",
            dir.to_str().unwrap(),
            "--advisories",
            dir.join("osv").to_str().unwrap(),
        ])
        .output()
        .expect("sv runs");
    format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    )
}

#[test]
fn a_package_in_a_lockfile_under_another_name_is_compared_with_the_advisories() {
    // The control: with `requirements.lock` alone, nothing matches, and that file is what was read.
    let dir = app("control");
    let said = audit(&dir);
    assert!(!said.contains("PYSEC-django"), "{said}");
    assert!(said.contains("Compared 1 package"), "the setup: {said}");
    std::fs::remove_dir_all(&dir).ok();

    // Django 2.2.0 in a second list, under a lockfile's name, is found.
    let dir = app("mirror");
    write(&dir, "requirements-mirror.lock", &hashed("django", "2.2.0"));
    let said = audit(&dir);
    assert!(
        said.contains("django 2.2.0 has a known vulnerability: PYSEC-django"),
        "{said}"
    );

    // And the bill of materials says which list each package came from.
    let bom = sbom(&dir);
    std::fs::remove_dir_all(&dir).ok();
    assert_eq!(
        read_from(&bom),
        [
            (
                "django".to_owned(),
                vec!["requirements-mirror.lock".to_owned()]
            ),
            ("flask".to_owned(), vec!["requirements.lock".to_owned()]),
        ],
        "{bom}"
    );
}

/// The CycloneDX document `sv sbom` prints, without the lines it says after it.
fn sbom(dir: &Path) -> serde_json::Value {
    let out = sv_cli::test_support::sv_command(env!("CARGO_BIN_EXE_sv"))
        .args(["sbom", dir.to_str().unwrap()])
        .output()
        .expect("sv runs");
    let text = String::from_utf8_lossy(&out.stdout);
    let end = text.find("\n}\n").map(|i| i + 2).expect("a JSON document");
    serde_json::from_str(&text[..end]).expect("CycloneDX JSON")
}

/// Each package, and the files its `securevibe:read-from` properties name.
fn read_from(bom: &serde_json::Value) -> Vec<(String, Vec<String>)> {
    bom["components"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|c| {
            let files = c["properties"]
                .as_array()
                .into_iter()
                .flatten()
                .filter(|p| p["name"] == "securevibe:read-from")
                .map(|p| p["value"].as_str().unwrap_or_default().to_owned())
                .collect();
            (c["name"].as_str().unwrap_or_default().to_owned(), files)
        })
        .collect()
}

#[test]
fn a_lockfile_under_another_name_that_does_not_hash_every_package_is_named_as_not_read() {
    let dir = app("unhashed");
    write(&dir, "requirements-dev.lock", "django==2.2.0\n");
    let said = audit(&dir);
    std::fs::remove_dir_all(&dir).ok();
    assert!(
        said.contains(
            "`requirements-dev.lock` lists Python packages to install and does not pin and hash"
        ),
        "{said}"
    );
}

#[test]
fn the_requirements_lock_a_project_reads_is_not_read_again_as_a_list_of_its_own() {
    let dir = app("claimed");
    write(&dir, "requirements-mirror.lock", &hashed("django", "2.2.0"));
    let listing = sv_scan::files::Listing::of(&dir);
    // The setup: `pyproject.toml` reads `requirements.lock` as its lockfile.
    let projects = sv_scan::ecosystems::detect_in(&listing);
    assert!(
        projects
            .iter()
            .any(|p| p.lockfile.as_deref() == Some("requirements.lock")),
        "{projects:?}"
    );
    let lists: Vec<String> = sv_scan::ecosystems::python_declarations_in(&listing)
        .into_iter()
        .map(|d| d.path)
        .collect();
    std::fs::remove_dir_all(&dir).ok();
    assert_eq!(lists, ["requirements-mirror.lock"]);
}
