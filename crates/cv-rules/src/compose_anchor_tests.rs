//! A compose file that shares settings through an anchor (backlog 0750): the services that need no alias are read, and
//! each that does is named as not read, with its line and why, never read as if its settings were not set.

use crate::compose;

const FILE: &str = "x-env: &env\n  NODE_ENV: production\nservices:\n  api:\n    image: api\n    environment:\n      <<: *env\n  web:\n    image: web\n    environment:\n      NODE_ENV: development\n";

#[test]
fn the_service_without_an_alias_is_read_and_the_one_with_it_is_named_not_read() {
    let (units, not_read) = compose::read("compose.yaml", FILE).expect("read in part, not refused");
    let names: Vec<&str> = units.iter().map(|u| u.name.as_str()).collect();
    assert_eq!(names, ["compose service `web`"]);
    assert_eq!(
        units[0].env.len(),
        1,
        "the readable service's environment was read: {:?}",
        units[0].env
    );
    assert_eq!(not_read.len(), 1);
    assert_eq!((not_read[0].name.as_str(), not_read[0].line), ("api", 5));
    assert!(not_read[0].why.contains("merge key"), "{}", not_read[0].why);
}

#[test]
fn a_file_whose_services_are_an_alias_is_not_read_and_says_why() {
    let why =
        compose::read("compose.yaml", "x: &s\n  a:\n    image: a\nservices: *s\n").unwrap_err();
    assert!(why.contains("alias"), "{why}");
}
