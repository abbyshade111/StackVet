//! What Traefik's routes do with the header an app takes sign-in from (backlog 1060; ADR-157, Later, 30 December 2026).
//! The answers here agree with the real Traefik 3.8.3, sent a forged header on each route of random files and labels
//! like these, those of a container that names no route among them.

use crate::passed_on_nginx_tests::{holds, named, rows, run, said};

const START: &str =
    "entryPoints:\n  web:\n    address: \":80\"\nproviders:\n  file:\n    directory: /etc/routes\n";
const ASK: &str =
    "forwardAuth: {address: \"http://login:9000/check\", authResponseHeaders: [X-User]}";

/// A file of routes: `web` leads to the app through these middlewares, which are written as `name: {...}` lines.
fn routes(through: &str, middlewares: &str) -> String {
    let written: String = middlewares.lines().map(|l| format!("    {l}\n")).collect();
    let written = if written.is_empty() {
        written
    } else {
        format!("  middlewares:\n{written}")
    };
    format!(
        "http:\n  routers:\n    app:\n      rule: Host(`a.test`)\n      service: app\n      middlewares: [{through}]\n  \
         services:\n    app:\n      loadBalancer: {{servers: [{{url: \"http://web:8000\"}}]}}\n{written}"
    )
}

fn with(start: &str, routes: &str) -> String {
    let files = [("traefik.yml", start), ("routes/app.yml", routes)];
    said(&run(&files, named("X-User")))
}

fn answer(through: &str, middlewares: &str) -> String {
    with(START, &routes(through, middlewares))
}

/// A compose file: Traefik reading labels, with these flags, and the app `web`, with these labels.
fn compose(flags: &str, labels: &str) -> String {
    let flags: String = flags
        .split_whitespace()
        .map(|f| format!("      - {f}\n"))
        .collect();
    let labels: String = labels.lines().map(|l| format!("      - {l}\n")).collect();
    let labels = if labels.is_empty() {
        labels
    } else {
        format!("    labels:\n{labels}")
    };
    format!(
        "services:\n  edge:\n    image: traefik:v3.8\n    command:\n      - --providers.docker=true\n      - \
         --entrypoints.web.address=:80\n{flags}  web:\n    build: .\n{labels}"
    )
}

fn labelled(flags: &str, labels: &str) -> String {
    let compose = compose(flags, labels);
    said(&run(&[("compose.yaml", &compose)], named("X-User")))
}

const RULE: &str = "traefik.http.routers.app.rule=Host(`a.test`)\n";
const SIGN_IN: &str = "traefik.http.middlewares.who.forwardauth.address=http://login:9000\n\
                       traefik.http.middlewares.who.forwardauth.authresponseheaders=X-Email, X-User\n";
const THROUGH: &str = "traefik.http.routers.app.middlewares=who\n";

#[test]
fn a_route_with_nothing_setting_the_header_is_a_finding_that_names_it() {
    holds(
        "in a file",
        &answer("", ""),
        "finding routes/app.yml:4 ",
        "routes/app.yml line 4 sends requests to compose service `web` and nothing sets `X-User`",
    );
    holds(
        "in labels",
        &labelled("", RULE),
        "finding compose.yaml:10 ",
        "compose.yaml line 10 sends requests to compose service `web` and nothing sets `X-User`",
    );
}

/// The heart of it: a sign-in stands in front, and the list of what it answers leaves the header out.
#[test]
fn a_sign_in_that_does_not_name_the_header_passes_on_a_visitors_own() {
    for list in [
        "",
        ", authResponseHeaders: []",
        ", authResponseHeaders: [X-User-Id, X_User, Remote-User]",
        ", authResponseHeadersRegex: \"^X-User-Id$\"",
        ", authResponseHeadersRegex: \"^x-user$\"",
        ", authRequestHeaders: [X-User]",
        ", addAuthCookiesToResponse: [X-User]",
    ] {
        let who = format!("who: {{forwardAuth: {{address: \"http://login:9000\"{list}}}}}");
        holds(
            list,
            &answer("who", &who),
            "finding ",
            "nothing sets `X-User`",
        );
    }
}

