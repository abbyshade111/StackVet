//! `sv sbom --crypto` prints the app's cryptography as CycloneDX 1.6 (backlog 1011, ADR-183): valid by CycloneDX's own
//! schema, only when asked, and with nothing credited for it.

use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use sv_frameworks::scratch::Scratch;

fn sv(args: &[&str]) -> std::process::Output {
    sv_cli::test_support::sv_command(env!("CARGO_BIN_EXE_sv"))
        .args(args)
        .output()
        .expect("sv runs")
}

fn app(label: &str, files: &[(&str, &str)]) -> Scratch {
    let dir = Scratch::unmade(format!("sv-crypto-cli-{label}-{}", std::process::id()));
    std::fs::remove_dir_all(&dir).ok();
    std::fs::create_dir_all(&dir).unwrap();
    for (name, text) in files {
        std::fs::write(dir.join(name), text).unwrap();
    }
    dir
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

/// What CycloneDX's schema says is wrong with `document`, as lines; empty when it is valid.
fn schema_errors(document: &Value) -> Vec<String> {
    let folder: PathBuf =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/cyclonedx-1.6");
    let read = |name: &str| -> Value {
        serde_json::from_str(&std::fs::read_to_string(folder.join(name)).unwrap()).unwrap()
    };
    let at = |name: &str| format!("http://cyclonedx.org/schema/{name}");
    let mut schemas = boon::Schemas::new();
    let mut compiler = boon::Compiler::new();
    // So that a time or a serial number not written as one is turned away.
    compiler.enable_format_assertions();
    for name in ["spdx.SNAPSHOT.schema.json", "jsf-0.82.SNAPSHOT.schema.json"] {
        compiler.add_resource(&at(name), read(name)).unwrap();
    }
    let main = at("bom-1.6.schema.json");
    compiler
        .add_resource(&main, read("bom-1.6.SNAPSHOT.schema.json"))
        .unwrap();
    let index = compiler
        .compile(&main, &mut schemas)
        .expect("the schema compiles");
    match schemas.validate(document, index) {
        Ok(()) => Vec::new(),
        Err(e) => format!("{e:#}").lines().map(str::to_owned).collect(),
    }
}

/// An app with one of everything the list can hold.
fn everything() -> Scratch {
    let dir = app(
        "everything",
        &[
            (
                "stackvet.toml",
                "manifest-version = 1\n[app]\nname = \"Example\"\nlevel = 3\n",
            ),
            (
                "requirements.txt",
                "cryptography==43.0.1\npyjwt==2.9.0\nflask==3.0.0\n",
            ),
            (
                "app.py",
                "import hashlib\nimport jwt\nh = hashlib.sha256(x)\nk = rsa.generate_private_key(public_exponent=65537, key_size=2048)\n\
                 c = Cipher(algorithms.AES256(key), modes.CBC(iv))\nn = secrets.token_bytes(32)\n\
                 t = jwt.encode(claims, key, algorithm='ES256')\nu = hashlib.new(which)\nd = bcrypt.hashpw(p, s)\n\
                 e = x25519.X25519PrivateKey.generate()\ns = os.environ['JWT_SECRET']\n",
            ),
            (
                "Vault.java",
                "Cipher c = Cipher.getInstance(\"RSA/ECB/OAEPWithSHA-256AndMGF1Padding\");\n\
                 Cipher d = Cipher.getInstance(\"AES/CBC/PKCS5Padding\");\n\
                 Signature s = Signature.getInstance(\"SHA256withRSA\");\n",
            ),
            ("Seal.swift", "let a = 1\n"),
            ("server.pem", "x"),
            ("server.crt", "x"),
        ],
    );
    std::fs::create_dir_all(dir.join("tests")).unwrap();
    std::fs::write(dir.join("tests/test_app.py"), "h = hashlib.md5(x)\n").unwrap();
    dir
}

#[test]
fn a_list_with_one_of_everything_is_valid_by_cyclonedx_s_own_schema() {
    let dir = everything();
    let (list, _) = printed(&["sbom", dir.to_str().unwrap(), "--crypto"]);
    assert_eq!(schema_errors(&list), Vec::<String>::new());
    // The setup: each kind of component is in it, so its being valid is about all of them.
    let all = list["components"].as_array().unwrap();
    let has = |test: &dyn Fn(&Value) -> bool| all.iter().any(test);
    let kind = |c: &Value| c["cryptoProperties"]["assetType"].clone();
    assert!(has(&|c| c["name"] == "AES-256-CBC"), "{list:#}");
    assert!(has(
        &|c| c["cryptoProperties"]["algorithmProperties"]["padding"] == "oaep"
    ));
    assert!(has(
        &|c| c["cryptoProperties"]["algorithmProperties"]["curve"] == "X25519"
    ));
    assert!(has(&|c| c["name"] == "Algorithm not named: hashing"));
    assert!(has(
        &|c| c["name"] == "Random bytes from the operating system"
    ));
    assert!(has(&|c| kind(c) == "certificate"));
    assert!(has(
        &|c| kind(c) == "related-crypto-material" && c["name"] == "JWT_SECRET"
    ));
    assert!(has(
        &|c| c["type"] == "library" && c["name"] == "cryptography"
    ));
    assert_eq!(list["compositions"][0]["aggregate"], "incomplete");
    // Each is named once: CycloneDX wants every `bom-ref` in a file to be its own.
    let refs: Vec<&str> = all.iter().map(|c| c["bom-ref"].as_str().unwrap()).collect();
    let once: std::collections::BTreeSet<&&str> = refs.iter().collect();
    assert_eq!(once.len(), refs.len(), "{refs:?}");
}

#[test]
fn the_schema_check_turns_away_a_word_cyclonedx_does_not_have() {
    let dir = everything();
    let (mut list, _) = printed(&["sbom", "--crypto", dir.to_str().unwrap()]);
    assert_eq!(schema_errors(&list), Vec::<String>::new());
    list["components"][0]["cryptoProperties"]["algorithmProperties"]["primitive"] = json!("magic");
    assert!(!schema_errors(&list).is_empty());
}

#[test]
fn the_packages_list_is_the_same_as_before_and_has_no_cryptography_in_it() {
    let dir = everything();
    let (list, _) = printed(&["sbom", dir.to_str().unwrap()]);
    assert_eq!(list["specVersion"], "1.5");
    let text = list.to_string();
    assert!(
        text.contains("flask") && !text.contains("cryptoProperties"),
        "{list:#}"
    );
}

#[test]
fn what_is_missing_is_said_to_the_person_too() {
    let dir = everything();
    let (_, said) = printed(&["sbom", dir.to_str().unwrap(), "--crypto"]);
    for part in [
        "of which a large quantum computer would break",
        "with no value read",
        "1 use of cryptography whose algorithm the code does not say",
        "1 file of swift",
        "It cannot be known to be the whole",
        "a cloud provider's key service",
    ] {
        assert!(said.contains(part), "{part} is not in: {said}");
    }
}

/// ADR-169: a list made and kept in the app's folder is not evidence of an inventory, whatever it says of itself.
#[test]
fn a_list_in_the_app_s_folder_changes_no_requirement_s_status() {
    let statuses = |dir: &Scratch| -> std::collections::BTreeMap<String, String> {
        let run = sv(&["report", dir.to_str().unwrap()]);
        assert!(
            matches!(run.status.code(), Some(0 | 2)),
            "{}",
            String::from_utf8_lossy(&run.stderr)
        );
        let report: Value = serde_json::from_str(
            &std::fs::read_to_string(dir.join("stackvet-report/report.json")).unwrap(),
        )
        .unwrap();
        let rows = report["requirements"].as_array().unwrap();
        rows.iter()
            .map(|r| {
                (
                    r["id"].as_str().unwrap().to_owned(),
                    r["status"].as_str().unwrap().to_owned(),
                )
            })
            .collect()
    };
    let dir = everything();
    let before = statuses(&dir);
    for id in ["V11.1.2", "V11.1.3", "V11.1.4"] {
        assert!(before.contains_key(id), "the setup: {id} is in the report");
        assert_ne!(before[id], "verified", "{id}");
    }
    let mut list = sv(&["sbom", dir.to_str().unwrap(), "--crypto"]).stdout;
    // As good as such a file could look: it says it is complete.
    list = String::from_utf8(list)
        .unwrap()
        .replace("\"incomplete\"", "\"complete\"")
        .into_bytes();
    assert!(String::from_utf8_lossy(&list).contains("\"aggregate\": \"complete\""));
    std::fs::write(dir.join("cbom.cdx.json"), list).unwrap();
    assert_eq!(statuses(&dir), before);
}

/// Backlog 1021: a reader has to be able to tell a fresh list from an old one, and which commit it is of.
#[test]
fn each_list_has_its_time_a_serial_number_of_its_own_and_the_commit() {
    let dir = everything();
    let path = dir.to_str().unwrap();
    let (first, _) = printed(&["sbom", path, "--crypto"]);
    let (second, _) = printed(&["sbom", path, "--crypto"]);
    let time = first["metadata"]["timestamp"].as_str().unwrap();
    assert!(
        time.starts_with("20") && time.ends_with('Z') && time.contains('T'),
        "{time}"
    );
    assert_ne!(first["serialNumber"], second["serialNumber"]);
    assert!(
        first["metadata"]["component"]["version"].is_null(),
        "not a git checkout"
    );
    let git = |args: &[&str]| {
        let run = std::process::Command::new("git")
            .args([
                "-c",
                "user.name=t",
                "-c",
                "user.email=t@example.com",
                "-c",
                "commit.gpgsign=false",
            ])
            .args(args)
            .current_dir(&dir)
            .output()
            .unwrap();
        assert!(
            run.status.success(),
            "{}",
            String::from_utf8_lossy(&run.stderr)
        );
        String::from_utf8(run.stdout).unwrap().trim().to_owned()
    };
    git(&["init", "-q"]);
    git(&["add", "-A"]);
    git(&["commit", "-q", "-m", "one"]);
    let commit = git(&["rev-parse", "HEAD"]);
    let (clean, _) = printed(&["sbom", path, "--crypto"]);
    assert_eq!(clean["metadata"]["component"]["version"], commit.as_str());
    assert_eq!(schema_errors(&clean), Vec::<String>::new());
    std::fs::write(dir.join("app.py"), "h = hashlib.sha512(x)\n").unwrap();
    let (changed, _) = printed(&["sbom", path, "--crypto"]);
    assert!(changed["metadata"]["component"]["version"].is_null());
    assert!(changed.to_string().contains("not of that commit alone"));
}

/// Backlog 1022: the link is in what the command prints, and is right by CycloneDX's own schema.
#[test]
fn the_printed_list_ties_an_algorithm_to_its_package_and_to_the_language_s_own_library() {
    let dir = everything();
    let (list, _) = printed(&["sbom", dir.to_str().unwrap(), "--crypto"]);
    assert_eq!(schema_errors(&list), Vec::<String>::new());
    let refs: Vec<&str> = (list["dependencies"].as_array().unwrap().iter())
        .map(|d| d["ref"].as_str().unwrap())
        .collect();
    assert_eq!(refs, ["crypto:built-in:python", "pkg:pypi/pyjwt@2.9.0"]);
}
