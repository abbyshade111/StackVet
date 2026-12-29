//! A package name one letter from a well-known one, and the names that must be left alone.

use super::one_letter::{Differs, differs};
use super::*;
use sv_frameworks::scratch::Scratch;

fn list(names: &[&str]) -> List {
    List {
        as_of: "2026-12-07".into(),
        names: names.iter().map(|n| (*n).to_owned()).collect(),
    }
}

fn report_of(files: &[(&str, &str)]) -> ConfigReport {
    let dir = Scratch::new("look-alike");
    for (path, text) in files {
        let path = dir.path().join(path);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }
    let listing = Listing::of(dir.path());
    let left_out = crate::sbom::build_app_in(&listing, &[]).left_out;
    let mut report = ConfigReport::default();
    check(&listing, &left_out, &mut report);
    report
}

/// Each match as its file, its line, and its title, against the real list.
fn found(files: &[(&str, &str)]) -> Vec<String> {
    report_of(files)
        .findings
        .iter()
        .map(|f| format!("{}:{} {}", f.location.file, f.location.line, f.title))
        .collect()
}

#[test]
fn one_letter_changed_added_left_out_or_two_swapped() {
    for (name, kind) in [
        ("lodqsh", Differs::Changed),
        ("lodassh", Differs::Added),
        ("lodashh", Differs::Added),
        ("xlodash", Differs::Added),
        ("lodah", Differs::LeftOut),
        ("odash", Differs::LeftOut),
        ("lodas", Differs::LeftOut),
        ("loadsh", Differs::Swapped),
        ("oldash", Differs::Swapped),
        ("l0dash", Differs::Changed),
    ] {
        assert_eq!(differs(name, "lodash"), Some(kind), "{name}");
        let shared = one_letter::keys("lodash");
        assert!(
            one_letter::keys(name).iter().any(|k| shared.contains(k)),
            "{name} would never be looked at"
        );
    }
    for name in [
        "lodash",
        "lodahs2",
        "lodash-es",
        "dashlo",
        "",
        "sadhol",
        "ldoahs",
    ] {
        assert_eq!(differs(name, "lodash"), None, "{name}");
    }
}

#[test]
fn a_number_and_punctuation_are_left_alone_but_not_in_a_scope() {
    for (name, known) in [
        ("mongodb3", "mongodb"),
        ("base46", "base64"),
        ("num2", "num3"),
        ("kindof", "kind-of"),
        ("png.js", "pngjs"),
        ("socket_io", "socket.io"),
    ] {
        assert_eq!(differs(name, known), None, "{name}");
    }
    assert_eq!(
        differs("@angular_devkit/core", "@angular-devkit/core"),
        Some(Differs::Changed)
    );
}

#[test]
fn a_name_the_app_asks_for_is_asked_about_where_it_is_asked_for() {
    let npm = r#"{
  "name": "shop",
  "dependencies": {
    "express": "^4.18.0",
    "loadsh": "^4.17.0"
  },
  "devDependencies": { "wepback": "5" }
}"#;
    assert_eq!(
        found(&[("web/package.json", npm)]),
        [
            "web/package.json:5 Is `loadsh` the package you meant, or `lodash`?",
            "web/package.json:7 Is `wepback` the package you meant, or `webpack`?",
        ]
    );
    let python = "flask==3.0.0\n# requets\nReqeusts >= 2.31 ; python_version > '3.8'\n";
    let project = "[project]\nname = \"a\"\ndependencies = [\n  \"beautifulsuop4>=4\",\n]\n";
    assert_eq!(
        found(&[
            ("requirements.txt", python),
            ("requirements-dev.txt", "reqeusts\n"),
            ("tool/pyproject.toml", project),
            ("tool/requirements/web.txt", "djnago\n"),
        ]),
        [
            "tool/pyproject.toml:4 Is `beautifulsuop4` the package you meant, or `beautifulsoup4`?",
            "tool/requirements/web.txt:1 Is `djnago` the package you meant, or `django`?",
            "requirements.txt:3 Is `reqeusts` the package you meant, or `requests`?",
        ]
    );
}

