//! The assembled list: what is in it, what is left out and said, and that it never says it is whole (ADR-183).

use super::*;
use sv_frameworks::scratch::Scratch;

fn app(label: &str, files: &[(&str, &str)]) -> Scratch {
    let dir = Scratch::unmade(format!("sv-crypto-bom-{label}-{}", std::process::id()));
    std::fs::remove_dir_all(&dir).ok();
    for (name, text) in files {
        let path = dir.join(name);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }
    dir
}

fn bom(dir: &Scratch, not_the_app: &[&str]) -> CryptoBom {
    let folders: Vec<String> = not_the_app.iter().map(|f| (*f).to_owned()).collect();
    read(&Listing::of(dir), &folders)
}

fn component<'a>(list: &'a Value, name: &str) -> &'a Value {
    let all = list["components"].as_array().unwrap();
    all.iter()
        .find(|c| c["name"] == name)
        .unwrap_or_else(|| panic!("no {name} in {list:#}"))
}

fn said<'a>(list: &'a Value, name: &str) -> Vec<&'a str> {
    let all = list["metadata"]["properties"].as_array().unwrap();
    all.iter()
        .filter(|p| p["name"] == name)
        .map(|p| p["value"].as_str().unwrap())
        .collect()
}

#[test]
fn an_algorithm_is_listed_once_with_every_place_it_is_used() {
    let many = "crypto.createHash('sha256');\n".repeat(40);
    let dir = app(
        "places",
        &[
            ("a.js", &many),
            ("b.py", "h = hashlib.sha256(x)\n"),
            (
                "c.js",
                "generateKeyPairSync('rsa', { modulusLength: 2048 });\n",
            ),
        ],
    );
    let list = bom(&dir, &[]).to_cyclonedx(Some("Example"));
    let hash = component(&list, "SHA-256");
    let places = hash["evidence"]["occurrences"].as_array().unwrap();
    assert_eq!(
        places.len(),
        41,
        "all 40 in one file and one in another, past the draft's 25"
    );
    assert_eq!(
        places[40],
        json!({ "location": "b.py", "line": 1, "symbol": "hashlib.sha256" })
    );
    assert!(hash["cryptoProperties"]["algorithmProperties"]["nistQuantumSecurityLevel"].is_null());
    let rsa = component(&list, "RSA-2048");
    assert_eq!(
        rsa["cryptoProperties"]["algorithmProperties"],
        json!({
            "primitive": "unknown", "parameterSetIdentifier": "2048", "cryptoFunctions": ["keygen"],
            "nistQuantumSecurityLevel": 0,
        })
    );
    let line = rsa["properties"][0]["value"].as_str().unwrap();
    assert!(
        line.contains("NIST IR 8547") && line.contains("2035"),
        "{line}"
    );
    assert!(said(&list, "stackvet:quantum-source")[0].contains(NIST_IR_8547));
    assert_eq!(list["metadata"]["component"]["name"], "Example");
}

#[test]
fn no_app_however_simple_gets_a_list_that_says_it_is_complete() {
    let simple = app("simple", &[("a.py", "h = hashlib.sha256(x)\n")]);
    let empty = app("empty", &[("notes.txt", "nothing here\n")]);
    let unnamed = app("unnamed", &[("a.py", "h = hashlib.new(which)\n")]);
    let swift = app("swift", &[("a.swift", "let a = 1\n")]);
    let not_text = app("not-text", &[("a.py", "h = 1\n")]);
    std::fs::write(not_text.join("b.py"), [0xff, 0xfe, 0x00, 0xd8, 0x80]).unwrap();
    for (dir, is, missing) in [
        (&simple, "unknown", 0),
        (&empty, "unknown", 0),
        (&unnamed, "incomplete", 1),
        (&swift, "incomplete", 1),
        (&not_text, "incomplete", 1),
    ] {
        let bom = bom(dir, &[]);
        let list = bom.to_cyclonedx(None);
        assert_eq!(
            list["compositions"],
            json!([{ "aggregate": is }]),
            "{list:#}"
        );
        assert_eq!(said(&list, "stackvet:missing").len(), missing, "{list:#}");
        // What can never be seen is said in every one.
        assert_eq!(said(&list, "stackvet:never-seen"), [NEVER_SEEN]);
    }
}

