//! What an nginx file does with the header an app takes sign-in from (backlog 0965; ADR-157, Later, 30 December
//! 2026). Every answer here was the same when a real nginx 1.24.0 was sent a forged header with files like these.

use crate::defaults::Table;
use crate::joins::IDENTITY_HEADER_PASSED_ON as RULE;
use crate::outcome::{Assessed, Outcome};
use crate::{Checked, Declared, IdentityHeader, check_declared};

const COMPOSE: &str = "services:\n  web:\n    build: .\n  docs:\n    image: ghcr.io/acme/docs:1\n";
const DOCKERFILE: &str = "FROM python:3.13-slim\nUSER app\nCMD [\"python\", \"app.py\"]\n";

pub fn named(header: &str) -> Declared {
    Declared {
        identity_header: Some(IdentityHeader {
            file: "stackvet.toml".to_owned(),
            header: header.to_owned(),
        }),
    }
}

/// The folder of a compose app whose `web` is built here, with these files.
pub fn run(files: &[(&str, &str)], declared: Declared) -> Checked {
    let root = sv_frameworks::scratch::Scratch::new("cv-passed-on");
    let base = [("compose.yaml", COMPOSE), ("Dockerfile", DOCKERFILE)];
    for (path, text) in base.iter().chain(files) {
        let path = root.path().join(path);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }
    check_declared(root.path(), &Table::load().unwrap(), declared)
}

pub fn rows(checked: &Checked) -> Vec<&Assessed> {
    checked
        .assessed
        .iter()
        .filter(|a| a.rule_id == RULE.id)
        .collect()
}

/// The one answer, as a word and its text: `finding`, `credit`, or `unsure`.
pub fn said(checked: &Checked) -> String {
    let rows = rows(checked);
    assert_eq!(rows.len(), 1, "one answer for one proxy: {rows:?}");
    match &rows[0].outcome {
        Outcome::Joined { found, at } => format!("finding {}:{} {found}", at.file, at.line),
        Outcome::SetSafe { value, at } => format!("credit {}:{} {value}", at.file, at.line),
        Outcome::Unknown { why } => format!("unsure {why}"),
        other => panic!("no such answer from this rule: {other:?}"),
    }
}

pub fn holds(name: &str, said: &str, starts: &str, has: &str) {
    assert!(said.starts_with(starts), "{name}: {starts}\n{said}");
    assert!(said.contains(has), "{name}: {has}\n{said}");
}

/// A whole nginx.conf with these lines in its one server, which start at line 4.
fn server(lines: &str) -> String {
    format!("events {{}}\nhttp {{\nserver {{\n{lines}\n}}\n}}\n")
}

fn answer(lines: &str) -> String {
    said(&run(&[("nginx.conf", &server(lines))], named("X-User")))
}

const GO: &str = "proxy_pass http://web:8000;";
const ASKED: &str = "location = /ask { internal; proxy_pass http://login:9000/; }";

#[test]
fn nothing_setting_the_header_is_a_finding_that_names_the_place() {
    let checked = run(&[("nginx.conf", &server(GO))], named("X-User"));
    let text = said(&checked);
    holds(
        "bare",
        &text,
        "finding nginx.conf:4 ",
        "nginx.conf line 4 sends requests to web:8000 and nothing sets `X-User`",
    );
    let findings: Vec<_> = checked
        .evidence
        .findings
        .iter()
        .filter(|f| f.rule_id == RULE.id)
        .collect();
    assert_eq!(findings.len(), 1);
    assert_eq!(findings[0].severity, sv_core::Severity::High);
    assert_eq!(findings[0].location.line, 4);
}

#[test]
fn a_header_set_to_what_a_visitor_does_not_choose_is_a_credit() {
    for (name, lines) in [
        (
            "plain words",
            format!("proxy_set_header X-User nobody; {GO}"),
        ),
        ("taken out", format!("proxy_set_header X-User \"\"; {GO}")),
        (
            "set around it",
            format!("proxy_set_header x-user \"\";\nlocation / {{ {GO} }}"),
        ),
        (
            "no header of theirs goes on",
            format!("proxy_pass_request_headers off; {GO}"),
        ),
        (
            "nginx checked the name",
            format!(
                "auth_basic \"x\"; auth_basic_user_file /etc/users; proxy_set_header X-User $remote_user; {GO}"
            ),
        ),
        (
            "the sign-in service's answer",
            format!(
                "{ASKED}\nlocation / {{ auth_request /ask; auth_request_set $who $upstream_http_x_user; \
                 proxy_set_header X-User $who; {GO} }}"
            ),
        ),
    ] {
        holds(name, &answer(&lines), "credit ", "");
    }
}

