//! The assembled list of models: what is given, what is not known, and that it never reads as checked or whole (ADR-184).

use super::*;
use sv_frameworks::scratch::Scratch;

fn app(label: &str, files: &[(&str, &[u8])]) -> Scratch {
    let dir = Scratch::unmade(format!("sv-ai-bom-{label}-{}", std::process::id()));
    std::fs::remove_dir_all(&dir).ok();
    for (name, text) in files {
        let path = dir.join(name);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }
    dir
}

fn list(dir: &Scratch, given: &[ModelEntry]) -> Value {
    let made = Made {
        at: "2026-12-28T21:14:03Z".into(),
        serial: "urn:uuid:3e671687-395b-41f5-a30f-a58921a69b79".into(),
        commit: None,
        sv: "0.5.0-dev+904046d".into(),
    };
    read(&Listing::of(dir), &[], given).to_cyclonedx(None, &made)
}

fn model<'a>(list: &'a Value, name: &str) -> &'a Value {
    let all = list["components"].as_array().unwrap();
    all.iter()
        .find(|c| c["name"] == name)
        .unwrap_or_else(|| panic!("no {name} in {list:#}"))
}

fn said<'a>(part: &'a Value, name: &str) -> Vec<&'a str> {
    (part["properties"].as_array().unwrap().iter())
        .filter(|p| p["name"] == name)
        .map(|p| p["value"].as_str().unwrap())
        .collect()
}

const HOSTED: &[u8] = b"import openai\nr = c.create(model=\"gpt-4o\")\n";

fn full(name: &str) -> ModelEntry {
    ModelEntry {
        name: name.to_owned(),
        license: Some("Apache-2.0".into()),
        datasets: vec!["The Pile".into()],
        data_origin: Some("public web pages".into()),
    }
}

#[test]
fn what_nobody_gave_is_listed_as_not_known_and_an_empty_answer_gives_nothing() {
    let dir = app("not-known", &[("a.py", HOSTED)]);
    let empty = ModelEntry {
        name: "gpt-4o".into(),
        license: Some("  ".into()),
        datasets: vec![String::new()],
        data_origin: Some(String::new()),
    };
    for given in [vec![], vec![empty]] {
        let list = list(&dir, &given);
        let it = model(&list, "gpt-4o");
        assert_eq!(said(it, "stackvet:not-known").len(), 3, "{it:#}");
        assert!(it["licenses"].is_null() && it["modelCard"].is_null());
        assert!(
            it["description"]
                .as_str()
                .unwrap()
                .contains("Not known: the license.")
        );
        assert_eq!(said(&list["metadata"], "stackvet:missing").len(), 3);
        assert_eq!(list["compositions"][0]["aggregate"], "incomplete");
    }
}

#[test]
fn every_fact_stackvet_toml_gives_says_it_was_not_checked() {
    let dir = app("given", &[("a.py", HOSTED)]);
    let list = list(&dir, &[full("gpt-4o")]);
    let it = model(&list, "gpt-4o");
    assert_eq!(it["licenses"][0]["license"]["name"], "Apache-2.0");
    let data = &it["modelCard"]["modelParameters"]["datasets"][0];
    assert_eq!(data["name"], "The Pile");
    assert!(data["description"].as_str().unwrap().contains(AS_GIVEN));
    let words = it["description"].as_str().unwrap();
    assert_eq!(words.matches(AS_GIVEN).count(), 3, "{words}");
    assert_eq!(said(it, "stackvet:license"), [AS_GIVEN]);
    assert!(said(it, "stackvet:data-origin")[0].contains(AS_GIVEN));
    // Full, and still never whole; and nobody is said to have given it.
    assert_eq!(list["compositions"][0]["aggregate"], "unknown");
    assert!(!list.to_string().to_lowercase().contains("owner"));
}

#[test]
fn an_entry_the_code_does_not_name_is_listed_as_named_only_there() {
    let dir = app("only-there", &[("a.py", HOSTED)]);
    let list = list(&dir, &[full("gpt-4o"), full("in-house-7")]);
    let it = model(&list, "in-house-7");
    assert!(
        it["description"]
            .as_str()
            .unwrap()
            .contains("Named only in stackvet.toml")
    );
    assert!(it["evidence"].is_null());
    assert_eq!(list["components"].as_array().unwrap().len(), 2);
}

#[test]
fn a_model_file_has_its_checksum_and_a_pointer_s_is_said_to_be_the_pointer_s() {
    let oid = "ab".repeat(32);
    let pointer = format!("version https://git-lfs.github.com/spec/v1\noid sha256:{oid}\nsize 9\n");
    let dir = app(
        "files",
        &[
            ("models/a.safetensors", b"abc"),
            ("models/b.gguf", pointer.as_bytes()),
            ("cache.bin", b"abc"),
            ("tests/c.onnx", b"abc"),
        ],
    );
    let list = list(&dir, &[]);
    let real = model(&list, "models/a.safetensors");
    // SHA-256 of `abc`, from FIPS 180-4's own example.
    assert_eq!(
        real["hashes"][0]["content"],
        "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
    );
    let stands_for = model(&list, "models/b.gguf");
    assert_eq!(stands_for["hashes"][0]["content"], oid);
    assert!(
        stands_for["description"]
            .as_str()
            .unwrap()
            .contains("the one the pointer gives")
    );
    assert!(
        model(&list, "cache.bin")["description"]
            .as_str()
            .unwrap()
            .contains("may not be a model")
    );
    assert!(!list["components"].to_string().contains("c.onnx"));
    assert_eq!(
        said(&list["metadata"], "stackvet:left-out"),
        ["1 file of test code"]
    );
}

#[test]
fn a_place_whose_model_is_not_named_makes_the_list_incomplete() {
    let dir = app(
        "place",
        &[(
            "a.py",
            b"import openai\nr = c.create(model=os.environ['MODEL'])\n",
        )],
    );
    let list = list(&dir, &[]);
    let it = model(&list, "Model not named");
    assert_eq!(it["evidence"]["occurrences"][0]["line"], 2);
    assert!(said(&list["metadata"], "stackvet:missing")[0].contains("1 place"));
    // It is not a model, so nothing is asked of it.
    assert!(said(it, "stackvet:not-known").is_empty());
}

#[test]
fn an_app_with_no_model_gets_a_list_that_does_not_say_there_is_none() {
    let dir = app("none", &[("a.py", b"x = 1\n")]);
    let list = list(&dir, &[]);
    assert_eq!(list["components"], json!([]));
    assert_eq!(list["compositions"][0]["aggregate"], "unknown");
    assert_eq!(said(&list["metadata"], "stackvet:never-seen"), [NEVER_SEEN]);
}

#[test]
fn a_code_file_that_cannot_be_read_is_named_and_makes_the_list_incomplete() {
    let whole = app("read", &[("app.py", HOSTED)]);
    assert!(
        !list(&whole, &[full("gpt-4o")])
            .to_string()
            .contains("broken.py")
    );
    let dir = app(
        "unread",
        &[
            ("app.py", HOSTED),
            (
                "broken.py",
                b"c.create(model=\"gpt-5\")\n\xff\xfe\x00\xc3\x28",
            ),
        ],
    );
    let list = list(&dir, &[full("gpt-4o")]);
    assert!(
        !(list["components"].to_string()).contains("gpt-5"),
        "the setup: the file was not read"
    );
    assert_eq!(list["compositions"][0]["aggregate"], "incomplete");
    assert!(
        list["metadata"].to_string().contains("broken.py"),
        "{:#}",
        list["metadata"]
    );
}
