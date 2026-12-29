//! `sv sbom --models` prints the AI models an app uses as CycloneDX 1.6 (backlog 1012, ADR-184): valid by CycloneDX's own
//! schema, only when asked, and with nothing credited for it, however full it is.

use serde_json::{Value, json};
use sv_frameworks::scratch::Scratch;

#[path = "fixtures/cyclonedx-1.6/check.rs"]
mod cyclonedx_schema;
use cyclonedx_schema::schema_errors;

fn sv(args: &[&str]) -> std::process::Output {
    sv_cli::test_support::sv_command(env!("CARGO_BIN_EXE_sv"))
        .args(args)
        .output()
        .expect("sv runs")
}

fn app(label: &str, files: &[(&str, &str)]) -> Scratch {
    let dir = Scratch::unmade(format!("sv-ai-bom-cli-{label}-{}", std::process::id()));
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

const APP: &str = "manifest-version = 1\n[app]\nname = \"Example\"\nlevel = 3\n[capabilities.ai]\nenabled = true\ntraining = true\n";

fn entry(name: &str) -> String {
    format!(
        "[[model]]\nname = \"{name}\"\nlicense = \"Apache-2.0\"\ndatasets = [\"The Pile\"]\ndata-origin = \"public web pages\"\n"
    )
}

/// An app with one of everything the list can hold.
fn everything(label: &str, given: &str) -> Scratch {
    app(
        label,
        &[
            ("stackvet.toml", &format!("{APP}{given}")),
            (
                "app.py",
                "import openai\nfrom transformers import AutoModel\nr = c.create(model=\"gpt-4o\")\n\
                 s = c.create(model=os.environ['MODEL'])\nm = AutoModel.from_pretrained(\"org/name\")\n\
                 n = AutoModel.from_pretrained(\"org/pinned\", revision=\"0123456789abcdef0123456789abcdef01234567\")\n",
            ),
            ("weights.safetensors", "abc"),
        ],
    )
}

#[test]
fn a_list_with_one_of_everything_is_valid_by_cyclonedx_s_own_schema() {
    let dir = everything(
        "valid",
        &format!("{}{}", entry("gpt-4o"), entry("in-house-7")),
    );
    let (list, said) = printed(&["sbom", dir.to_str().unwrap(), "--models"]);
    assert_eq!(schema_errors(&list), Vec::<String>::new());
    let refs: Vec<&str> = (list["components"].as_array().unwrap().iter())
        .map(|c| c["bom-ref"].as_str().unwrap())
        .collect();
    // The setup: each kind is in it, so its being valid is about all of them.
    assert_eq!(
        refs,
        [
            "model:asked-for:gpt-4o",
            "model:downloaded:org/name",
            "model:downloaded:org/pinned@0123456789abcdef0123456789abcdef01234567",
            "model:file:weights.safetensors",
            "model:not-named",
            "model:given:in-house-7",
        ]
    );
    // And the person at the screen is told what is missing.
    assert!(
        said.contains("Known to be missing")
            && said.contains("the license, not known for: org/name"),
        "{said}"
    );
    // The check can fail: a word CycloneDX does not have is turned away.
    let mut wrong = list.clone();
    wrong["components"][0]["type"] = json!("ai-model");
    assert!(!schema_errors(&wrong).is_empty());
}

#[test]
fn a_settings_file_that_cannot_be_read_is_said_and_not_taken_for_nothing_given() {
    let dir = everything(
        "broken",
        "[[model]]\nname = \"gpt-4o\"\nlicence = \"MIT\"\n",
    );
    let (list, said) = printed(&["sbom", dir.to_str().unwrap(), "--models"]);
    assert!(
        said.contains("everything stackvet.toml gives, as it could not be read"),
        "{said}"
    );
    assert_eq!(list["compositions"][0]["aggregate"], "incomplete");
    let none = app("no-settings", &[("app.py", "import openai\n")]);
    let (_, said) = printed(&["sbom", none.to_str().unwrap(), "--models"]);
    assert!(!said.contains("could not be read"), "{said}");
}

#[test]
fn it_is_printed_only_when_asked_and_not_together_with_the_cryptography() {
    let dir = everything("asked", "");
    let path = dir.to_str().unwrap();
    let (packages, _) = printed(&["sbom", path]);
    assert_eq!(packages["specVersion"], "1.5");
    assert!(!packages.to_string().contains("machine-learning-model"));
    let both = sv(&["sbom", path, "--models", "--crypto"]);
    assert!(!both.status.success() && both.stdout.is_empty());
}

/// Every requirement's status in the report on `dir`.
fn statuses(dir: &Scratch) -> Value {
    let out = dir.join("report");
    std::fs::remove_dir_all(&out).ok();
    let run = sv(&[
        "report",
        dir.to_str().unwrap(),
        "--no-tools",
        "--out",
        out.to_str().unwrap(),
    ]);
    let report = std::fs::read_to_string(out.join("report.json"))
        .unwrap_or_else(|e| panic!("{e}: {}", String::from_utf8_lossy(&run.stderr)));
    std::fs::remove_dir_all(&out).ok();
    let report: Value = serde_json::from_str(&report).unwrap();
    let all: Vec<Value> = (report["requirements"]
        .as_array()
        .expect("requirements")
        .iter())
    .map(|r| json!([r["id"], r["status"]]))
    .collect();
    json!(all)
}

/// ADR-169: made to fool it. Everything C6.2.1 asks for is filled in, and the list is in the app's folder.
#[test]
fn a_full_list_and_full_entries_change_no_requirement_s_status() {
    let without = everything("credit", "");
    let before = statuses(&without);
    assert!(
        before.to_string().contains("C6.2.1"),
        "the setup: C6.2.1 is in the report"
    );
    let all: String = ["gpt-4o", "org/name", "org/pinned", "weights.safetensors"]
        .map(entry)
        .concat();
    std::fs::write(without.join("stackvet.toml"), format!("{APP}{all}")).unwrap();
    let list = sv(&["sbom", without.to_str().unwrap(), "--models"]).stdout;
    assert!(
        !String::from_utf8_lossy(&list).contains("not known for"),
        "the setup: every fact is given"
    );
    std::fs::write(without.join("aibom.cdx.json"), list).unwrap();
    assert_eq!(statuses(&without), before);
}
