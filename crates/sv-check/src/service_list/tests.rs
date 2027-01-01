//! The assembled list of services: what shows each, how it is compared with `stackvet.toml`, and that nothing given reads as
//! checked (ADR-185).

use super::*;
use sv_frameworks::scratch::Scratch;

fn app(label: &str, files: &[(&str, &[u8])]) -> Scratch {
    let dir = Scratch::unmade(format!("sv-services-{label}-{}", std::process::id()));
    std::fs::remove_dir_all(&dir).ok();
    for (name, text) in files {
        let path = dir.join(name);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }
    dir
}

fn of(dir: &Scratch, apis: Option<&[&str]>, given: &[OutsideService]) -> ServiceList {
    let apis: Option<Vec<String>> = apis.map(|a| a.iter().map(|s| (*s).to_owned()).collect());
    read(&Listing::of(dir), &[], apis.as_deref(), given)
}

fn written(list: &ServiceList) -> Value {
    let made = Made {
        at: "2026-12-29T21:14:03Z".into(),
        serial: "urn:uuid:3e671687-395b-41f5-a30f-a58921a69b79".into(),
        commit: None,
        sv: "0.5.0-dev+904046d".into(),
    };
    list.to_cyclonedx(None, &made)
}

fn service<'a>(list: &'a Value, name: &str) -> &'a Value {
    (list["services"].as_array().unwrap().iter())
        .find(|s| s["name"] == name)
        .unwrap_or_else(|| panic!("no {name} in {list:#}"))
}

fn full(name: &str) -> OutsideService {
    OutsideService {
        name: name.to_owned(),
        purpose: Some("takes payments".into()),
        sends: vec!["email addresses".into()],
    }
}

const CALLS: &[u8] = b"await fetch('https://api.a.io/v1');\n";

#[test]
fn what_the_app_uses_and_what_stackvet_toml_names_are_compared_both_ways() {
    let dir = app(
        "compared",
        &[("a.js", CALLS), ("b.js", b"fetch('https://js.b.io')")],
    );
    let list = of(&dir, Some(&["b.io", "https://c.io/v1"]), &[]);
    assert_eq!(list.not_declared(), Some(vec!["api.a.io"]));
    assert_eq!(list.not_seen(), ["c.io"]);
    let written = written(&list);
    assert!(
        service(&written, "api.a.io")["description"]
            .as_str()
            .unwrap()
            .contains("does not name it")
    );
    // Named by `b.io`, which stands for every site under it, and listed once.
    assert!(
        service(&written, "js.b.io")["description"]
            .as_str()
            .unwrap()
            .contains("toml names it")
    );
    assert_eq!(written["services"].as_array().unwrap().len(), 3);
    assert!(
        service(&written, "c.io")["description"]
            .as_str()
            .unwrap()
            .contains("Named only in stackvet.toml")
    );
}

#[test]
fn a_list_not_filled_in_is_not_taken_for_one_that_names_nothing() {
    let dir = app("unanswered", &[("a.js", CALLS)]);
    let silent = of(&dir, None, &[full("api.a.io")]);
    assert_eq!(silent.not_declared(), None);
    assert!(silent.missing().join("\n").contains("nothing was compared"));
    assert!(!written(&silent).to_string().contains("does not name it"));
    let none = of(&dir, Some(&[]), &[full("api.a.io")]);
    assert_eq!(none.not_declared(), Some(vec!["api.a.io"]));
    assert_eq!(none.missing(), Vec::<String>::new());
}

