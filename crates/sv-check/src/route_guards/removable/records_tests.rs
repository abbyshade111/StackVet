use super::*;

fn read(lines: &[&str]) -> Vec<Record> {
    lines
        .iter()
        .map(|l| Record::read(l).unwrap_or_else(|why| panic!("{l}: {why}")))
        .collect()
}

fn at(path: &str, lines: &[&str]) -> Option<(String, String)> {
    at_a_record(path, &read(lines)).map(|a| (a.address, a.made_up))
}

#[test]
fn a_page_is_asked_for_at_the_record_it_begins_like() {
    for (path, line, address, made_up) in [
        (
            "/topic/<int:topic_id>/edit",
            "/topic/1",
            "/topic/1/edit",
            "/topic/987654/edit",
        ),
        (
            "/topic/<int:id>/edit/",
            "/topic/1/",
            "/topic/1/edit/",
            "/topic/987654/edit/",
        ),
        (
            "/<int:forum_id>/topic/new",
            "/1",
            "/1/topic/new",
            "/987654/topic/new",
        ),
        ("/user/<name>", "/user/ann", "/user/ann", "/user/boo"),
        (
            "/t/<int:id>-<slug>/edit",
            "/t/1-hello",
            "/t/1-hello/edit",
            "/t/2-ifmmp/edit",
        ),
        (
            "/t/<int:id>/p/<int:post>/r",
            "/t/1/p/2",
            "/t/1/p/2/r",
            "/t/987654/p/987654/r",
        ),
        (
            "/projects/<uuid:code>/checks/",
            "/projects/{seed:PROJECT}",
            "/projects/{seed:PROJECT}/checks/",
            "/projects/{made-up:PROJECT}/checks/",
        ),
    ] {
        assert_eq!(
            at(path, &[line]),
            Some((address.to_owned(), made_up.to_owned())),
            "{path} at {line}"
        );
    }
}

#[test]
fn a_line_that_does_not_fit_the_page_fills_in_nothing() {
    for (path, line) in [
        ("/topic/<int:id>/edit", "/post/1"),
        ("/topic/<int:id>/edit", "/topic/one"),
        ("/topic/<int:id>/edit", "/topic"),
        ("/projects/<uuid:code>/checks", "/projects/1"),
        ("/t/<int:id>-<slug>/edit", "/t/1"),
        // The record it names is about half of the address only.
        ("/t/<int:id>/p/<int:post>/r", "/t/1"),
        // Longer than the page.
        ("/topic/<int:id>", "/topic/1/edit"),
        // What takes slashes too, and a regular expression, are not read.
        ("/files/<path:name>", "/files/a"),
        ("/^notes/(?P<id>[0-9]+)/$", "/notes/1"),
        // Nothing to fill in.
        ("/topic/all", "/topic"),
    ] {
        assert_eq!(at(path, &[line]), None, "{path} at {line}");
    }
    assert_eq!(
        at("/post/<int:id>/raw", &["/topic/1", "/post/2"])
            .unwrap()
            .0,
        "/post/2/raw"
    );
}

#[test]
fn a_line_that_is_no_address_is_refused() {
    for line in [
        "topic/1",
        "",
        "/",
        "//elsewhere.example/1",
        "/topic/../admin",
        "/topic/1?as=admin",
        "/topic/1 HTTP/1.1",
        "/topic/1\r\nX: y",
        "/topic/%2e%2e",
        "/topic/{id}",
        "/topic/{made-up:ID}",
        "/topic/{seed:}",
    ] {
        assert!(Record::read(line).is_err(), "{line:?}");
    }
    assert_eq!(
        read(&["/a/{seed:ONE}/{seed:TWO}"])[0].cites(),
        ["ONE", "TWO"]
    );
}

#[test]
fn how_the_pages_of_one_kind_begin() {
    let begins = |path| kind(path);
    assert_eq!(
        begins("/topic/<int:id>/edit").as_deref(),
        Some("/topic/<int:id>")
    );
    assert_eq!(
        begins("/c/<uuid:code>/pings/<int:n>/body/").as_deref(),
        Some("/c/<uuid:code>/pings/<int:n>")
    );
    assert_eq!(begins("/files/<path:name>"), None);
    assert_eq!(begins("/topic/all"), None);
}

#[test]
fn a_made_up_value_keeps_its_shape_and_is_never_the_same() {
    assert_eq!(made_up("1"), "987654");
    assert_eq!(made_up("987654"), "987655");
    let code = "0f9e8d7c-6b5a-4f3e-9d2c-1b0a9f8e7d6c";
    let other = made_up(code);
    assert_ne!(other, code);
    let uuid = parts("/<uuid:code>").unwrap();
    let Part::ToFillIn(takes) = &uuid[0] else {
        panic!("a part to fill in")
    };
    assert!(takes.is_match(code) && takes.is_match(&other), "{other}");
    for value in ["a", "f", "z", "Z", "9", "a1", "hello-world", "AbZ09"] {
        assert_ne!(made_up(value), value);
        assert_eq!(
            made_up(value).len(),
            value.len().max(if value == "9" { 6 } else { 0 })
        );
    }
}

#[test]
fn a_value_the_setup_step_prints_is_put_in_and_one_it_does_not_is_said() {
    let printed = BTreeMap::from([
        ("NOTE".to_owned(), "a1".to_owned()),
        ("BAD".to_owned(), "x/../secret-value".to_owned()),
    ]);
    assert_eq!(
        filled("/n/{seed:NOTE}/edit", &printed).unwrap(),
        "/n/a1/edit"
    );
    assert_eq!(
        filled("/n/{made-up:NOTE}/edit", &printed).unwrap(),
        "/n/b2/edit"
    );
    assert_eq!(filled("/plain", &printed).unwrap(), "/plain");
    let missing = filled("/n/{seed:OTHER}", &printed).unwrap_err();
    assert!(missing.contains("printed no `OTHER=…` line"), "{missing}");
    let bad = filled("/n/{seed:BAD}", &printed).unwrap_err();
    assert!(
        bad.contains("`BAD`") && !bad.contains("secret-value"),
        "{bad}"
    );
}