#[test]
fn a_header_set_from_what_the_visitor_sent_is_a_finding() {
    for value in [
        "$http_x_user",
        "${http_x_user}",
        "\"u-$http_x_user\"",
        "$arg_user",
        "$cookie_user",
        "$args",
    ] {
        let text = answer(&format!("proxy_set_header X-User {value}; {GO}"));
        holds(
            value,
            &text,
            "finding nginx.conf:4 ",
            "which the visitor writes",
        );
    }
    // Through one variable and then another.
    let text = answer(&format!(
        "set $a $http_x_user; set $b $a; proxy_set_header X-User $b; {GO}"
    ));
    holds("set twice over", &text, "finding ", "from `$b`");
}

/// Made to look right (ADR-169): the header is set, and a visitor's own still reaches the app.
#[test]
fn a_header_that_is_set_and_still_reaches_the_app_is_never_a_credit() {
    let text = answer(&format!(
        "location / {{ proxy_set_header X-User \"\"; {GO} }}\nlocation /api {{ {GO} }}"
    ));
    holds(
        "another way in",
        &text,
        "finding nginx.conf:5 ",
        "though nginx.conf line 4 sets it for requests sent to the same place",
    );

    let text = answer(&format!(
        "proxy_set_header X-User \"\";\nlocation / {{\nproxy_set_header Host $host;\n{GO}\n}}"
    ));
    holds(
        "dropped by a header of the block's own",
        &text,
        "finding nginx.conf:7 ",
        "nginx.conf line 4 does, and nginx drops it here because nginx.conf line 6",
    );

    let text = answer(&format!("proxy_set_header X-User $remote_user; {GO}"));
    holds(
        "a name nothing checked",
        &text,
        "finding ",
        "`$remote_user`",
    );

    let text = answer(&format!(
        "auth_basic \"x\"; auth_basic_user_file /etc/users;\nlocation / {{ auth_basic off; proxy_set_header X-User $remote_user; {GO} }}"
    ));
    holds("the check turned off", &text, "finding ", "`$remote_user`");

    let text = answer(&format!(
        "satisfy any; allow 10.0.0.0/8; auth_basic \"x\"; auth_basic_user_file /etc/users; proxy_set_header X-User $remote_user; {GO}"
    ));
    holds("let in without it", &text, "unsure ", "`satisfy any`");

    let text = answer(&format!(
        "proxy_set_header X-User nobody; proxy_set_header X-User $http_x_user; {GO}"
    ));
    holds("set twice", &text, "finding ", "`$http_x_user`");

    let text = answer(&format!(
        "proxy_set_header X-User \"\";\nif ($request_method = POST) {{ {GO} }}\nlocation /x {{ proxy_set_header A b; {GO} }}"
    ));
    holds(
        "inside an `if` it holds, and in the other block it does not",
        &text,
        "finding nginx.conf:6 ",
        "",
    );

    let on = "events {}\nhttp {\nunderscores_in_headers on;\nserver { proxy_set_header X-User nobody; proxy_pass http://web:8000; }\n}\n";
    holds(
        "the same name with an underscore",
        &said(&run(&[("nginx.conf", on)], named("X-User"))),
        "unsure ",
        "`X_User`",
    );
}

