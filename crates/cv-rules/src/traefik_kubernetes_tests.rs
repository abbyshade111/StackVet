//! Traefik's routes written as Kubernetes objects (backlog 1067; ADR-157, Later, 31 December 2026). The answers agree with
//! the real Traefik 3.8.3, reading random objects like these from a stand-in for a cluster and sent a forged header on
//! each route.

use crate::outcome::Outcome;
use crate::passed_on_nginx_tests::{holds, named, rows, run, said};
use crate::traefik_kubernetes::{is_named, same_service, service};

/// A Traefik in Kubernetes with these flags beside the two that have it read its objects there.
fn traefik(flags: &[&str]) -> String {
    let more: String = flags
        .iter()
        .map(|f| format!("            - {f}\n"))
        .collect();
    format!(
        "apiVersion: apps/v1\nkind: Deployment\nmetadata:\n  name: traefik\nspec:\n  template:\n    spec:\n      \
         containers:\n        - name: traefik\n          image: traefik:v3.8\n          args:\n            - \
         --entrypoints.web.address=:80\n            - --providers.kubernetescrd\n{more}"
    )
}

/// The app, as a deployment and the service in front of it.
const APP: &str = "apiVersion: v1\nkind: Service\nmetadata:\n  name: web\n  namespace: shop\nspec:\n  selector: {run: \
                   web}\n  ports: [{port: 80}]\n---\napiVersion: apps/v1\nkind: Deployment\nmetadata:\n  name: web\n  \
                   namespace: shop\nspec:\n  template:\n    metadata:\n      labels: {run: web}\n    spec:\n      \
                   containers:\n        - {name: web, image: \"ghcr.io/acme/shop:1\"}\n";

/// One route to the app in `shop`, through these middlewares.
fn route(middlewares: &str) -> String {
    format!(
        "apiVersion: traefik.io/v1alpha1\nkind: IngressRoute\nmetadata:\n  name: web\n  namespace: shop\nspec:\n  \
         routes:\n    - match: Host(`a.test`)\n      kind: Rule\n      middlewares: [{middlewares}]\n      services: \
         [{{name: web, port: 80}}]\n"
    )
}

fn middleware(space: &str, name: &str, spec: &str) -> String {
    format!(
        "apiVersion: traefik.io/v1alpha1\nkind: Middleware\nmetadata:\n  name: {name}\n  namespace: {space}\nspec: \
         {{{spec}}}\n"
    )
}

const ASK: &str = "forwardAuth: {address: \"http://login.auth.svc.cluster.local:9000\", authResponseHeaders: [X-User]}";
const STRIP: &str = "stripPrefix: {prefixes: [/x]}";

fn with(flags: &[&str], objects: &[String]) -> String {
    let all = objects.join("---\n");
    let files = [
        ("k8s/traefik.yaml", traefik(flags)),
        ("k8s/app.yaml", APP.to_owned()),
        ("k8s/routes.yaml", all),
    ];
    let files: Vec<(&str, &str)> = files.iter().map(|(f, t)| (*f, t.as_str())).collect();
    // A compose file is another way to run the same app: these are about Kubernetes alone.
    said(&run(
        &[&files[..], &[("compose.yaml", "services: {}\n")]].concat(),
        named("X-User"),
    ))
}

fn answer(objects: &[String]) -> String {
    with(&[], objects)
}

#[test]
fn a_route_with_nothing_that_sets_the_header_is_a_finding() {
    let bare = answer(&[route("")]);
    holds(
        "bare",
        &bare,
        "finding k8s/routes.yaml:8 ",
        "the Kubernetes service `web` in `shop`",
    );
    let other = answer(&[route("{name: strip}"), middleware("shop", "strip", STRIP)]);
    holds(
        "a middleware of another kind",
        &other,
        "finding k8s/routes.yaml:8 ",
        "nothing sets `X-User`",
    );
}

#[test]
fn a_route_through_a_middleware_that_sets_the_header_is_credited() {
    let who = middleware("shop", "who", ASK);
    for (name, middlewares) in [
        ("by its name", "{name: who}"),
        ("by its namespace too", "{name: who, namespace: shop}"),
        ("by its whole id", "{name: shop-who@kubernetescrd}"),
        ("with safe naming", "{name: shop_who@kubernetescrd}"),
    ] {
        let said = answer(&[route(middlewares), who.clone()]);
        holds(
            name,
            &said,
            "credit k8s/routes.yaml:",
            "login.auth.svc.cluster.local:9000 answers",
        );
    }
    let removed = middleware(
        "shop",
        "who",
        "headers: {customRequestHeaders: {X-User: \"\"}}",
    );
    holds(
        "taken out",
        &answer(&[route("{name: who}"), removed]),
        "credit ",
        "taken out",
    );
    let chain = middleware("shop", "all", "chain: {middlewares: [{name: who}]}");
    holds(
        "a chain",
        &answer(&[route("{name: all}"), chain, who]),
        "credit ",
        "",
    );
}

