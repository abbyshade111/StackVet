//! What a report writes out of the pass-through's record (backlog 0962; ADR-159): a count that is none is left out,
//! and one that is not is there.

use super::*;

#[test]
fn a_count_is_written_out_only_when_there_is_something_to_count() {
    let written = serde_json::to_value(Seen {
        in_flight: 1,
        unread: 2,
        via_http: 3,
        refused_http: 4,
        refused_with_status: 5,
        elsewhere: 6,
        ..Seen::default()
    })
    .unwrap();
    let none = serde_json::to_value(Seen::default()).unwrap();
    for (key, count) in [
        ("in_flight", 1),
        ("unread", 2),
        ("via_http", 3),
        ("refused_http", 4),
        ("refused_with_status", 5),
        ("elsewhere", 6),
    ] {
        assert_eq!(written[key], count, "{key}");
        assert_eq!(none.get(key), None, "{key}");
    }
}
