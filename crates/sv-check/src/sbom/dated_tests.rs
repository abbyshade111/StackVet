//! When the list of packages was made, from which commit, and what it is about: as the other lists say it (backlog 1023).

use super::*;
use crate::list_file::{Commit, ListFile, Made};
use serde_json::{Value, json};

pub(super) fn made() -> Made {
    of_commit(None)
}

fn of_commit(changed: Option<Option<bool>>) -> Made {
    Made {
        at: "2026-12-29T18:02:11Z".into(),
        serial: "urn:uuid:3e671687-395b-41f5-a30f-a58921a69b79".into(),
        commit: changed.map(|changed| Commit {
            name: "a".repeat(40),
            changed,
        }),
        sv: "0.5.0-dev+904046d".into(),
    }
}

fn packages(app: Option<&str>, made: &Made) -> Value {
    let runs_on = RunsOn {
        app: app.map(str::to_owned),
        ..RunsOn::default()
    };
    serde_json::to_value(to_cyclonedx(&Sbom::default(), &runs_on, made)).unwrap()
}

/// What `sv sbom --crypto`, `--models`, and `--services` write.
fn another(app: Option<&str>, made: &Made) -> Value {
    ListFile {
        made,
        app,
        what_this_is: "",
        never_seen: "",
        missing: Vec::new(),
        left_out: Vec::new(),
        properties: Vec::new(),
        components: Vec::new(),
        services: None,
        dependencies: Vec::new(),
    }
    .write()
}

fn commit_of(list: &Value) -> Option<&Value> {
    (list["metadata"]["properties"].as_array().unwrap().iter())
        .find(|p| p["name"] == "stackvet:commit")
        .map(|p| &p["value"])
}

#[test]
fn it_is_dated_and_named_as_the_other_lists_are() {
    for app in [Some("Example"), None, Some("")] {
        for changed in [None, Some(Some(false)), Some(Some(true)), Some(None)] {
            let made = of_commit(changed);
            let (ours, theirs) = (packages(app, &made), another(app, &made));
            for part in [
                "/serialNumber",
                "/metadata/timestamp",
                "/metadata/component",
            ] {
                let said = ours.pointer(part).expect(part);
                assert_eq!(
                    Some(said),
                    theirs.pointer(part),
                    "{part}: {app:?}, {changed:?}"
                );
            }
            assert_eq!(commit_of(&ours), commit_of(&theirs), "{changed:?}");
        }
    }
    let ours = packages(Some("Example"), &made());
    assert_eq!(ours["serialNumber"], json!(made().serial));
    assert_eq!(ours["metadata"]["timestamp"], json!(made().at));
}

/// ADR-169: a commit given as the version says the list is of that commit, so it is not given when it may not be.
#[test]
fn the_commit_is_the_version_only_when_nothing_was_changed_since() {
    let version = |changed| {
        let list = packages(Some("Example"), &of_commit(changed));
        list["metadata"]["component"].get("version").cloned()
    };
    assert_eq!(version(Some(Some(false))), Some(json!("a".repeat(40))));
    for changed in [None, Some(Some(true)), Some(None)] {
        assert_eq!(version(changed), None, "{changed:?}");
    }
}
