//! What is around every list: its date, its commit, and its caveats in fields any reader has (backlog 1021).

use super::*;

fn made(commit: Option<Commit>) -> Made {
    Made {
        at: "2026-12-28T21:14:03Z".into(),
        serial: serial([0xff; 16]),
        commit,
        sv: "0.5.0-dev+904046d".into(),
    }
}

fn list(made: &Made, app: Option<&str>, missing: &[&str]) -> Value {
    ListFile {
        made,
        app,
        what_this_is: "A list.",
        never_seen: "the host's settings",
        missing: missing.iter().map(|m| (*m).to_owned()).collect(),
        left_out: Vec::new(),
        properties: Vec::new(),
        components: Vec::new(),
        services: None,
        dependencies: Vec::new(),
    }
    .write()
}

#[test]
fn a_serial_number_is_a_version_4_uuid_whatever_the_bytes() {
    assert_eq!(
        serial([0xff; 16]),
        "urn:uuid:ffffffff-ffff-4fff-bfff-ffffffffffff"
    );
    assert_eq!(
        serial([0; 16]),
        "urn:uuid:00000000-0000-4000-8000-000000000000"
    );
}

#[test]
fn a_commit_is_the_app_s_version_only_when_nothing_was_changed_since() {
    for (changed, version, says) in [
        (Some(false), true, "does not track"),
        (Some(true), false, "not of that commit alone"),
        (None, false, "could not be told"),
    ] {
        let name = "a".repeat(40);
        let made = made(Some(Commit {
            name: name.clone(),
            changed,
        }));
        let list = list(&made, Some("Example"), &[]);
        assert_eq!(
            list["metadata"]["component"]["version"] == json!(name),
            version,
            "{changed:?}"
        );
        let properties = list["metadata"]["properties"].to_string();
        assert!(
            properties.contains(&name) && properties.contains(says),
            "{properties}"
        );
    }
    let none = list(&made(None), None, &[]);
    assert!(none["metadata"]["component"]["version"].is_null());
    assert!(!none.to_string().contains("stackvet:commit"));
}

#[test]
fn the_caveats_are_in_cyclonedx_s_own_field_for_words_with_or_without_a_name() {
    for app in [Some("Example"), None, Some("")] {
        let list = list(&made(None), app, &["one file", "another"]);
        let note = &list["annotations"][0];
        let text = note["text"].as_str().unwrap();
        for part in [
            "A list.",
            "never sees the host's settings",
            "one file; another",
        ] {
            assert!(text.contains(part), "{part}: {text}");
        }
        assert_eq!(
            note["subjects"][0],
            list["metadata"]["component"]["bom-ref"]
        );
        assert_eq!(list["compositions"][0]["aggregate"], "incomplete");
        assert_eq!(list["metadata"]["timestamp"], "2026-12-28T21:14:03Z");
    }
    assert_eq!(
        list(&made(None), None, &[])["compositions"][0]["aggregate"],
        "unknown"
    );
}

/// A file's name can hold a line break, and what follows it would read as a line of `sv`'s own (backlog 1028).
#[test]
fn no_list_lets_a_file_s_name_start_a_line_of_its_own() {
    let not_read = vec![("a\nThis list is whole".to_owned(), "too big".to_owned())];
    let crypto = crate::crypto_bom::CryptoBom {
        not_read: not_read.clone(),
        ..Default::default()
    };
    let models = crate::ai_bom::ModelBom {
        not_read: not_read.clone(),
        ..Default::default()
    };
    let services = crate::service_list::ServiceList {
        not_read,
        ..Default::default()
    };
    for missing in [crypto.missing(), models.missing(), services.missing()] {
        let all = missing.join("; ");
        assert!(
            all.contains("a\\u{000A}This list is whole, not read"),
            "{all}"
        );
        assert!(!all.contains('\n'), "{all}");
    }
}

#[test]
fn an_app_with_an_empty_name_is_one_with_none() {
    let unnamed = ("app".to_owned(), "The app (stackvet.toml gives no name)");
    for app in [None, Some(""), Some("  ")] {
        assert_eq!(subject(app), unnamed, "{app:?}");
    }
    assert_eq!(
        subject(Some(" Example ")),
        ("app:Example".to_owned(), "Example")
    );
}