#[test]
fn what_the_folder_does_not_show_is_not_assessed() {
    for (name, lines, has) in [
        (
            "an include beside it",
            format!("include extra.conf; {GO}"),
            "includes `extra.conf`",
        ),
        (
            "an include that could hold another way in",
            format!("include extra.conf; location / {{ proxy_set_header X-User x; {GO} }}"),
            "or send requests to the app too",
        ),
        (
            "nginx's own file of headers",
            format!("include proxy_params; {GO}"),
            "sets headers of its own",
        ),
        (
            "a variable of unknown make",
            format!("proxy_set_header X-User $jwt_claim_sub; {GO}"),
            "`$jwt_claim_sub`",
        ),
        (
            "a module that can change it",
            format!("more_clear_input_headers X-User; {GO}"),
            "`more_clear_input_headers`",
        ),
        (
            "another protocol",
            "fastcgi_pass web:9000;".to_owned(),
            "`fastcgi_pass`",
        ),
        (
            "nothing sent on",
            "return 404;".to_owned(),
            "no place that cv can tell",
        ),
        (
            "another way of checking a name",
            format!("auth_request /ask; proxy_set_header X-User $remote_user; {GO}"),
            "(`auth_request`) checks that name",
        ),
        (
            "one that names itself",
            format!("set $a $a; proxy_set_header X-User $a; {GO}"),
            "`$a`",
        ),
    ] {
        holds(name, &answer(&lines), "unsure ", has);
    }
    let map = "events {}\nhttp {\nmap $http_x_user $who { default x; }\nserver { proxy_set_header X-User $who; proxy_pass http://web:8000; }\n}\n";
    holds(
        "a map",
        &said(&run(&[("nginx.conf", map)], named("X-User"))),
        "unsure ",
        "`$who`",
    );
    // A part of a configuration: what is around it could set the header, until a header here drops that.
    let part = "server { proxy_pass http://web:8000; }\n";
    holds(
        "a part",
        &said(&run(&[("nginx.conf", part)], named("X-User"))),
        "unsure ",
        "has no `http` block",
    );
    let part = "server { proxy_set_header Host $host; proxy_pass http://web:8000; }\n";
    holds(
        "a part with a header",
        &said(&run(&[("nginx.conf", part)], named("X-User"))),
        "finding ",
        "",
    );
}

#[test]
fn a_file_the_folder_holds_is_read_where_it_is_included() {
    let files = [
        (
            "nginx.conf",
            "events {}\nhttp { include /etc/nginx/conf.d/*.conf; }\n",
        ),
        (
            "conf.d/site.conf",
            "server {\nlocation / { proxy_pass http://web:8000; }\n}\n",
        ),
    ];
    holds(
        "included",
        &said(&run(&files, named("X-User"))),
        "finding conf.d/site.conf:2 ",
        "",
    );
}

#[test]
fn another_program_behind_the_same_proxy_is_not_the_app() {
    let app = format!("location / {{ proxy_set_header X-User x; {GO} }}");
    // Run from an image, beside the app: not asked.
    let text = answer(&format!(
        "{app}\nlocation /docs {{ proxy_pass http://docs:80; }}"
    ));
    holds("another service", &text, "credit nginx.conf:4 ", "x");
    // Named in no file: it may be the app under another name.
    let text = answer(&format!(
        "{app}\nlocation /else {{ proxy_pass http://10.0.0.9; }}"
    ));
    holds(
        "an address",
        &text,
        "unsure ",
        "cannot tell whether that is the app",
    );
    // What signs people in, by being asked, and by its name.
    let text = answer(&format!(
        "{ASKED}\nlocation /login {{ proxy_pass http://login:9000; }}\nlocation / {{ auth_request /ask; proxy_set_header X-User x; {GO} }}"
    ));
    holds("asked", &text, "credit ", "");
    let text = answer(&format!(
        "{app}\nlocation /oauth2/ {{ proxy_pass http://oauth2-proxy:4180; }}"
    ));
    holds("by name", &text, "credit ", "");
    // An `upstream` block's servers, and a variable set to plain words, stand for what they name.
    let upstream = "events {}\nhttp {\nupstream app { server web:8000; }\nserver {\nset $to web; set $tour docs;\nlocation / { proxy_pass http://app; }\nlocation /b { proxy_set_header X-User x; proxy_pass http://$to:8000; }\n}\n}\n";
    holds(
        "the same place by three names",
        &said(&run(&[("nginx.conf", upstream)], named("X-User"))),
        "finding nginx.conf:6 ",
        "sends requests to web:8000",
    );
}

