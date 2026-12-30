//! What a Caddyfile does with the header an app takes sign-in from (backlog 0965; ADR-157, Later, 30 December 2026).
//! Every answer here was the same when a real Caddy, 2.11.1 or 2.11.9, was sent a forged header with files like these.

use crate::passed_on_nginx_tests::{holds, named, run, said};

/// The answer for one site with these lines, which start at line 2, and Caddy's image at a version where one is given.
fn at(version: &str, lines: &str) -> String {
    let file = format!("example.com {{\n{lines}\n}}\n");
    let image = format!("FROM caddy:{version}\nUSER caddy\n");
    let mut files = vec![("Caddyfile", file.as_str())];
    if !version.is_empty() {
        files.push(("proxy/Dockerfile", image.as_str()));
    }
    said(&run(&files, named("X-User")))
}

fn answer(lines: &str) -> String {
    at("", lines)
}

const GO: &str = "reverse_proxy web:8000";
const ASK: &str = "forward_auth login:9000 {\nuri /check\ncopy_headers X-User\n}";

fn with(up: &str) -> String {
    format!("reverse_proxy web:8000 {{\n{up}\n}}")
}

#[test]
fn nothing_setting_the_header_is_a_finding_that_names_the_place() {
    holds(
        "bare",
        &answer(GO),
        "finding Caddyfile:2 ",
        "Caddyfile line 2 sends requests to web:8000 and nothing sets `X-User`",
    );
}

#[test]
fn a_header_set_or_taken_out_is_a_credit() {
    for (name, lines) in [
        ("set where it is sent", with("header_up X-User nobody")),
        ("taken out where it is sent", with("header_up -X-User")),
        ("every such header taken out", with("header_up -X-*")),
        ("all of them taken out", with("header_up -*")),
        (
            "whom Caddy checked",
            with("header_up x-user {http.auth.user.id}"),
        ),
        (
            "taken out before, though written after",
            format!("{GO}\nrequest_header -X-User"),
        ),
        (
            "in a route, in the order written",
            format!("route {{\nrequest_header X-User: nobody\n{GO}\n}}"),
        ),
        (
            "around a handle",
            format!("request_header -X-User\nhandle /a* {{\n{GO}\n}}"),
        ),
        (
            "its own value, once it was taken out",
            format!(
                "request_header -X-User\n{}",
                with("header_up X-User {header.X-User}")
            ),
        ),
    ] {
        holds(name, &answer(&lines), "credit ", "");
    }
}

#[test]
fn a_header_set_from_what_the_visitor_sent_is_a_finding() {
    for value in [
        "{header.X-User}",
        "{http.request.header.x-user}",
        "{query.user}",
        "{cookie.user}",
        "u-{header.X-User}",
    ] {
        let text = answer(&with(&format!("header_up X-User {value}")));
        holds(
            value,
            &text,
            "finding Caddyfile:3 ",
            "which the visitor writes",
        );
    }
}

/// Made to look right (ADR-169): the header is written, and a visitor's own still reaches the app.
#[test]
fn a_header_that_is_written_and_still_reaches_the_app_is_never_a_credit() {
    let text = answer(&with("header_up +X-User nobody"));
    holds("added beside the visitor's", &text, "finding ", "`+nobody`");

    let text = answer(&format!(
        "handle /a* {{\n{}\n}}\nhandle {{\n{GO}\n}}",
        with("header_up -X-User")
    ));
    holds(
        "another way in",
        &text,
        "finding Caddyfile:8 ",
        "though Caddyfile line 4 sets it",
    );

    let text = answer(&format!("route {{\n{GO}\nrequest_header -X-User\n}}"));
    holds("in a route, too late", &text, "finding Caddyfile:3 ", "");

    let text = answer(&with("header_up -*\nheader_up X-User {header.X-User}"));
    holds(
        "taken out, and put back as it was",
        &text,
        "finding ",
        "`{header.X-User}`",
    );

    let text = answer(&format!("request_header /a* -X-User\n{GO}"));
    holds(
        "for some paths only",
        &text,
        "unsure ",
        "for some requests and not for others",
    );

    let text = answer(&with("header_up X-User old new"));
    holds(
        "a change within its value",
        &text,
        "unsure ",
        "in a way cv does not read",
    );

    let text = answer(&with("header_up X-User: nobody"));
    holds(
        "a name with a colon",
        &text,
        "unsure ",
        "in a way cv does not read",
    );

    let text = answer(&with("header_up X-Users nobody"));
    holds("another header", &text, "finding ", "");
}

