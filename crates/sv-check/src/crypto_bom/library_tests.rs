//! Which library each algorithm is from, in the assembled list (backlog 1022): tied only when the code names the module and
//! the app's own lists of packages settle which package that is.

use super::tests::{app, bom, component, made, said};
use super::*;

/// The packages' entry for `reference`, or nothing.
pub(super) fn provides(list: &Value, reference: &str) -> Vec<String> {
    let all = list["dependencies"].as_array().unwrap();
    (all.iter().filter(|d| d["ref"] == reference))
        .flat_map(|d| d["provides"].as_array().unwrap())
        .map(|a| a.as_str().unwrap().to_owned())
        .collect()
}

pub(super) fn listed(files: &[(&str, &str)], label: &str) -> Value {
    let list = bom(&app(label, files), &[]).to_cyclonedx(None, &made());
    // Every reference is to a component that is there.
    let refs: BTreeSet<&str> = (list["components"].as_array().unwrap().iter())
        .map(|c| c["bom-ref"].as_str().unwrap())
        .collect();
    assert_eq!(
        refs.len(),
        list["components"].as_array().unwrap().len(),
        "{list:#}"
    );
    for d in list["dependencies"].as_array().unwrap() {
        assert!(refs.contains(d["ref"].as_str().unwrap()), "{d}");
        for a in d["provides"].as_array().unwrap() {
            assert!(refs.contains(a.as_str().unwrap()), "{a}");
        }
    }
    list
}

const AES: &str = "from Crypto.Cipher import AES\nc = AES.new(key, AES.MODE_GCM)\n";

#[test]
fn a_module_two_packages_have_is_the_one_the_app_installs() {
    for package in ["pycryptodome", "pycrypto"] {
        let list = listed(
            &[
                ("a.py", AES),
                ("requirements.txt", &format!("{package}==3.1.0\n")),
            ],
            package,
        );
        let reference = format!("pkg:pypi/{package}@3.1.0");
        assert_eq!(provides(&list, &reference).len(), 1, "{list:#}");
        assert!(
            said(&list, "stackvet:missing")
                .iter()
                .all(|m| !m.contains("the library behind"))
        );
    }
}

#[test]
fn one_the_app_s_packages_do_not_settle_is_tied_to_none_and_the_list_says_how_many() {
    for (label, packages) in [
        ("both", "pycryptodome==3.1.0\npycrypto==2.6.1\n"),
        ("neither", "flask==3.0.0\n"),
        // The algorithm's name alone ties it to nothing: this offers AES too.
        ("another", "cryptography==43.0.1\n"),
    ] {
        let list = listed(&[("a.py", AES), ("requirements.txt", packages)], label);
        assert_eq!(list["dependencies"], json!([]), "{label}");
        let missing = said(&list, "stackvet:missing");
        assert!(
            missing
                .iter()
                .any(|m| m.starts_with("the library behind 1 use")),
            "{missing:?}"
        );
        let name = "AES-GCM";
        let place = &component(&list, name)["evidence"]["occurrences"][0];
        assert_eq!(
            place["additionalContext"],
            "Which library this is from is not shown."
        );
    }
}

#[test]
fn a_language_s_own_library_is_an_entry_of_its_own_and_no_package() {
    let list = listed(
        &[
            ("a.py", "import hashlib\nh = hashlib.sha256(x)\n"),
            (
                "b.js",
                "import { createHash } from 'crypto';\ncreateHash('sha256');\n",
            ),
        ],
        "built-in",
    );
    for reference in ["crypto:built-in:python", "crypto:built-in:node"] {
        assert_eq!(provides(&list, reference), ["crypto:algorithm:SHA-256"]);
    }
    let python = component(&list, "Python standard library");
    assert!(python["purl"].is_null() && python["version"].is_null());
    assert!(
        python["description"]
            .as_str()
            .unwrap()
            .contains("Not a package")
    );
    let places = &component(&list, "SHA-256")["evidence"]["occurrences"];
    assert_eq!(
        places[0]["additionalContext"],
        "From Python standard library."
    );
    assert_eq!(
        places[1]["additionalContext"],
        "From Node.js crypto module."
    );
}

fn lock(versions: &[&str]) -> String {
    let mut out = "version = 4\n".to_owned();
    for version in versions {
        out.push_str(&format!(
            "\n[[package]]\nname = \"sha2\"\nversion = \"{version}\"\nsource = \"registry+https://github.com/rust-lang/crates.io-index\"\n"
        ));
    }
    out
}

#[test]
fn a_package_at_two_versions_is_tied_with_its_version_left_open() {
    let source = "use sha2::{Digest, Sha256};\nfn a() { Sha256::digest(b); }\n";
    let toml = "[package]\nname = \"a\"\nversion = \"0.1.0\"\n[dependencies]\nsha2 = \"0.10\"\n";
    let one = listed(
        &[
            ("src/main.rs", source),
            ("Cargo.toml", toml),
            ("Cargo.lock", &lock(&["0.10.9"])),
        ],
        "one-version",
    );
    assert_eq!(
        provides(&one, "pkg:cargo/sha2@0.10.9"),
        ["crypto:algorithm:SHA-256"]
    );
    let two = listed(
        &[
            ("src/main.rs", source),
            ("Cargo.toml", toml),
            ("Cargo.lock", &lock(&["0.10.9", "0.11.3"])),
        ],
        "two-versions",
    );
    assert_eq!(
        provides(&two, "pkg:cargo/sha2"),
        ["crypto:algorithm:SHA-256"]
    );
    assert_eq!(
        two["dependencies"].as_array().unwrap().len(),
        1,
        "neither version is chosen"
    );
    assert!(two.to_string().contains("0.10.9, 0.11.3"));
}

#[test]
fn nothing_in_the_list_says_a_library_is_validated() {
    let list = listed(
        &[("a.py", AES), ("requirements.txt", "pycryptodome==3.1.0\n")],
        "validated",
    );
    let words = list["annotations"][0]["text"].as_str().unwrap();
    assert!(words.contains("does not say whether a library is validated"));
    let without = list.to_string().replace(WHAT_THIS_IS, "");
    assert!(
        !without.to_lowercase().contains("validated") && !without.contains("FIPS"),
        "{without}"
    );
}
