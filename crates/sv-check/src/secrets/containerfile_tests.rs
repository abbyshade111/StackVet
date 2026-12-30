//! Backlog 1041: a password written without quotes is found under every name a Dockerfile goes by. Until 29 December 2026
//! it was found in `Containerfile` and missed in `Containerfile.prod`.

use super::*;

#[test]
fn an_unquoted_password_is_found_under_every_name() {
    let rules = SecretRules::shared().expect("the rules sv ships");
    // Built from pieces, so this file holds none.
    let value = ["Wq8zR3", "kT5vN1", "pL7xC4"].concat();
    let text = format!("FROM node:22\nENV DB_PASSWORD {value}\n");
    for file in [
        "Dockerfile",
        "Containerfile",
        "deploy/Containerfile.prod",
        "api.Containerfile",
        "Dockerfile-prod",
    ] {
        let found = scan_text(rules, file, &text);
        assert_eq!(found.len(), 1, "{file}: {found:#?}");
        assert_eq!(found[0].location.line, 2, "{file}");
        assert!(
            !serde_json::to_string(&found).unwrap().contains(&value),
            "{file}: the password reached the finding"
        );
    }
    // The control: in a file of no such name, the same line is prose.
    assert!(scan_text(rules, "notes.txt", &text).is_empty());
}