#[test]
fn a_header_the_sign_in_answers_or_that_is_set_or_taken_out_is_a_credit() {
    for (name, middleware) in [
        ("named", ASK),
        (
            "in other letters",
            "forwardAuth: {address: \"http://login:9000\", authResponseHeaders: [x-user]}",
        ),
        (
            "by a pattern",
            "forwardAuth: {address: \"http://login:9000\", authResponseHeadersRegex: \"^X-\"}",
        ),
        (
            "by every header",
            "forwardAuth: {address: \"http://login:9000\", authResponseHeadersRegex: \".*\"}",
        ),
        ("set", "headers: {customRequestHeaders: {X-User: nobody}}"),
        (
            "taken out",
            "headers: {customRequestHeaders: {x-user: \"\"}}",
        ),
        (
            "by the browser's own sign-in",
            "basicAuth: {users: [\"a:$2y$05$abc\"], headerField: X-User}",
        ),
    ] {
        holds(
            name,
            &answer("who", &format!("who: {{{middleware}}}")),
            "credit ",
            "",
        );
    }
    holds(
        "labels",
        &labelled("", &format!("{RULE}{SIGN_IN}{THROUGH}")),
        "credit compose.yaml:12 ",
        "what http://login:9000 answers",
    );
}

/// The credit says what it leaves open: Traefik passes on `X_User` too, unless an entry point is told not to.
#[test]
fn a_credit_says_whether_a_name_that_reads_alike_still_passes() {
    let who = format!("who: {{{ASK}}}");
    let open = answer("who", &who);
    holds(
        "open",
        &open,
        "credit ",
        "a visitor's `X_User` still passes",
    );
    let told = START.replace(
        "address: \":80\"\n",
        "address: \":80\"\n    http: {aliasHeadersStrategy: delete}\n",
    );
    let shut = with(&told, &routes("who", &who));
    holds("shut", &shut, "credit ", "answers");
    assert!(!shut.contains("X_User"), "{shut}");
}

/// Made to look right: the sign-in is written and named, and a request still gets past it.
#[test]
fn a_sign_in_that_stands_beside_the_route_is_no_credit() {
    let who = format!("who: {{{ASK}}}");
    holds("written and not used", &answer("", &who), "finding ", "");
    // A second route to the same app without it.
    let two = routes("who", &who).replace(
        "  services:\n",
        "    side:\n      rule: PathPrefix(`/api`)\n      service: app\n  services:\n",
    );
    holds(
        "a second route",
        &with(START, &two),
        "finding routes/app.yml:8 ",
        "though routes/app.yml line",
    );
    // A response header of the same name says nothing of a request.
    let back = "who: {headers: {customResponseHeaders: {X-User: nobody}}}";
    holds("on the way back", &answer("who", back), "finding ", "");
    // One entry point of two.
    let start = START.replace(
        "providers:",
        "    http: {middlewares: [who@file]}\n  alt:\n    address: \":81\"\nproviders:",
    );
    holds(
        "one entry point of two",
        &with(&start, &routes("", &who)),
        "finding ",
        "",
    );
}

/// Traefik gives a container that names no route one of its own, so an app behind a route in a file has two.
#[test]
fn a_container_traefik_serves_unasked_takes_the_credit_away() {
    let file = routes("who", &format!("who: {{{ASK}}}"));
    let of = |flags: &str, labels: &str| {
        let compose = compose(
            &format!("--providers.file.directory=/routes {flags}"),
            labels,
        );
        let files = [
            ("compose.yaml", compose.as_str()),
            ("routes/app.yml", &file),
        ];
        said(&run(&files, named("X-User")))
    };
    holds(
        "by default",
        &of("", ""),
        "unsure ",
        "unless `exposedByDefault` is off",
    );
    holds(
        "off for all",
        &of("--providers.docker.exposedbydefault=false", ""),
        "credit ",
        "",
    );
    holds("off for it", &of("", "traefik.enable=false"), "credit ", "");
    holds(
        "turned on for it",
        &of(
            "--providers.docker.exposedbydefault=false",
            "traefik.enable=true",
        ),
        "finding ",
        "its labels turn Traefik on and name no route",
    );
    let everywhere = "--entrypoints.web.http.middlewares=who@file";
    holds(
        "through an entry point's own",
        &of(everywhere, ""),
        "credit ",
        "",
    );
}