#[test]
fn what_is_said_is_a_question_that_counts_for_and_against_nothing() {
    let report = report_of(&[
        ("package.json", r#"{"dependencies": {"loadsh": "4"}}"#),
        ("api/package.json", r#"{"dependencies": {"loadsh": "4"}}"#),
    ]);
    let [finding] = report.findings.as_slice() else {
        panic!("{:?}", report.findings);
    };
    assert_eq!(finding.rule_id, ID);
    assert_eq!(finding.severity, Severity::Low);
    assert_eq!(finding.confidence, Confidence::Low);
    assert!(finding.requirement_ids.is_empty());
    for words in [
        "`package.json` asks npm for `loadsh`, and so does 1 more list.",
        "That is `lodash` with two characters swapped.",
        "a question and not a fault",
        "on the list of them made on 2026-",
    ] {
        assert!(
            finding.description.contains(words),
            "{words}: {}",
            finding.description
        );
    }
    assert!(finding.fix.contains("https://www.npmjs.com/package/loadsh"));
    assert!(report.passed.is_empty() && report.not_assessed.is_empty());
    // Names that match nothing are said nowhere: no match shows nothing.
    let clean = report_of(&[("package.json", r#"{"dependencies": {"lodash": "4"}}"#)]);
    assert!(clean.findings.is_empty() && clean.passed.is_empty() && clean.not_assessed.is_empty());
}

#[test]
fn a_name_that_does_not_come_from_the_registry_is_left_alone() {
    let npm = r#"{"dependencies": {
        "loadsh": "file:../loadsh", "wepback": "workspace:*", "expresss": "github:me/expresss",
        "axois": "npm:axios@1.7.0"
    }}"#;
    assert_eq!(found(&[("package.json", npm)]), Vec::<String>::new());
    let python = "reqeusts @ git+https://example.com/reqeusts\n-e ./reqeusts\n";
    let project = "[project]\nname = \"a\"\ndependencies = [\"reqeusts\", \"beautifulsuop4\"]\n\
                   [tool.uv.sources]\nReqeusts = { path = \"../r\" }\nbeautifulsuop4 = { workspace = true }\n";
    let poetry = "[tool.poetry.dependencies]\npython = \"3\"\nreqeusts = { path = \"../r\" }\n\
                  beautifulsuop4 = { version = \"4\", source = \"ours\" }\n";
    let pipfile = "[packages]\nreqeusts = { git = \"https://example.com/r\" }\n\
                   beautifulsuop4 = { version = \"*\", index = \"ours\" }\n";
    assert_eq!(
        found(&[
            ("requirements.txt", python),
            ("a/pyproject.toml", project),
            ("b/pyproject.toml", poetry),
            ("c/Pipfile", pipfile),
        ]),
        Vec::<String>::new()
    );
    // The setup: the same names, from the registry, are asked about.
    let poetry = "[tool.poetry.dependencies]\nreqeusts = \"2\"\n";
    let pipfile = "[packages]\nbeautifulsuop4 = \"*\"\n";
    assert_eq!(
        found(&[("b/pyproject.toml", poetry), ("c/Pipfile", pipfile)]).len(),
        2
    );
    // And the package an entry stands for is the one compared, whatever name it is given.
    let alias = r#"{"dependencies": {"lodash": "npm:loadsh@4.17.0"}}"#;
    assert_eq!(
        found(&[("package.json", alias)]),
        ["package.json:1 Is `loadsh` the package you meant, or `lodash`?"]
    );
}

#[test]
fn a_test_s_own_list_is_not_the_app_s() {
    let list = r#"{"dependencies": {"loadsh": "4"}}"#;
    let lock =
        r#"{"lockfileVersion": 3, "packages": {"node_modules/loadsh": {"version": "4.17.0"}}}"#;
    let mut files = vec![("tests/one/package.json", list), ("package.json", "{}")];
    assert_eq!(found(&files), Vec::<String>::new());
    // With a lockfile of its own, it is the lockfile that is named as left out.
    files.push(("tests/one/package-lock.json", lock));
    assert_eq!(found(&files), Vec::<String>::new());
}

#[test]
fn the_app_s_own_list_is_read_when_a_test_or_a_sample_shares_its_lockfile() {
    let root = r#"{"workspaces": ["tests/*", "samples/*"], "dependencies": {"loadsh": "4"}}"#;
    let member = r#"{"dependencies": {"expresss": "4"}}"#;
    let lock =
        r#"{"lockfileVersion": 3, "packages": {"node_modules/loadsh": {"version": "4.17.0"}}}"#;
    let dir = Scratch::new("look-alike-shared");
    for (path, text) in [
        ("package.json", root),
        ("package-lock.json", lock),
        ("tests/one/package.json", member),
        ("samples/two/package.json", member),
    ] {
        let path = dir.path().join(path);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }
    let listing = Listing::of(dir.path());
    let inventory = crate::sbom::build_app_in(&listing, &["samples".into()]);
    assert_eq!(
        inventory.left_out,
        ["samples/two/package.json", "tests/one/package.json"]
    );
    let titles = |left_out: &[String]| -> Vec<String> {
        let mut report = ConfigReport::default();
        check(&listing, left_out, &mut report);
        report.findings.into_iter().map(|f| f.title).collect()
    };
    let ours = "Is `loadsh` the package you meant, or `lodash`?";
    assert_eq!(titles(&inventory.left_out), [ours]);
    // The setup: with nothing left out, the two others are read, so it is the list that leaves them out.
    assert_eq!(titles(&[]).len(), 2);
    // And the check of the versions sees the app's own lockfile.
    let rules = crate::secrets::SecretRules::none();
    let bill = crate::sbom::build_in(&listing);
    let config = crate::config::check_dir_in(&listing, &bill, &inventory.left_out, &rules);
    assert!(
        config
            .passed
            .iter()
            .any(|p| p.check_id == "config.versions-pinned"),
        "{:?}",
        config.not_assessed
    );
}

#[test]
fn known_names_short_names_and_one_owner_s_names_are_left_alone() {
    let mut names = vec![
        "react",
        "chalk",
        "express",
        "@types/raf",
        "@angular/core",
        "meow",
    ];
    let known = Known::of(Registry::Npm, list(&names));
    let meant = |known: &Known, name: &str| known.resembles(name).map(|(n, _)| n.to_owned());
    assert_eq!(meant(&known, "preact").as_deref(), Some("react"));
    assert_eq!(
        meant(&known, "@anguler/core").as_deref(),
        Some("@angular/core")
    );
    // Under one scope, a stranger cannot publish.
    assert_eq!(meant(&known, "@types/rax"), None);
    assert_eq!(meant(&known, "@angular/cora"), None);
    // Four characters, on either side.
    assert_eq!(meant(&known, "reac"), None);
    assert_eq!(meant(&known, "meows"), None);
    // `preact` is well known too, so nobody is asked about it.
    names.push("preact");
    let known = Known::of(Registry::Npm, list(&names));
    assert_eq!(meant(&known, "preact"), None);
}

#[test]
fn the_best_known_of_two_is_the_one_named_and_the_rest_of_the_list_is_only_known() {
    let mut names: Vec<String> = vec!["cookies".into(), "cookier".into()];
    names.extend((0..COMPARED_WITH).map(|i| format!("filler-{i}-x")));
    names.push("obscure".into());
    let names: Vec<&str> = names.iter().map(String::as_str).collect();
    let known = Known::of(Registry::Npm, list(&names));
    assert_eq!(known.resembles("cookiet").unwrap().0, "cookies");
    assert!(known.resembles("obscura").is_none());
}

#[test]
fn a_name_made_to_look_right_is_not_called_right() {
    // A letter of another alphabet, and one no registry takes: neither is a match, and nothing says it is well known.
    let report = report_of(&[(
        "package.json",
        "{\"dependencies\": {\"lod\u{0430}sh\": \"4\", \"lodash\u{200b}\": \"4\"}}",
    )]);
    assert!(report.findings.is_empty() && report.passed.is_empty());
}

#[test]
fn the_list_sv_ships_is_read_and_is_what_it_says() {
    let lists = read_lists().expect("the list is there");
    for (list, fewest, some) in [
        (&lists.npm, 20_000, ["react", "lodash", "express"]),
        (&lists.python, 14_000, ["requests", "django", "flask"]),
    ] {
        assert!(list.names.len() >= fewest, "{}", list.names.len());
        assert_eq!(list.as_of.len(), 10, "{}", list.as_of);
        for name in some {
            assert!(
                list.names[..COMPARED_WITH].iter().any(|n| n == name),
                "{name}"
            );
        }
    }
}
