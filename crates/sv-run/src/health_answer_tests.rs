//! An app that answers its health path with an error is said to have answered, and with what (backlog 1086).

use super::*;
use crate::{CannotRun, Exited, services::Service};

fn answer(first: u16, last: u16) -> HealthAnswer {
    HealthAnswer { first, last }
}

/// What `wget -S` of busybox 1.36 printed for each, on 31 December 2026.
#[test]
fn the_statuses_are_read_from_what_wget_prints() {
    for (printed, read) in [
        (
            "  HTTP/1.0 400 Bad Request\nwget: server returned error: HTTP/1.0 400 Bad Request\n",
            Some(answer(400, 400)),
        ),
        (
            "  HTTP/1.0 301 Moved Permanently\n  Server: x\n  Location: /500\n  HTTP/1.0 500 Internal Server Error\n\
             wget: server returned error: HTTP/1.0 500 Internal Server Error\n",
            Some(answer(301, 500)),
        ),
        (
            "  HTTP/1.0 301 Moved Permanently\n  Location: https://app:8000/x\nwget: note: TLS certificate validation not \
             implemented\nwget: error getting response: Connection reset by peer\n",
            Some(answer(301, 301)),
        ),
        // A header's second line is not an answer, whatever it says.
        (
            "  HTTP/1.0 200 OK\n  X: \n    HTTP/1.1 400 Bad\nwget: bad header line:   HTTP/1.1 400 Bad\n",
            Some(answer(200, 200)),
        ),
        // No answer at all, or not one in HTTP.
        (
            "wget: can't connect to remote host (172.18.0.2): Connection refused\n",
            None,
        ),
        ("wget: download timed out\n", None),
        ("wget: error getting response\n", None),
        (
            "  not http at all\n  \nwget: error getting response\n",
            None,
        ),
        (
            "  HTTP/1.0 what\n  HTTP/1.0 99999 No\n  HTTP/1.0 100 Continue\n",
            None,
        ),
        ("", None),
    ] {
        assert_eq!(HealthAnswer::read(printed), read, "{printed}");
    }
}

fn never_ready(answered: Option<HealthAnswer>) -> CannotRun {
    CannotRun::NeverReady {
        waited_seconds: 60,
        detail: "Its last output was: ready.".to_owned(),
        loopback: Some("127.0.0.1"),
        crashed: false,
        exited: None,
        answered,
        wants: None,
    }
}

#[test]
fn an_app_that_answered_is_never_said_not_to_have_or_sent_to_look_at_where_it_listens() {
    for (status, said) in [
        (
            answer(400, 400),
            "answered with an error, 400, and never with a page",
        ),
        (
            answer(404, 404),
            "answered with an error, 404, and never with a page",
        ),
        (
            answer(503, 503),
            "answered with an error, 503, and never with a page",
        ),
        (
            answer(301, 301),
            "answered with a redirect, 301, and following it never reached a page, in",
        ),
        (
            answer(302, 500),
            "answered with a redirect, 302, and following it never reached a page (it ended in 500)",
        ),
        (
            answer(200, 200),
            "answered with 200, and the answer could not be read to its end",
        ),
    ] {
        let reason = never_ready(Some(status));
        let text = reason.explain();
        assert!(
            text.starts_with(&format!("The app started, and its health path {said}")),
            "{text}"
        );
        assert!(!text.contains("never answered"), "{text}");
        // It was reached, so where it listens is not the cause, even with the address in its start command.
        assert!(
            !text.contains("127.0.0.1") && !text.contains("0.0.0.0"),
            "{text}"
        );
        assert!(text.contains("not assessed"), "{text}");
        assert!(!text.contains("will not start"), "{text}");
        assert_eq!(
            reason.kind(),
            "it started, and never answered its health path with a page"
        );
    }
    // The control: with no answer, it is said not to have answered, and the address is named.
    let reason = never_ready(None);
    let text = reason.explain();
    assert!(
        text.starts_with("The app started but never answered on its health path within 60s."),
        "{text}"
    );
    assert!(
        text.contains("names 127.0.0.1, which is the likely cause"),
        "{text}"
    );
    assert_eq!(reason.kind(), "it started and never answered");
}

#[test]
fn each_status_is_given_its_own_likely_cause() {
    for (statuses, named) in [
        (&[400, 421][..], "`ALLOWED_HOSTS`"),
        (&[401], "without signing in"),
        (&[403], "`config.hosts`"),
        (&[404, 410], "Nothing is at that path"),
        (&[301, 302, 307, 308], "`SECURE_SSL_REDIRECT`"),
        (&[500, 503], "the error is one of its own"),
        (&[200, 405, 429], "Name a path the app answers with a page"),
    ] {
        for status in statuses {
            let text = never_ready(Some(answer(*status, *status))).explain();
            assert!(text.contains(named), "{status}: {text}");
        }
    }
    // What a redirect ended in says more than the redirect.
    let text = never_ready(Some(answer(302, 404))).explain();
    assert!(text.contains("Nothing is at that path"), "{text}");
    // Advice to loosen a setting is always for the copy `sv` runs, never for the app as it is shipped.
    for status in [400, 403, 301] {
        let text = never_ready(Some(answer(status, status))).explain();
        assert!(
            text.contains("under `[stack.run] env`") && text.contains("as it is shipped keeps"),
            "{status}: {text}"
        );
    }
}

#[test]
fn an_app_that_failed_inside_is_told_what_its_own_output_says_first() {
    let with = |status: u16, crashed: bool, wants: Option<Service>| {
        CannotRun::NeverReady {
            waited_seconds: 60,
            detail: "Its output holds an error: KeyError: 'X'".to_owned(),
            loopback: None,
            crashed,
            exited: None,
            answered: Some(answer(status, status)),
            wants,
        }
        .explain()
    };
    assert!(with(500, true, None).contains("That error is why"));
    assert!(with(500, false, Some(Service::Postgres)).contains("`services = [\"postgres\"]`"));
    // An app that turned `sv` away is up: what it printed about something else is not why.
    for text in [
        with(400, true, None),
        with(400, false, Some(Service::Postgres)),
    ] {
        assert!(
            text.contains("`ALLOWED_HOSTS`")
                && !text.contains("That error is why")
                && !text.contains("services ="),
            "{text}"
        );
    }
}

#[test]
fn an_app_that_answered_and_then_stopped_is_said_to_have_done_both() {
    let text = CannotRun::NeverReady {
        waited_seconds: 7,
        detail: "It stopped with an error: KeyError: 'X'".to_owned(),
        loopback: None,
        crashed: true,
        exited: Some(Exited {
            code: 3,
            out_of_memory: false,
        }),
        answered: Some(answer(503, 503)),
        wants: None,
    }
    .explain();
    assert!(
        text.starts_with(
            "The app stopped 7s after it started, with exit code 3. Before that, its health path answered with an \
             error, 503, and never with a page."
        ),
        "{text}"
    );
}