/// Labels Traefik is told to pass over give it no route, and no middleware either.
#[test]
fn labels_of_a_container_traefik_leaves_alone_are_not_read() {
    let labels = format!("{RULE}{SIGN_IN}{THROUGH}");
    let off = "--providers.docker.exposedbydefault=false";
    holds(
        "not turned on",
        &labelled(off, &labels),
        "unsure ",
        "it holds no place",
    );
    let on = format!("{labels}traefik.enable=true\n");
    holds("turned on", &labelled(off, &on), "credit ", "");
}

#[test]
fn an_entry_points_own_middlewares_stand_in_front_of_every_route() {
    let who = format!("who: {{{ASK}}}");
    let start = START.replace(
        "providers:",
        "    http: {middlewares: [who@file]}\nproviders:",
    );
    holds("all", &with(&start, &routes("", &who)), "credit ", "");
    // A route on another entry point goes round it.
    let other =
        routes("", &who).replace("service: app\n", "service: app\n      entryPoints: [alt]\n");
    holds("another", &with(&start, &other), "finding ", "");
    let marked = start.replace(
        "providers:",
        "  alt:\n    address: \":81\"\n    asDefault: true\nproviders:",
    );
    holds(
        "one marked for routes that name none",
        &with(&marked, &routes("", &who)),
        "finding ",
        "",
    );
}

#[test]
fn a_chain_is_followed_and_the_last_that_speaks_of_the_header_decides() {
    let chain = format!(
        "all: {{chain: {{middlewares: [zip, who]}}}}\nwho: {{{ASK}}}\nzip: {{compress: {{}}}}"
    );
    holds("a chain", &answer("all", &chain), "credit ", "");
    let round = "all: {chain: {middlewares: [all]}}";
    holds(
        "one that names itself",
        &answer("all", round),
        "unsure ",
        "named too deep",
    );
    let odd = format!("who: {{{ASK}}}\nodd: {{plugin: {{rewrite: {{a: b}}}}}}");
    holds(
        "a plugin after it",
        &answer("who, odd", &odd),
        "unsure ",
        "a plugin in its way (`odd`)",
    );
    holds(
        "a plugin before it",
        &answer("odd, who", &odd),
        "credit ",
        "",
    );
}

#[test]
fn what_cannot_be_read_is_not_assessed() {
    for (name, middlewares, why) in [
        ("held by nothing here", "", "`who`, which no file here"),
        (
            "a pattern",
            "who: {forwardAuth: {address: \"http://a\", authResponseHeadersRegex: \"^X-(User|Id)$\"}}",
            "a pattern cv does not work out",
        ),
        (
            "a name in other letters",
            "who: {basicAuth: {users: [\"a:$apr1$b\"], headerField: x-user}}",
            "keep a visitor's own `X-User`",
        ),
        (
            "a template",
            "who: {forwardAuth: {address: \"http://a\", authResponseHeaders: [\"{{ env `H` }}\"]}}",
            "filled in",
        ),
        (
            "a variable",
            "who: {forwardAuth: {address: \"http://a\", authResponseHeaders: [\"${HEADER}\"]}}",
            "filled in",
        ),
    ] {
        holds(name, &answer("who", middlewares), "unsure ", why);
    }
    holds(
        "another provider",
        &answer("who@consul", &format!("who: {{{ASK}}}")),
        "unsure ",
        "`who@consul`",
    );
}

/// Where a folder shows only the routes, an entry point it does not show may set the header, or more routes pass it on.
#[test]
fn routes_with_nothing_that_starts_traefik_are_not_assessed() {
    let who = format!("who: {{{ASK}}}");
    for (through, why) in [
        ("", "no file here says how Traefik is started"),
        ("who", "no file here says what else Traefik reads"),
    ] {
        let text = routes(through, &who);
        holds(
            through,
            &said(&run(&[("routes/app.yml", &text)], named("X-User"))),
            "unsure ",
            why,
        );
    }
    // One that takes routes from somewhere else too.
    let more = format!("{START}  redis:\n    endpoints: [\"r:6379\"]\n");
    holds(
        "another place",
        &with(&more, &routes("who", &who)),
        "unsure ",
        "`redis`",
    );
    let gone = START.replace("/etc/routes", "/etc/others");
    holds(
        "a folder that is not here",
        &with(&gone, &routes("who", &who)),
        "unsure ",
        "does not hold",
    );
}