/// Each looks like the sign-in and is not.
#[test]
fn what_only_looks_like_the_sign_in_is_not_credited() {
    let who = middleware("shop", "who", ASK);
    let elsewhere = middleware("base", "who", ASK);
    holds(
        "one of that name in another namespace",
        &answer(&[route("{name: who}"), elsewhere.clone()]),
        "unsure ",
        "`shop/who`, which no file here that cv reads holds",
    );
    let misspelled = ASK.replace("authResponseHeaders", "authresponseheaders");
    holds(
        "a name Kubernetes drops for its letters",
        &answer(&[route("{name: who}"), middleware("shop", "who", &misspelled)]),
        "finding ",
        "nothing sets `X-User`",
    );
    let other = "forwardAuth: {address: \"http://login:9000\", authResponseHeaders: [X-Email]}";
    holds(
        "another header",
        &answer(&[route("{name: who}"), middleware("shop", "who", other)]),
        "finding ",
        "",
    );
    holds(
        "one no route names",
        &answer(&[route(""), who.clone()]),
        "finding ",
        "",
    );
    let second = route("")
        .replace("name: web\n", "name: admin\n")
        .replace("a.test", "b.test");
    holds(
        "one route of two",
        &answer(&[route("{name: who}"), second, who.clone()]),
        "finding k8s/routes.yaml:",
        "sets it for requests sent to the same place",
    );
    // Traefik reads this only of late, and an earlier one says nothing.
    let of_service = route("").replace("port: 80}", "port: 80, middlewares: [{name: who}]}");
    holds(
        "only the service's own",
        &answer(&[of_service, who]),
        "unsure ",
        "an earlier Traefik passes over",
    );
}

#[test]
fn a_route_traefik_may_not_serve_is_no_finding() {
    let strip = middleware("base", "strip", STRIP);
    let across = route("{name: strip, namespace: base}");
    let refused = answer(&[across.clone(), strip.clone()]);
    holds(
        "another namespace",
        &refused,
        "unsure ",
        "the namespace `base`, and Traefik then serves no such route",
    );
    let allow = "--providers.kubernetescrd.allowcrossnamespace=true";
    holds(
        "allowed",
        &with(&[allow], &[across, strip.clone()]),
        "finding ",
        "",
    );
    let whole = route("{name: base-strip@kubernetescrd}");
    holds(
        "by its id",
        &answer(&[whole.clone(), strip.clone()]),
        "unsure ",
        "`base-strip@kubernetescrd`, and Traefik",
    );
    holds(
        "by its id, allowed",
        &with(&[allow], &[whole, strip.clone()]),
        "finding ",
        "",
    );
    let chain = middleware(
        "shop",
        "all",
        "chain: {middlewares: [{name: strip, namespace: base}]}",
    );
    let chained = [route("{name: all}"), chain, strip];
    holds(
        "in a chain",
        &answer(&chained),
        "unsure ",
        "the namespace `base`, and Traefik then",
    );
    holds(
        "in a chain, allowed",
        &with(&[allow], &chained),
        "finding ",
        "",
    );

    let classed = |class: &str| {
        route("").replace(
            "  namespace: shop\n",
            &format!(
                "  namespace: shop\n  annotations: {{kubernetes.io/ingress.class: {class}}}\n"
            ),
        )
    };
    holds(
        "another class",
        &answer(&[classed("inner")]),
        "unsure ",
        "its class (`inner`) is not the one",
    );
    holds(
        "Traefik's own",
        &answer(&[classed("traefik")]),
        "finding ",
        "",
    );
    let inner = "--providers.kubernetescrd.ingressclass=inner";
    holds(
        "the class it reads",
        &with(&[inner], &[classed("inner")]),
        "finding ",
        "",
    );
    holds(
        "no class, and it reads one",
        &with(&[inner], &[route("")]),
        "unsure ",
        "its class is not the one",
    );

    // One Traefik makes no route of.
    for (name, from, to) in [
        (
            "no match",
            "    - match: Host(`a.test`)\n      kind: Rule\n",
            "    - kind: Rule\n",
        ),
        ("a kind it does not know", "kind: Rule\n", "kind: Rules\n"),
    ] {
        let said = answer(&[route("").replace(from, to)]);
        holds(
            name,
            &said,
            "unsure ",
            "it holds no place that cv can tell sends requests to the app",
        );
    }
}