#[test]
fn a_use_whose_algorithm_is_not_said_is_listed_and_not_guessed() {
    let dir = app(
        "not-named",
        &[(
            "a.js",
            "createCipheriv(ALGORITHM, key, iv);\njwt.sign(c, k);\n",
        )],
    );
    let bom = bom(&dir, &[]);
    assert!(bom.algorithms.is_empty(), "{:?}", bom.algorithms);
    let list = bom.to_cyclonedx(None);
    let cipher = component(&list, "Algorithm not named: encryption");
    assert_eq!(
        cipher["cryptoProperties"]["algorithmProperties"]["primitive"],
        "unknown"
    );
    assert_eq!(cipher["evidence"]["occurrences"][0]["line"], 1);
    assert!(
        said(&list, "stackvet:missing")[0].starts_with("2 uses of cryptography whose algorithm")
    );
}

#[test]
fn keys_and_secrets_are_listed_by_name_and_no_value_is_in_the_list() {
    let value = ["not", "a", "real", "key"].join("-");
    let dir = app(
        "values",
        &[
            ("keys/server.pem", &format!("-----{value}-----\n")),
            ("keys/server.crt", &value),
            (
                "a.js",
                &format!(
                    "const k = process.env.SIGNING_KEY || '{value}';\ncreateHmac('sha256', '{value}');\n\
                     createCipheriv('{value}', k);\n"
                ),
            ),
        ],
    );
    let list = bom(&dir, &[]).to_cyclonedx(None);
    assert_eq!(
        component(&list, "SIGNING_KEY")["evidence"]["occurrences"][0]["line"],
        1
    );
    assert_eq!(
        component(&list, "keys/server.pem")["cryptoProperties"]["assetType"],
        "related-crypto-material"
    );
    assert_eq!(
        component(&list, "keys/server.crt")["cryptoProperties"]["assetType"],
        "certificate"
    );
    component(&list, "HMAC-SHA-256");
    assert!(!list.to_string().contains(&value), "{list:#}");
}

#[test]
fn test_code_and_what_is_not_the_app_are_left_out_and_said() {
    let dir = app(
        "left-out",
        &[
            ("a.py", "h = hashlib.sha256(x)\n"),
            ("tests/test_a.py", "h = hashlib.md5(x)\n"),
            ("earlier/old.py", "h = hashlib.sha1(x)\n"),
            ("earlier/old.pem", "x"),
        ],
    );
    let whole = bom(&dir, &[]);
    assert!(
        whole.algorithms.contains_key("SHA-1"),
        "the setup: the folder is read when nothing sets it apart"
    );
    let bom = bom(&dir, &["earlier"]);
    assert_eq!(bom.algorithms.keys().collect::<Vec<_>>(), ["SHA-256"]);
    assert!(bom.key_files.is_empty());
    let list = bom.to_cyclonedx(None);
    assert_eq!(
        said(&list, "stackvet:left-out"),
        [
            "1 file of test code",
            "earlier, which stackvet.toml says is not the app"
        ]
    );
}

#[test]
fn the_libraries_carry_their_versions_and_where_those_came_from() {
    let dir = app(
        "libraries",
        &[("requirements.txt", "cryptography==43.0.1\nflask==3.0.0\n")],
    );
    let list = bom(&dir, &[]).to_cyclonedx(None);
    let library = component(&list, "cryptography");
    assert_eq!(library["purl"], "pkg:pypi/cryptography@43.0.1");
    assert!(
        !list.to_string().contains("flask"),
        "only cryptography's own packages"
    );
}

#[test]
fn a_page_s_own_script_is_read_as_the_script_it_is() {
    let dir = app(
        "page",
        &[(
            "index.html",
            "<script>\ncrypto.subtle.digest('SHA-256', d)\n</script>\n",
        )],
    );
    let bom = bom(&dir, &[]);
    assert!(bom.algorithms.contains_key("SHA-256"));
    assert!(bom.missing().is_empty(), "{:?}", bom.missing());
}