#[test]
fn a_header_copied_from_a_sign_in_service_is_judged_by_caddy_s_version() {
    let both = format!("{ASK}\n{GO}");
    for version in ["2.11.2", "2.11.9-alpine", "2.8.4", "2.12"] {
        holds(
            version,
            &at(version, &both),
            "credit Caddyfile:4 ",
            "copied from login:9000",
        );
    }
    for version in ["2.9.0", "2.10", "2.11.1-alpine"] {
        let text = at(version, &both);
        holds(
            version,
            &text,
            "unsure ",
            "Caddy 2.9.0 to 2.11.1 passes on a visitor's own",
        );
        holds(
            version,
            &text,
            "unsure ",
            &format!("this folder's image is `caddy:{version}`"),
        );
    }
    for version in ["", "2", "2.11", "latest", "alpine"] {
        holds(
            version,
            &at(version, &both),
            "unsure ",
            "no image in this folder says which version",
        );
    }
    // The visitor's own is taken out first, so no version matters. `request_header` runs after it, unless in a route.
    let first = format!("route {{\nrequest_header -X-User\n{ASK}\n{GO}\n}}");
    holds(
        "taken out first",
        &at("2.10.0", &first),
        "credit ",
        "copied from",
    );
    // Names in a block, and one name copied to another.
    let block = format!(
        "forward_auth login:9000 {{\nuri /check\ncopy_headers {{\nEmail\nRemote-User>X-User\n}}\n}}\n{GO}"
    );
    holds("a block", &at("2.11.9", &block), "credit Caddyfile:6 ", "");
    let away =
        format!("forward_auth login:9000 {{\nuri /check\ncopy_headers X-User>Email\n}}\n{GO}");
    holds(
        "copied to another name",
        &at("2.11.9", &away),
        "finding ",
        "",
    );
}

#[test]
fn a_snippet_is_read_where_it_is_imported_and_nothing_else_is_guessed() {
    let file = |site: &str| {
        format!("(clean) {{\nrequest_header -{{args[0]}}\n}}\nexample.com {{\n{site}\n}}\n")
    };
    let ask = |text: &str| said(&run(&[("Caddyfile", text)], named("X-User")));
    holds(
        "filled in",
        &ask(&file(&format!("import clean X-User\n{GO}"))),
        "credit ",
        "taken out",
    );
    holds(
        "filled in with another",
        &ask(&file(&format!("import clean X-Mail\n{GO}"))),
        "finding ",
        "",
    );
    holds(
        "inside a handle",
        &ask(&file(&format!("handle {{\nimport clean X-User\n{GO}\n}}"))),
        "credit ",
        "",
    );
    for (name, lines, has) in [
        (
            "not in the file",
            format!("import common\n{}", with("header_up -X-User")),
            "brings in `common`",
        ),
        (
            "a plugin's directive",
            format!("authorize with x\n{GO}"),
            "no directive of Caddy's own",
        ),
        (
            "does more",
            with("header_up -X-User\nhandle_response {\n}"),
            "does more with the request than cv reads",
        ),
        (
            "another protocol",
            "php_fastcgi web:9000".to_owned(),
            "`php_fastcgi`",
        ),
        (
            "a placeholder",
            with("header_up X-User {http.vars.who}"),
            "`{http.vars.who}`",
        ),
        (
            "from a header the file changes",
            format!(
                "request_header X-Mail x\n{}",
                with("header_up X-User {header.X-Mail}")
            ),
            "which this file changes too",
        ),
        (
            "nothing sent on",
            "respond ok".to_owned(),
            "no place that cv can tell",
        ),
    ] {
        holds(name, &answer(&lines), "unsure ", has);
    }
    let top = format!(
        "import sites/*\nexample.com {{\n{}\n}}\n",
        with("header_up -X-User")
    );
    holds("more sites", &ask(&top), "unsure ", "brings in `sites/*`");
    let order = format!(
        "{{\norder request_header last\n}}\nexample.com {{\nrequest_header -X-User\n{GO}\n}}\n"
    );
    holds(
        "another order",
        &ask(&order),
        "unsure ",
        "Caddyfile line 2 changes the order",
    );
    holds(
        "a cookie, with every header taken out before",
        &answer(&format!(
            "request_header -*\n{}",
            with("header_up X-User {cookie.user}")
        )),
        "unsure ",
        "the visitor's `cookie` header, which this file changes too",
    );
    let order = order.replace(GO, &with("header_up -X-User"));
    holds("which this does not turn on", &ask(&order), "credit ", "");
}

#[test]
fn a_file_made_to_take_long_does_not() {
    let start = std::time::Instant::now();
    let twice = "{args[1]}{args[1]}";
    let snippets: String = (0..12)
        .map(|i| format!("(s{i}) {{\nimport s{} {twice} {twice}\nimport s{} {twice} {twice}\nrequest_header X-Mail {twice}\n}}\n", i + 1, i + 1))
        .collect();
    let file = format!(
        "{snippets}(s12) {{\nencode gzip\n}}\nexample.com {{\nimport s0 aaaa aaaa\n{GO}\n}}\n"
    );
    let text = said(&run(&[("Caddyfile", &file)], named("X-User")));
    holds("deep", &text, "unsure ", "brings in `s");
    // A word too long to be filled in is left, and so is not known.
    let snippet = "(who) {\nreverse_proxy web:8000 {\nheader_up X-User {args[0]}\n}\n}\n";
    for (length, starts) in [(4_000, "credit "), (5_000, "unsure ")] {
        let word = "a".repeat(length);
        let file = format!("{snippet}example.com {{\nimport who {word}\n}}\n");
        let text = said(&run(&[("Caddyfile", &file)], named("X-User")));
        holds("a long word", &text, starts, "");
    }
    let many: String = (0..3_000)
        .map(|i| format!("handle /{i} {{\nrequest_header -X-User\nreverse_proxy web:{i}\n}}\n"))
        .collect();
    holds("many", &answer(&many), "credit ", "");
    assert!(start.elapsed().as_secs() < 20, "{:?}", start.elapsed());
}