/// An entry point's middlewares are given to every route, but only by the Traefik that serves it.
#[test]
fn an_entry_points_middleware_counts_for_the_traefik_that_serves_the_route() {
    let who = middleware("shop", "who", ASK);
    let given = "--entrypoints.web.http.middlewares=shop-who@kubernetescrd";
    holds(
        "its own",
        &with(&[given], &[route(""), who.clone()]),
        "credit ",
        "",
    );
    let compose = format!(
        "services:\n  edge:\n    image: traefik:v3.8\n    command:\n      - --entrypoints.web.address=:80\n      - \
         {given}\n      - --providers.docker\n"
    );
    let objects = [route(""), who].join("---\n");
    let files = [
        ("compose.yaml", compose.as_str()),
        ("k8s/routes.yaml", objects.as_str()),
        ("k8s/app.yaml", APP),
    ];
    let said = said(&run(&files, named("X-User")));
    holds(
        "another's",
        &said,
        "unsure ",
        "how the Traefik that serves it is started",
    );
}

const PLAIN: &str = "apiVersion: networking.k8s.io/v1\nkind: Ingress\nmetadata:\n  name: web\n  namespace: shop\n  \
                     annotations:\n    kept: \"1\"\nspec:\n  rules:\n    - host: a.test\n      http:\n        paths:\n          \
                     - {path: /, pathType: Prefix, backend: {service: {name: web, port: {number: 80}}}}\n";

fn plain(annotations: &str) -> String {
    PLAIN.replace("    kept: \"1\"\n", annotations)
}

#[test]
fn a_plain_ingress_is_followed_by_its_annotations() {
    let reads = "--providers.kubernetesingress";
    let who = middleware("shop", "who", ASK);
    let through = |named: &str| {
        plain(&format!(
            "    traefik.ingress.kubernetes.io/router.middlewares: {named}\n"
        ))
    };
    holds(
        "bare",
        &with(&[reads], &[PLAIN.to_owned()]),
        "finding k8s/routes.yaml:1 ",
        "service `web` in `shop`",
    );
    let given = through("shop-who@kubernetescrd");
    holds(
        "through the sign-in",
        &with(&[reads], &[given, who.clone()]),
        "credit ",
        "",
    );
    // Without the provider it is of `Ingress`es, which have none.
    let short = through("shop-who");
    holds(
        "without its provider",
        &with(&[reads], &[short, who.clone()]),
        "unsure ",
        "`shop-who`, which no file",
    );
    let asks = "  annotations: {traefik.ingress.kubernetes.io/service.middlewares: shop-who@kubernetescrd}\n";
    let app = APP.replacen(
        "  namespace: shop\n",
        &format!("  namespace: shop\n{asks}"),
        1,
    );
    let objects = [PLAIN.to_owned(), who, app].join("---\n");
    let start = traefik(&[reads]);
    let files = [
        ("compose.yaml", "services: {}\n"),
        ("k8s/traefik.yaml", start.as_str()),
        ("k8s/all.yaml", objects.as_str()),
    ];
    let said = said(&run(&files, named("X-User")));
    holds(
        "only its service's",
        &said,
        "unsure ",
        "an earlier Traefik passes over",
    );
}

/// nginx, and many others, serve an `Ingress` too.
#[test]
fn an_ingress_of_another_program_is_not_traefiks() {
    let class =
        |name: &str| PLAIN.replace("spec:\n", &format!("spec:\n  ingressClassName: {name}\n"));
    let who = middleware("shop", "who", ASK);
    let route = route("{name: who}");
    let with_one = |ingress: String| with(&[], &[route.clone(), who.clone(), ingress]);
    holds("nginx's", &with_one(class("nginx")), "credit ", "");
    holds(
        "nobody's said",
        &with_one(PLAIN.to_owned()),
        "unsure ",
        "does not say which program serves it",
    );
    let says = |controller: &str| {
        class("edge")
            + &format!(
                "---\napiVersion: networking.k8s.io/v1\nkind: IngressClass\nmetadata:\n  name: edge\nspec:\n  \
                 controller: {controller}\n"
            )
    };
    holds(
        "a class of nginx's",
        &with_one(says("k8s.io/ingress-nginx")),
        "credit ",
        "",
    );
    let own = with_one(says("traefik.io/ingress-controller"));
    assert!(!own.starts_with("credit "), "a class of Traefik's: {own}");
    // With nothing of Traefik's in the folder, nothing is said of Traefik.
    let checked = run(&[("k8s/web.yaml", PLAIN)], named("X-User"));
    assert_eq!(rows(&checked).len(), 0, "{:?}", rows(&checked));
}

