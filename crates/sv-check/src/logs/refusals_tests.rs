//! The credit for logging refusals is whole only when a stranger's and a signed-in user's were both seen (ADR-188).

use crate::logs::{LogOutcome, Markers, UserRefusal, Window, evaluate};

const STRANGERS: &str = "\
GET /account?sv-log-refused-4a91=1 302
GET /notes?sv-log-refused1-4a91=1 302
";
const USERS: &str = "GET /admin?sv-log-user-refused-4a91=1 403\n";

/// Two private pages refused to a stranger; `refused` of the two admin pages listed refused to the test user.
fn markers(refused: usize) -> Markers {
    Markers {
        refused_requests: vec![
            ("sv-log-refused-4a91".to_owned(), 302, 0),
            ("sv-log-refused1-4a91".to_owned(), 302, 1),
        ],
        refused_signed_in: [("", "/admin"), ("1", "/admin/people")][..refused]
            .iter()
            .map(|(n, path)| UserRefusal {
                status: 403,
                window: Window {
                    open: format!("sv-log-before-user{n}-4a91"),
                    close: format!("sv-log-after-user{n}-4a91"),
                    login_path: (*path).to_owned(),
                },
                marker: Some(format!("sv-log-user-refused{n}-4a91")),
            })
            .collect(),
        admin_pages: 2,
        ..Default::default()
    }
}

/// Whether the credit is whole, and its words.
fn credit(o: &LogOutcome) -> Option<(bool, &str)> {
    (o.verified.iter())
        .find(|v| v.check_id == "probe.authorization-failure-logged")
        .map(|v| (!v.in_part, v.scope.as_str()))
}

#[test]
fn both_kinds_logged_with_their_status_are_whole() {
    let o = evaluate(&markers(1), &format!("{STRANGERS}{USERS}"));
    let (whole, words) = credit(&o).expect("credited");
    assert!(whole, "{words}");
    assert!(words.starts_with("2 private pages"), "{words}");
    assert!(
        words.contains("; 1 admin page requested by the ordinary test user, signed in"),
        "{words}"
    );
}

#[test]
fn a_signed_in_users_refusal_that_was_not_logged_leaves_it_in_part_and_is_no_finding() {
    let o = evaluate(&markers(1), STRANGERS);
    let (whole, words) = credit(&o).expect("credited for the strangers'");
    assert!(!whole, "{words}");
    assert!(words.contains("that refusal was not found"), "{words}");
    assert!(o.findings.is_empty(), "{:?}", o.findings);
}

#[test]
fn one_admin_page_logged_does_not_stand_for_the_other() {
    let o = evaluate(&markers(2), &format!("{STRANGERS}{USERS}"));
    let (whole, words) = credit(&o).expect("credited");
    assert!(!whole, "{words}");
}

#[test]
fn an_app_with_no_admin_page_listed_is_in_part_and_is_told_why() {
    let mut m = markers(0);
    m.admin_pages = 0;
    let o = evaluate(&m, STRANGERS);
    let (whole, words) = credit(&o).expect("credited for the strangers'");
    assert!(!whole, "{words}");
    assert!(
        words.contains("stackvet.toml lists no admin page"),
        "{words}"
    );
}

#[test]
fn an_admin_page_that_was_not_shown_refused_is_in_part_and_not_called_missing_from_the_file() {
    let o = evaluate(&markers(0), STRANGERS);
    let (whole, words) = credit(&o).expect("credited for the strangers'");
    assert!(!whole, "{words}");
    assert!(words.contains("no admin page was shown refused"), "{words}");
}

/// Made to fool it: the request is in the log, and nothing on its line says it was refused.
#[test]
fn a_log_of_traffic_does_not_count_as_a_signed_in_users_refusal() {
    let log = format!("{STRANGERS}GET /admin?sv-log-user-refused-4a91=1\n");
    let o = evaluate(&markers(1), &log);
    let (whole, words) = credit(&o).expect("credited for the strangers'");
    assert!(!whole, "{words}");
}

#[test]
fn a_signed_in_users_refusal_alone_is_in_part() {
    let o = evaluate(&markers(1), USERS);
    let (whole, words) = credit(&o).expect("credited for the user's");
    assert!(!whole, "{words}");
    assert!(
        words.starts_with("no refusal of somebody not signed in"),
        "{words}"
    );
}

/// An app that compares whole addresses has no admin page at a marked one, so the page's own address is asked for
/// between two marked requests, and the marked one is not counted.
fn by_its_own_address(inside: &str, outside: &str) -> Option<bool> {
    let mut m = markers(1);
    m.refused_signed_in[0].marker = None;
    let log = format!(
        "{STRANGERS}GET /sv-log-before-user-4a91 404\n{inside}\nGET /sv-log-after-user-4a91 404\n{outside}\n"
    );
    credit(&evaluate(&m, &log)).map(|(whole, _)| whole)
}

#[test]
fn a_refusal_logged_between_the_two_marked_requests_counts() {
    let line = "event=authorization-refused path=/admin account=1 status=403";
    assert_eq!(by_its_own_address(line, ""), Some(true));
    // An app may write the request first, with no status, and the refusal after it.
    let both = format!("GET /admin\n{line}");
    assert_eq!(by_its_own_address(&both, ""), Some(true));
}

/// Made to fool it: each is a line some app writes, and none records this refusal.
#[test]
fn a_line_between_them_that_is_not_this_refusal_does_not_count() {
    for line in [
        "GET /admin",
        "GET /admin 200",
        "worker 7 finished with 403 jobs left",
        "event=authorization-refused path=/other status=403",
    ] {
        assert_eq!(by_its_own_address(line, ""), Some(false), "{line}");
    }
    // The refusal of another moment: somebody else's request for the page, outside the two.
    assert_eq!(by_its_own_address("", "GET /admin 403"), Some(false));
}