#[test]
fn a_header_named_by_another_company_s_proxy_may_be_meant_to_go_on() {
    let conf = server(GO);
    let text = said(&run(
        &[("nginx.conf", &conf)],
        named("Cf-Access-Authenticated-User-Email"),
    ));
    holds(
        "passed on",
        &text,
        "unsure ",
        "only if Cloudflare Access is in front of nginx",
    );
    let text = answer(&format!(
        "proxy_set_header X-User $http_x_goog_authenticated_user_email; {GO}"
    ));
    holds(
        "taken from one",
        &text,
        "unsure ",
        "Google's Identity-Aware Proxy",
    );
}

#[test]
fn with_no_header_named_nothing_is_asked() {
    let conf = server(GO);
    let checked = run(&[("nginx.conf", &conf)], Declared::default());
    assert!(
        checked.read.iter().any(|(_, f)| f == "nginx.conf"),
        "{:?}",
        checked.read
    );
    assert!(rows(&checked).is_empty());
    assert!(
        rows(&run(&[], named("X-User"))).is_empty(),
        "no proxy's file, no line"
    );
}

/// Files made to take long: ones that include each other, and many blocks of many lines.
#[test]
fn a_folder_made_to_take_long_does_not() {
    let start = std::time::Instant::now();
    let names: Vec<String> = (0..12).map(|i| format!("conf.d/n{i}.conf")).collect();
    let text = "server { include *.conf; proxy_pass http://web:1; }\n";
    let files: Vec<(&str, &str)> = names.iter().map(|n| (n.as_str(), text)).collect();
    let checked = run(&files, named("X-User"));
    // The setup: they were read, and read as nginx's.
    assert!(
        checked
            .read
            .iter()
            .filter(|(_, f)| f.ends_with(".conf"))
            .count()
            >= 12,
        "{:?}",
        checked.read
    );

    let vars: String = (0..200)
        .map(|i| format!("set $v{i} $v{}$v{}; ", i + 1, i + 2))
        .collect();
    let many: String = (0..2_000)
        .map(|i| {
            format!(
                "location /{i} {{ proxy_set_header X-User $v0; proxy_pass http://web:8000; }}\n"
            )
        })
        .collect();
    let conf = server(&format!("{vars}\n{many}"));
    holds(
        "many",
        &said(&run(&[("nginx.conf", &conf)], named("X-User"))),
        "unsure ",
        "1999 more",
    );
    assert!(start.elapsed().as_secs() < 20, "{:?}", start.elapsed());
}

/// Answers that rest on one guard each, found by breaking it and seeing nothing fail.
#[test]
fn what_is_known_of_a_place_is_no_more_than_the_files_say() {
    // Two addresses no file explains. The one that is sent the header elsewhere takes sign-in from it.
    let text = answer(
        "location / { proxy_set_header X-User x; proxy_pass http://10.0.0.9; }\n\
         location /b { proxy_set_header X-User x; proxy_pass http://10.0.0.8; }\n\
         location /c { proxy_pass http://10.0.0.9; }",
    );
    holds(
        "the same address",
        &text,
        "finding nginx.conf:6 ",
        "though nginx.conf line 4 sets it",
    );

    // Nothing built here is sent anything, so the service run from an image may be the app.
    let text = answer("proxy_pass http://docs:80;");
    holds(
        "an image",
        &text,
        "unsure ",
        "cannot tell whether that is the app",
    );

    let part = "server { proxy_set_header X-User $remote_user; proxy_pass http://web:8000; }\n";
    let text = said(&run(&[("nginx.conf", part)], named("X-User")));
    holds(
        "checked around it, perhaps",
        &text,
        "unsure ",
        "has no `http` block",
    );

    let geo = "events {}\nhttp {\ngeo $who { default x; }\nserver { proxy_set_header X-User $who; proxy_pass http://web:8000; }\n}\n";
    let text = said(&run(&[("nginx.conf", geo)], named("X-User")));
    holds("by address", &text, "unsure ", "`$who`");

    let text = answer(&format!(
        "proxy_set_header X-User $upstream_http_x_user; {GO}"
    ));
    holds(
        "an answer nobody asked for",
        &text,
        "unsure ",
        "`$upstream_http_x_user`",
    );
}
