//! Backlog 0625 part 11, ADR-163: `sensitive`, the actions the owner counts as highly sensitive, written as one
//! `[stack.run.users.sensitive]` table or as several `[[stack.run.users.sensitive]]` entries, each with `check` and an
//! optional `confirm`.

use super::*;

const HEAD: &str = "manifest-version = 1\n[app]\nname = \"R\"\n[stack]\nlanguages = [\"python\"]\n[stack.run]\nstart = \"python app.py\"\n[stack.run.users]\n";

fn parsed(text: &str) -> anyhow::Result<Vec<SensitiveAction>> {
    Ok(Manifest::parse(
        &format!("{HEAD}{text}"),
        std::path::Path::new("stackvet.toml"),
    )?
    .stack
    .run
    .users
    .expect("the setup: a users section")
    .sensitive)
}

fn sensitive(text: &str) -> Vec<SensitiveAction> {
    parsed(text).unwrap_or_else(|e| panic!("{e:#}"))
}

#[test]
fn one_table_is_a_list_of_one_posted_by_default() {
    let got = sensitive(
        "[stack.run.users.sensitive]\npath = \"/transfer\"\nform = { password = \"{password}\", note = \"{marker}\" }\n\
         check = \"/transfers\"\n",
    );
    assert_eq!(got.len(), 1);
    assert_eq!(got[0].method, "POST");
    assert_eq!(got[0].check, "/transfers");
    assert!(got[0].confirm.is_none());
    assert!(got[0].asks_password());
}

#[test]
fn several_entries_are_kept_in_order_and_a_confirm_carries_the_password() {
    let got = sensitive(
        "[[stack.run.users.sensitive]]\npath = \"/transfer\"\nform = { note = \"{marker}\" }\ncheck = \"/transfers\"\n\n\
         [[stack.run.users.sensitive]]\nmethod = \"DELETE\"\npath = \"/project\"\njson = { name = \"{marker}\" }\n\
         check = \"/log\"\nconfirm = { path = \"/sudo\", form = { password = \"{password}\" } }\n",
    );
    let paths: Vec<&str> = got.iter().map(|s| s.path.as_str()).collect();
    assert_eq!(paths, ["/transfer", "/project"]);
    assert!(!got[0].asks_password(), "no `{{password}}` in it");
    assert_eq!(got[1].method, "DELETE");
    assert!(got[1].asks_password(), "its confirm carries it");
}

#[test]
fn an_entry_without_check_or_with_a_field_of_its_own_is_refused() {
    assert!(parsed("[stack.run.users.sensitive]\npath = \"/transfer\"\n").is_err());
    assert!(
        parsed("[stack.run.users.sensitive]\npath = \"/t\"\ncheck = \"/c\"\nshows = \"/c\"\n")
            .is_err()
    );
}

#[test]
fn the_field_list_is_the_structs_own() {
    // serde names every field it takes when it meets one it does not.
    let err = toml::from_str::<SensitiveAction>("path = \"/t\"\ncheck = \"/c\"\nnot-a-field = 1\n")
        .expect_err("an unknown field is refused")
        .to_string();
    let listed = err
        .split("expected one of ")
        .nth(1)
        .unwrap_or_else(|| panic!("{err}"));
    let mut said: Vec<&str> = listed
        .split(',')
        .map(|f| f.trim().trim_matches('`'))
        .map(|f| f.split('`').next().unwrap_or(f).trim())
        .filter(|f| !f.is_empty())
        .collect();
    said.sort_unstable();
    let mut ours: Vec<&str> = SENSITIVE_FIELDS.to_vec();
    ours.sort_unstable();
    assert_eq!(said, ours, "{err}");
}

#[test]
fn a_wrong_field_in_an_entry_is_named_with_its_table() {
    // The message's sections come from walking the manifest's own types, so the new table is there with no list to keep.
    let message = match Manifest::parse(
        &format!(
            "{HEAD}[[stack.run.users.sensitive]]\npath = \"/t\"\ncheck = \"/c\"\nshows = \"/c\"\n"
        ),
        std::path::Path::new("stackvet.toml"),
    ) {
        Ok(_) => panic!("an entry with a field of its own was read"),
        Err(e) => format!("{e:#}"),
    };
    assert!(
        message.contains("`shows` is not a field of [[stack.run.users.sensitive]] number 1."),
        "{message}"
    );
    assert!(message.contains("`check`"), "{message}");
}