#[test]
fn a_package_shows_a_service_and_says_that_it_does_not_show_a_call() {
    let dir = app(
        "packages",
        &[
            ("package.json", br#"{"dependencies": {"stripe": "1", "@sentry/node": "1", "stripe-like": "1", "@supabase/supabase-js": "2"}}"#),
            ("requirements.txt", b"slack_sdk==3\n"),
            ("a.js", b"const SUPABASE_URL = 'https://abc.supabase.co';"),
        ],
    );
    let list = of(&dir, Some(&[]), &[]);
    let names: Vec<&str> = list.used.keys().map(String::as_str).collect();
    // The one place that shows which Supabase site it is takes the package too.
    assert_eq!(
        names,
        [
            "*.sentry.io",
            "abc.supabase.co",
            "api.stripe.com",
            "slack.com"
        ]
    );
    let written = written(&list);
    let said = service(&written, "api.stripe.com")["description"]
        .as_str()
        .unwrap();
    assert!(
        said.contains("package.json lists stripe") && said.contains("does not show it is called"),
        "{said}"
    );
    assert!(service(&written, "api.stripe.com")["endpoints"].is_null());
}

#[test]
fn every_fact_stackvet_toml_gives_says_it_was_not_checked_and_the_rest_is_not_known() {
    let dir = app("facts", &[("a.js", CALLS)]);
    let with = written(&of(&dir, Some(&["api.a.io"]), &[full("api.a.io")]));
    let one = service(&with, "api.a.io");
    let said = one["description"].as_str().unwrap();
    assert!(
        said.contains("What it is for, as stackvet.toml gives it, not checked: takes payments."),
        "{said}"
    );
    assert!(
        said.contains("What is sent to it, as stackvet.toml gives it, not checked"),
        "{said}"
    );
    assert_eq!(one["data"][0]["name"], "email addresses");
    assert!(
        one["data"][0]["description"]
            .as_str()
            .unwrap()
            .contains(AS_GIVEN)
    );
    assert!(!said.contains("Not known"), "{said}");
    assert!(
        one["properties"]
            .to_string()
            .contains("takes payments (as stackvet.toml gives it, not checked)")
    );
    // An empty answer gives nothing.
    let empty = OutsideService {
        name: "api.a.io".into(),
        purpose: Some(" ".into()),
        sends: vec![String::new()],
    };
    let list = of(&dir, Some(&["api.a.io"]), &[empty]);
    let without = written(&list);
    assert!(service(&without, "api.a.io")["data"].is_null());
    assert_eq!(
        list.missing(),
        [
            "what it is for, not known for: api.a.io",
            "what is sent to it, not known for: api.a.io"
        ]
    );
}

/// ADR-169: a whole address put where a host name belongs, with a key in it.
#[test]
fn an_entry_that_is_not_a_host_name_is_counted_and_never_repeated() {
    let secret = ["s3cr3t", "word"].concat();
    let dir = app("entries", &[("a.js", CALLS)]);
    let apis = [
        format!("https://u:{secret}@api.a.io/{secret}?k={secret}"),
        format!("user:{secret}"),
        format!("Stripe key {secret}"),
    ];
    let apis: Vec<&str> = apis.iter().map(String::as_str).collect();
    let list = of(
        &dir,
        Some(&apis),
        &[full(&format!("key={secret}")), full("api.a.io")],
    );
    assert_eq!(list.declared, Some(vec!["api.a.io".to_owned()]));
    assert_eq!(list.not_hosts, 3);
    let all = format!("{} {:?}", written(&list), list.missing());
    assert!(
        all.contains("3 entries in stackvet.toml that are not an outside host name"),
        "{all}"
    );
    assert!(!all.contains(&secret), "more than a host was written");
}

#[test]
fn what_is_not_read_or_not_shown_makes_the_list_incomplete() {
    let dir = app(
        "missing",
        &[
            ("a.js", b"fetch(`https://${host}/x`);\nconst all = ['https://d.io'];\nask({ model: 'gpt-4o' });\n"),
            ("broken.js", b"fetch('https://e.io')\n\xff\xfe\x00\xc3\x28"),
            ("package.json", b"{ not json"),
            ("tests/a.test.js", b"fetch('https://f.io')"),
        ],
    );
    let list = of(&dir, Some(&[]), &[]);
    assert!(list.used.is_empty(), "the setup: {:?}", list.used);
    let missing = list.missing().join("\n");
    for said in [
        "the service in 1 place",
        "broken.js, not read",
        "the packages in package.json",
        "gpt-4o",
    ] {
        assert!(missing.contains(said), "{said}: {missing}");
    }
    let written = written(&list);
    assert_eq!(written["compositions"][0]["aggregate"], "incomplete");
    assert!(!written.to_string().contains("f.io"));
    assert_eq!(list.only_mentioned(), ["d.io"]);
    // A package for a service that answers for models settles which one does.
    let known = app(
        "model",
        &[
            ("a.js", b"ask({ model: 'gpt-4o' });"),
            ("package.json", br#"{"dependencies": {"openai": "4"}}"#),
        ],
    );
    let known = of(&known, Some(&[]), &[]);
    assert!(
        known.used.contains_key("api.openai.com") && !known.models.is_empty(),
        "the setup"
    );
    assert!(!known.missing().join("\n").contains("which service answers"));
}