/// What a service leads to, by the images of its pods.
#[test]
fn what_is_not_the_app_is_not_asked() {
    let who = middleware("shop", "who", ASK);
    let grafana = APP
        .replace("web", "grafana")
        .replace("ghcr.io/acme/shop:1", "grafana/grafana:11");
    let to_it = route("").replace("web", "grafana");
    let both = [
        route("{name: who}"),
        who.clone(),
        to_it.clone(),
        grafana.clone(),
    ];
    holds("a well-known program", &answer(&both), "credit ", "");
    let second = grafana.replace("grafana/grafana:11", "ghcr.io/acme/admin:1");
    let both = [route("{name: who}"), who, to_it.clone(), second.clone()];
    holds(
        "a second one of the owner's",
        &answer(&both),
        "unsure ",
        "cv cannot tell whether that is the app",
    );
    // Of two programs of the owner's, neither is said to be the app, though only one has a route here.
    let elsewhere = to_it.replace("grafana", "reports");
    let both = [to_it, second, elsewhere];
    holds(
        "one of two, beside a service of no file",
        &answer(&both),
        "unsure ",
        "cv cannot tell whether that is the app",
    );
}

/// Helm and Kustomize can change either end of it.
#[test]
fn a_route_that_something_else_finishes_is_not_settled() {
    let who = middleware("shop", "who", ASK);
    let objects = [route("{name: who}"), who].join("---\n");
    let (start, bare) = (traefik(&[]), route(""));
    let patched = "resources: [routes.yaml]\npatches:\n  - path: more.yaml\n";
    let patch = "apiVersion: traefik.io/v1alpha1\nkind: IngressRoute\nmetadata: {name: web, namespace: shop}\nspec:\n  \
                 entryPoints: [web]\n";
    for (name, routes) in [("set", objects.as_str()), ("not set", bare.as_str())] {
        let files = [
            ("compose.yaml", "services: {}\n"),
            ("edge/traefik.yaml", start.as_str()),
            ("k8s/app.yaml", APP),
            ("k8s/routes.yaml", routes),
            ("k8s/more.yaml", patch),
            ("k8s/kustomization.yaml", patched),
        ];
        holds(
            name,
            &said(&run(&files, named("X-User"))),
            "unsure ",
            "with patches, which cv does not apply",
        );
    }
    let chart = "apiVersion: v2\nname: shop\nversion: 1.0.0\n";
    let filled = route("").replace(
        "      services:",
        "{{- toYaml .Values.more | nindent 6 }}\n      services:",
    );
    let none = "apiVersion: traefik.io/v1alpha1\nkind: IngressRoute\nmetadata:\n  name: web\nspec:\n  routes:\n    {{- toYaml \
                .Values.routes | nindent 4 }}\n";
    for (name, routes) in [("filled in", filled.as_str()), ("all of them", none)] {
        let files = [
            ("compose.yaml", "services: {}\n"),
            ("edge/traefik.yaml", start.as_str()),
            ("chart/Chart.yaml", chart),
            ("chart/templates/routes.yaml", routes),
        ];
        holds(
            name,
            &said(&run(&files, named("X-User"))),
            "unsure ",
            "Helm fills this template in",
        );
    }
}

/// The certificate check speaks of a sign-in in Kubernetes as before, by the letters Kubernetes knows.
#[test]
fn a_middlewares_certificate_setting_is_still_judged() {
    let judged = |spec: &str| -> Vec<Outcome> {
        let object = middleware("shop", "who", spec);
        run(&[("k8s/who.yaml", &object)], named("X-User"))
            .assessed
            .into_iter()
            .filter(|a| a.rule_id == "cv.traefik-certificate-unchecked")
            .map(|a| a.outcome)
            .collect()
    };
    let on = judged("forwardAuth: {address: \"https://login\", tls: {insecureSkipVerify: true}}");
    assert!(matches!(on[..], [Outcome::SetUnsafe { .. }]), "{on:?}");
    let dropped =
        judged("forwardAuth: {address: \"https://login\", tls: {insecureskipverify: true}}");
    assert!(dropped.is_empty(), "{dropped:?}");
}

#[test]
fn names_are_matched_as_traefik_writes_them() {
    for (object, named, is) in [
        ("shop/who", "shop/who", true),
        ("shop/who", "base/who", false),
        ("/who", "shop/who", true),
        ("shop/who", "/who", true),
        ("shop/who", "shop-who", true),
        ("shop/who", "shop_who", true),
        ("shop/who", "base-who", false),
        ("a-b/c", "a-b-c", true),
        ("/who", "shop-who", true),
        ("/who", "who", false),
        ("/who", "shop-nowho", false),
        ("/a.b", "shop-a-b", true),
    ] {
        assert_eq!(is_named(object, named), is, "{object} {named}");
    }
    assert_eq!(
        service("web.shop.svc.cluster.local"),
        Some(("web", Some("shop")))
    );
    assert_eq!(service("web.-.svc"), Some(("web", None)));
    assert_eq!(service("web"), None);
    assert!(
        same_service("login", "login.auth.svc")
            && same_service("login.auth", "login.auth.svc.cluster.local")
    );
    assert!(
        !same_service("login.auth", "login.base.svc") && !same_service("login", "web.auth.svc")
    );
}
