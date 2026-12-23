//! The first look reads a cookie by its attributes, not by the words in its header (23 December 2026). "httponly" or
//! "samesite" anywhere was enough before, so a cookie whose value or path held the word passed as one that has it.

use super::*;

fn home(cookie: &str) -> Vec<ProbeResponse> {
    vec![ProbeResponse {
        id: "home".into(),
        status: 200,
        headers: vec![
            ("content-type".to_owned(), "text/html".to_owned()),
            ("set-cookie".to_owned(), cookie.to_owned()),
        ],
        body: "<html>a page</html>".into(),
    }]
}

fn failing(cookie: &str) -> Vec<String> {
    evaluate(&home(cookie))
        .iter()
        .find(|f| f.rule_id == COOKIE_ATTRIBUTES.rule_id)
        .map(|f| f.requirement_ids.clone())
        .unwrap_or_default()
}

#[test]
fn the_word_in_a_cookies_value_or_path_is_not_the_attribute() {
    // The control: a cookie with both attributes has no finding, and one with neither names both.
    assert!(failing("sid=abc; HttpOnly; SameSite=Lax").is_empty());
    assert_eq!(failing("sid=abc; Path=/"), ["V3.3.2", "V3.3.4"]);

    assert_eq!(
        failing("theme=httponly-samesite; Path=/"),
        ["V3.3.2", "V3.3.4"]
    );
    assert_eq!(failing("sid=abc; Path=/httponly; SameSite=Lax"), ["V3.3.4"]);
    assert_eq!(failing("sid=abc; HttpOnly; Path=/samesite"), ["V3.3.2"]);
    assert_eq!(
        failing("sid=abc; NotHttpOnly; XSameSite=Lax"),
        ["V3.3.2", "V3.3.4"]
    );
}

#[test]
fn the_attributes_are_read_whatever_their_case_and_spacing() {
    assert!(failing("sid=abc;httponly;samesite=strict").is_empty());
    assert!(failing("sid=abc ;  HTTPONLY ;  SameSite = Lax").is_empty());
}