#[test]
fn a_route_written_as_a_kubernetes_object_is_named_and_not_assessed() {
    let object = "apiVersion: traefik.io/v1alpha1\nkind: IngressRoute\nmetadata:\n  name: shop\nspec:\n  routes: []\n";
    let said = said(&run(&[("k8s/route.yaml", object)], named("X-User")));
    holds(
        "an object",
        &said,
        "unsure ",
        "IngressRoute `shop` in k8s/route.yaml is a route",
    );
}

/// What the app is, among all that Traefik sends to.
#[test]
fn another_program_behind_the_same_traefik_is_not_asked() {
    let who = format!("who: {{{ASK}}}");
    let more = |route: &str, service: &str| {
        routes("who", &who).replace(
            "  services:\n",
            &format!("    more:\n      rule: x\n{route}  services:\n{service}"),
        )
    };
    let docs = "    docs:\n      loadBalancer: {servers: [{url: \"http://docs:80\"}]}\n";
    holds(
        "from an image",
        &with(START, &more("      service: docs\n", docs)),
        "credit ",
        "",
    );
    holds(
        "the dashboard",
        &with(START, &more("      service: api@internal\n", "")),
        "credit ",
        "",
    );
    let login = "    login:\n      loadBalancer: {servers: [{url: \"http://login:9000\"}]}\n";
    holds(
        "what signs people in",
        &with(START, &more("      service: login\n", login)),
        "credit ",
        "",
    );
    let away = "    away:\n      loadBalancer: {servers: [{url: \"http://10.0.0.9:80\"}]}\n";
    holds(
        "somewhere unknown",
        &with(START, &more("      service: away\n", away)),
        "unsure ",
        "10.0.0.9:80",
    );
    // A route that shares its requests out leads to each of the two.
    let both =
        format!("    both:\n      weighted: {{services: [{{name: app}}, {{name: docs}}]}}\n{docs}");
    holds(
        "shared out",
        &with(START, &more("      service: both\n", &both)),
        "finding ",
        "",
    );
}

#[test]
fn a_tcp_route_to_the_app_takes_the_credit_away() {
    let tcp = "tcp:\n  routers:\n    raw:\n      rule: HostSNI(`*`)\n      service: raw\n  services:\n    raw:\n      \
               loadBalancer: {servers: [{address: \"web:8443\"}]}\n";
    let text = format!("{}{tcp}", routes("who", &format!("who: {{{ASK}}}")));
    holds("raw", &with(START, &text), "unsure ", "it is a TCP route");
    holds(
        "a database",
        &with(START, &text.replace("web:8443", "docs:5432")),
        "credit ",
        "",
    );
    holds(
        "somewhere unknown",
        &with(START, &text.replace("web:8443", "10.0.0.5:5432")),
        "credit ",
        "",
    );
}

/// Compose reads `compose.override.yaml` over `compose.yaml`, and another tool may read one of the two alone.
#[test]
fn one_route_in_two_compose_files_that_differ_is_not_assessed() {
    let base = compose("", &format!("{RULE}{SIGN_IN}"));
    let over = "services:\n  web:\n    labels:\n      - traefik.http.routers.app.middlewares=who\n";
    let files = [
        ("compose.yaml", base.as_str()),
        ("compose.override.yaml", over),
    ];
    holds(
        "two files",
        &said(&run(&files, named("X-User"))),
        "unsure ",
        "gives the same route other middlewares",
    );
}

/// Labels that may be more than is written: from a file, from another service, or behind an alias.
#[test]
fn labels_that_may_be_more_take_the_credit_away() {
    let base = compose("", &format!("{RULE}{SIGN_IN}{THROUGH}"));
    holds(
        "as it is",
        &said(&run(&[("compose.yaml", &base)], named("X-User"))),
        "credit ",
        "",
    );
    for (more, why) in [
        ("    label_file: ./labels\n", "`label_file`"),
        ("    extends: {service: base}\n", "`extends`"),
    ] {
        let text = base.replace("    build: .\n", &format!("    build: .\n{more}"));
        holds(
            more,
            &said(&run(&[("compose.yaml", &text)], named("X-User"))),
            "unsure ",
            why,
        );
    }
    let text = format!(
        "x-more: &more\n  traefik.enable: \"true\"\n{base}  api:\n    build: .\n    labels: *more\n"
    );
    holds(
        "an alias",
        &said(&run(&[("compose.yaml", &text)], named("X-User"))),
        "unsure ",
        "an alias",
    );
}

