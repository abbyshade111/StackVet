//! "What StackVet saw" (backlog 0378): an exchange read as its request and its answer, with only the words a person
//! would see on the page, and never the markup a hidden form field's value lives in.

use super::*;

fn exchange(
    id: &str,
    method: &str,
    path: &str,
    status: u16,
    headers: &[(&str, &str)],
    body: &str,
) -> seen::Exchange {
    seen::Exchange {
        id: id.into(),
        method: method.into(),
        path: path.into(),
        status,
        headers: headers
            .iter()
            .map(|(n, v)| ((*n).to_owned(), (*v).to_owned()))
            .collect(),
        body: body.into(),
        prompt: None,
    }
}

#[test]
fn a_reply_is_quoted_by_its_visible_words_only() {
    let page = "<!doctype html><html><head><title>Sign in</title><style>p{color:red}</style></head><body>\
                <p><a href=\"/\">Home</a></p><form><input type=\"hidden\" name=\"csrf_token\" value=\"secret-ish-value\">\
                <p>Wrong email &amp; password.</p></form><script>var k='hidden';</script></body></html>";
    let line = exchange_line(&exchange("guess-0", "POST", "/login", 401, &[], page));
    assert_eq!(
        line,
        "POST /login answered 401: \"Home Wrong email & password.\""
    );
    // The setup: the value and the script were in the page, so leaving them out is the code's doing.
    assert!(page.contains("secret-ish-value") && page.contains("var k"));
    assert!(
        !line.contains("secret-ish-value") && !line.contains("var k") && !line.contains("Sign in")
    );
}

#[test]
fn a_redirect_says_where_it_sent_the_browser_and_a_long_reply_is_cut() {
    let line = exchange_line(&exchange(
        "burst-1",
        "POST",
        "/notes",
        303,
        &[("location", "/notes/3")],
        "",
    ));
    assert_eq!(
        line,
        "POST /notes answered 303, sending the browser to /notes/3"
    );
    let long = format!("<p>{}</p>", "word ".repeat(100));
    let line = exchange_line(&exchange("x", "GET", "/", 200, &[], &long));
    assert!(line.ends_with("…\""), "{line}");
    assert!(line.chars().count() < SAW_CHARS + 40, "{line}");
}

#[test]
fn a_reading_of_the_container_says_what_it_was_doing() {
    let r = seen::Reading {
        id: "liveness-2".into(),
        after: "after the sign-in questions".into(),
        status: "running".into(),
        restarts: 1,
        exit_code: 0,
        out_of_memory: false,
        answered: false,
        answered_with: None,
        not_asked: None,
    };
    assert_eq!(
        reading_line(&r),
        "The app's container, after the sign-in questions: it was running, restarted 1 time, and did not answer its health path"
    );
}

/// Only the readings a finding names are quoted for it, and one that never restarted is not said to have (backlog 1065).
#[test]
fn a_finding_quotes_the_reading_it_names_and_no_other() {
    let reading = |id: &str, after: &str| seen::Reading {
        id: id.into(),
        after: after.into(),
        status: "running".into(),
        restarts: 0,
        exit_code: 0,
        out_of_memory: false,
        answered: true,
        answered_with: None,
        not_asked: None,
    };
    let mut report = crate::next_step_tests::empty_report(Vec::new());
    report.seen = Some(seen::Seen {
        liveness: vec![
            reading("liveness-1", "before the questions"),
            reading("liveness-2", "after the questions"),
        ],
        ..Default::default()
    });
    let mut f = crate::said_exactly_tests::finding();
    f.evidence = vec!["liveness-2".into()];
    assert_eq!(
        what_was_seen(&report, &f),
        [
            "The app's container, after the questions: it was running, and answered its health path",
            "Each is in full in seen.json, beside this report.",
        ]
    );
    // One that answered, and not with its page, is said to have done both (backlog 1090).
    let bad_gateway = seen::Reading {
        answered: false,
        answered_with: Some(502),
        ..reading("liveness-1", "after the questions")
    };
    assert_eq!(
        reading_line(&bad_gateway),
        "The app's container, after the questions: it was running, and answered its health path with 502, not a page"
    );
}

#[test]
fn a_reply_that_just_fits_is_quoted_whole() {
    let words = "w".repeat(SAW_CHARS);
    let line = |body: &str| exchange_line(&exchange("x", "GET", "/", 200, &[], body));
    assert_eq!(line(&words), format!("GET / answered 200: \"{words}\""));
    assert_eq!(
        line(&format!("{words}w")),
        format!("GET / answered 200: \"{words}…\"")
    );
}

#[test]
fn a_reading_that_could_not_be_asked_is_not_shown_as_a_silent_app() {
    let mut reading = seen::Reading {
        id: "container-1".into(),
        after: "after the last questions".into(),
        exit_code: 0,
        status: "running".into(),
        restarts: 0,
        out_of_memory: false,
        answered: false,
        answered_with: None,
        not_asked: None,
    };
    assert!(
        reading_line(&reading).contains("did not answer"),
        "the control"
    );
    reading.not_asked = Some("the container the questions are sent from was gone".into());
    let line = reading_line(&reading);
    assert!(
        line.contains("it was running") && line.contains("could not be asked: the container the"),
        "{line}"
    );
    assert!(!line.contains("did not answer"), "{line}");
}
