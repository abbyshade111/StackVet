//! A version written as a range that stops before its closing bracket, or ends in a letter outside English. Each ended
//! the reading of every Java and Kotlin app that had one (backlog 0883).

use super::*;

fn is_exact(version: &str, gradle: bool) -> bool {
    matches!(classify(version, gradle), Kind::Exact)
}

#[test]
fn a_range_cut_short_is_a_range_and_not_one_version() {
    for gradle in [false, true] {
        assert!(is_exact("[1.2.3]", gradle), "the one exact form is read");
        for version in [
            "[", "(", "[]", "[1.2", "[1.2é", "[1.0🔑", "(é", "[1,2]", "[1,2)", "(,1.0]",
        ] {
            assert!(!is_exact(version, gradle), "{version}");
        }
    }
    assert!(!is_exact("]", true));
    assert!(!is_exact("]1.0é", true));
}