/// Headers Traefik writes itself, and those another company's proxy is known to write.
#[test]
fn a_header_that_something_else_writes_is_not_a_finding() {
    let ask = |header: &str| {
        let files = [("traefik.yml", START), ("routes/app.yml", &routes("", ""))];
        said(&run(&files, named(header)))
    };
    holds(
        "Traefik's",
        &ask("X-Real-IP"),
        "unsure ",
        "Traefik can write itself",
    );
    holds(
        "another's",
        &ask("Tailscale-User-Login"),
        "unsure ",
        "Tailscale Serve is in front of Traefik",
    );
    holds(
        "a name like Traefik's",
        &ask("X-Forwarded-User"),
        "finding ",
        "",
    );
}

/// Nothing is asked of Traefik where the app's own file names no header.
#[test]
fn nothing_is_said_where_no_header_is_named() {
    let files = [("traefik.yml", START), ("routes/app.yml", &routes("", ""))];
    assert!(rows(&run(&files, crate::Declared::default())).is_empty());
}

/// One name written twice: Traefik keeps one of the two, and which is not in the files.
#[test]
fn a_middleware_written_twice_and_not_alike_is_not_assessed() {
    let good = format!("who: {{{ASK}}}");
    let bad = "who: {forwardAuth: {address: \"http://login:9000\"}}";
    let of = |own: &str, other: &str| {
        let other = format!("http:\n  middlewares:\n    {other}\n");
        let own = routes("who", own);
        let files = [
            ("traefik.yml", START),
            ("routes/app.yml", own.as_str()),
            ("routes/b.yml", &other),
        ];
        said(&run(&files, named("X-User")))
    };
    let why = "written more than once here, and not alike";
    holds("the other lacks it", &of(&good, bad), "unsure ", why);
    holds("its own lacks it", &of(bad, &good), "unsure ", why);
    holds("alike", &of(&good, &good), "credit ", "");
    // Another compose file is another set-up, and its middleware of the same name is not this one.
    let one = compose("", &format!("{RULE}{SIGN_IN}{THROUGH}"));
    let two = "services:\n  docs:\n    image: ghcr.io/acme/docs:1\n    labels:\n      - \
               traefik.http.middlewares.who.forwardauth.address=http://a\n";
    let files = [("compose.yaml", one.as_str()), ("other/compose.yaml", two)];
    holds(
        "another compose file",
        &said(&run(&files, named("X-User"))),
        "credit ",
        "",
    );
}

#[test]
fn settings_that_may_not_be_what_runs_make_no_finding() {
    // A template that decides which of its lines are there.
    let file = "http:\n  middlewares:\n    who:\n      forwardAuth:\n        address: \"http://a\"\n# {{ if true }}\n        \
                authResponseHeaders: [X-Email]\n# {{ end }}\n";
    let compose_file = compose(
        "--providers.file.directory=/routes",
        &format!("{RULE}traefik.http.routers.app.middlewares=who@file\n"),
    );
    let files = [
        ("compose.yaml", compose_file.as_str()),
        ("routes/app.yml", file),
    ];
    let checked = run(&files, named("X-User"));
    holds("a template", &said(&checked), "unsure ", "is a template");
    // Flags that a settings file mounted beside them would undo.
    let text = compose("", RULE).replace(
        "    image: traefik:v3.8\n",
        "    image: traefik:v3.8\n    volumes: [\"./edge:/etc/traefik\"]\n",
    );
    let checked = run(&[("compose.yaml", &text)], named("X-User"));
    holds(
        "flags",
        &said(&checked),
        "unsure ",
        "can hold a settings file",
    );
}

#[test]
fn a_services_own_middlewares_stand_in_front_of_it() {
    let text = routes("", &format!("who: {{{ASK}}}")).replace(
        "    app:\n      loadBalancer:",
        "    app:\n      middlewares: [who]\n      loadBalancer:",
    );
    assert!(text.contains("middlewares: [who]"), "{text}");
    holds("a service's", &with(START, &text), "credit ", "");
}

#[test]
fn a_route_that_comes_after_another_is_not_assessed() {
    let text = routes("", "").replace("service: app\n", "service: app\n      parentRefs: [top]\n");
    holds("after", &with(START, &text), "unsure ", "`parentRefs`");
}

