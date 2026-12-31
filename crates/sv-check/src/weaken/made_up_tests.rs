use super::*;

const ASKED: (&str, &str) = ("/post/1/edit", "/post/987654/edit");

fn page(status: u16, body: &str) -> ProbeResponse {
    ProbeResponse {
        id: String::new(),
        status,
        headers: Vec::new(),
        body: body.to_owned(),
    }
}

fn nothing_shown(real: &ProbeResponse, first: &ProbeResponse, second: &ProbeResponse) -> bool {
    shows_no_record(Some(real), [Some(first), Some(second)], ASKED)
}

#[test]
fn a_page_that_says_all_is_well_for_a_record_that_is_not_there_has_shown_nothing() {
    let same = page(200, "<h1>Unknown error</h1><p>Could not load post data</p>");
    assert!(nothing_shown(&same, &same, &same));
}

#[test]
fn the_records_own_number_and_a_code_that_is_new_each_time_are_not_counted() {
    let form = |post: &str, code: &str| {
        page(
            200,
            &format!(
                "<form action=\"/post/{post}/edit\"><input value=\"{code}\"><b>Post {post}</b>"
            ),
        )
    };
    assert!(nothing_shown(
        &form("1", "k3Jd0s"),
        &form("987654", "zz81Qa"),
        &form("987654", "p0Lm2x")
    ));
    // With the code the same both times it is no longer new each time, and the page of the record differs by it.
    assert!(!nothing_shown(
        &form("1", "k3Jd0s"),
        &form("987654", "zz81Qa"),
        &form("987654", "zz81Qa")
    ));
}

#[test]
fn a_code_with_marks_in_it_that_come_and_go_does_not_make_a_page_another() {
    // As Flask signs one: in letters, digits, `-`, and `_`, with dots between its parts.
    let form = |code: &str| {
        page(
            200,
            &format!("<input name=\"code\" value=\"{code}\">Not found"),
        )
    };
    assert!(nothing_shown(
        &form("IjE-Mj_Q.aVx-1w.k3-J_d0s"),
        &form("IjEaMjcQ.aVxb1w.zz81Qa9x"),
        &form("IjEbMjdQ.aVxc1w.p0Lm2x7y")
    ));
}

#[test]
fn a_page_that_reads_otherwise_for_the_record_has_shown_something() {
    let missing = page(200, "<p>Could not load post data</p>");
    for real in [
        page(200, "<p>Dear diary, today it rained</p>"),
        page(200, "<p>Could not load post data</p><p>More</p>"),
        page(200, "<p>Could not load post date</p>"),
    ] {
        assert!(!nothing_shown(&real, &missing, &missing), "{real:?}");
    }
    // Or when only the record is answered with a page at all.
    let real = page(200, "the same words");
    for status in [302, 401, 404, 500] {
        let other = page(status, "the same words");
        assert!(!nothing_shown(&real, &other, &other), "{status}");
    }
}

#[test]
fn what_cannot_be_compared_has_shown_nothing() {
    let real = page(200, "a note");
    let other = page(200, "nothing here");
    assert!(shows_no_record(None, [Some(&other), Some(&other)], ASKED));
    assert!(shows_no_record(Some(&real), [None, Some(&other)], ASKED));
    assert!(shows_no_record(Some(&real), [Some(&other), None], ASKED));
    // One that was cut short may differ past the cut.
    let long = page(200, &"x".repeat(crate::probes::KEPT_WHOLE_CHARS));
    assert!(nothing_shown(&long, &other, &other));
    // Answered two ways, or with more on it the second time.
    assert!(nothing_shown(&real, &other, &page(404, "nothing here")));
    assert!(nothing_shown(
        &real,
        &other,
        &page(200, "nothing here, again")
    ));
}
