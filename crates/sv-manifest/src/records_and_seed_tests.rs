//! `records` and `seed` under `[stack.run]` (backlog 1089, ADR-192): one setup step, wherever it is written.

use super::*;

const USERS: &str = "[stack.run.users]\nprivate = [\"/account\"]\n\
    login = { path = \"/login\", form = { email = \"{user}\", password = \"{password}\" } }\n";

fn read(run: &str, users: &str) -> Result<RunSection> {
    let text = format!(
        "[app]\nname = \"Notes\"\n[stack]\nlanguages = [\"python\"]\n[stack.run]\n\
         image = \"python:3.12-slim\"\nstart = \"python app.py\"\n{run}\n{users}"
    );
    Ok(Manifest::parse(&text, Path::new("stackvet.toml"))?
        .stack
        .run)
}

#[test]
fn the_setup_step_is_found_wherever_it_is_written() {
    let alone = read("records = [\"/note/1\"]\nseed = \"python seed.py\"", "").unwrap();
    assert_eq!(alone.records, ["/note/1"]);
    assert_eq!(alone.setup(), Some("python seed.py"));
    let users = read("", &format!("{USERS}seed = \"python users.py\"\n")).unwrap();
    assert_eq!(users.setup(), Some("python users.py"));
    // What signs in as the test users finds it in their table.
    let beside = read("seed = \"python seed.py\"", USERS).unwrap();
    assert_eq!(beside.setup(), Some("python seed.py"));
    assert_eq!(
        beside.users.unwrap().seed.as_deref(),
        Some("python seed.py")
    );
    assert_eq!(read("", "").unwrap().setup(), None);
    assert_eq!(read("seed = \" \"", "").unwrap().setup(), None);
}

#[test]
fn a_setup_step_in_both_places_is_refused() {
    let why = read(
        "seed = \"python seed.py\"",
        &format!("{USERS}seed = \"python users.py\"\n"),
    )
    .unwrap_err()
    .to_string();
    assert!(
        why.contains("`seed` under both `[stack.run]` and `[stack.run.users]`"),
        "{why}"
    );
}