/// Two entry points: what one is told says nothing of the other, and one marked for it alone serves a route naming none.
#[test]
fn each_entry_point_is_asked_for_itself() {
    let who = format!("who: {{{ASK}}}");
    let start = START.replace(
        "providers:",
        "    http: {aliasHeadersStrategy: delete}\n  alt:\n    address: \":81\"\nproviders:",
    );
    holds(
        "the name alike",
        &with(&start, &routes("who", &who)),
        "credit ",
        "a visitor's `X_User` still passes",
    );
    let marked = START.replace(
        "providers:",
        "  alt:\n    address: \":81\"\n    asDefault: true\n    http: {middlewares: [who@file]}\nproviders:",
    );
    holds("marked", &with(&marked, &routes("", &who)), "credit ", "");
}

/// A sign-in given to one route of another program, and not to a second, does not make that program the app.
#[test]
fn one_middleware_on_many_routes_does_not_say_what_the_app_is() {
    let who = format!("who: {{{ASK}}}");
    let text = routes("who", &who).replace(
        "  services:\n",
        "    docs:\n      rule: x\n      service: docs\n      middlewares: [who]\n    open:\n      rule: y\n      service: \
         docs\n  services:\n    docs:\n      loadBalancer: {servers: [{url: \"http://docs:80\"}]}\n",
    );
    holds("docs", &with(START, &text), "credit ", "");
}

/// A finding in a file of routes is of that kind, though a compose file was read first.
#[test]
fn a_finding_names_the_kind_of_file_it_is_in() {
    let file = compose(
        "--providers.file.directory=/routes",
        &format!("{RULE}{SIGN_IN}{THROUGH}"),
    );
    let files = [
        ("compose.yaml", file.as_str()),
        ("routes/app.yml", &routes("", "")),
    ];
    let checked = run(&files, named("X-User"));
    let row = rows(&checked)[0];
    let crate::outcome::Outcome::Joined { at, .. } = &row.outcome else {
        panic!("{row:?}");
    };
    assert_eq!(row.unit_at.layer, crate::unit::Layer::Compose);
    assert_eq!(at.file, "routes/app.yml");
    assert_eq!(at.layer, crate::unit::Layer::Traefik);
}

/// Thirty that each name all thirty would be followed for hours: they are followed so far and no further.
#[test]
fn names_that_go_round_in_a_crowd_end() {
    let all: Vec<String> = (0..30).map(|n| format!("m{n}")).collect();
    let crowd: String = all
        .iter()
        .map(|name| format!("{name}: {{chain: {{middlewares: [{}]}}}}\n", all.join(", ")))
        .collect();
    let started = std::time::Instant::now();
    holds("middlewares", &answer("m0", &crowd), "unsure ", "to follow");
    let names: Vec<String> = all.iter().map(|name| format!("{{name: {name}}}")).collect();
    let crowd: String = all
        .iter()
        .map(|name| {
            format!(
                "    {name}:\n      weighted: {{services: [{}]}}\n",
                names.join(", ")
            )
        })
        .collect();
    let text = routes("", "").replace("service: app\n", "service: m0\n") + &crowd;
    assert!(text.contains("service: m0"), "{text}");
    holds("services", &with(START, &text), "unsure ", "the service `m");
    assert!(started.elapsed().as_secs() < 60, "{:?}", started.elapsed());
}

/// The app built here has no route, and a program run from an image has one with the header set and one without.
#[test]
fn a_program_run_from_an_image_is_not_taken_for_an_app_with_no_route() {
    let text = routes("who", &format!("who: {{{ASK}}}"))
        .replace("web:8000", "docs:80")
        .replace(
            "  services:\n",
            "    open:\n      rule: y\n      service: app\n  services:\n",
        );
    let why = "the one built here has no route";
    holds("docs", &with(START, &text), "unsure ", why);
    // With none built here, what is given the header is the nearest there is to the app.
    let none = "services:\n  docs:\n    image: ghcr.io/acme/docs:1\n";
    let files = [
        ("compose.yaml", none),
        ("traefik.yml", START),
        ("routes/app.yml", &text),
    ];
    let said = said(&run(&files, named("X-User")));
    holds("none built", &said, "finding ", "docs:80");
}
