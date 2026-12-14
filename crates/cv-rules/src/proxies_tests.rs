//! The proxies' rules on small folders written at run time (backlog 0737): each outcome, and a setting left out judged
//! only where the vendor's default is known for the version in use.

use crate::defaults::Table;
use crate::outcome::{Assessed, Outcome};
use crate::{Checked, check};

fn run(test: &str, files: &[(&str, &str)]) -> Checked {
    let root = sv_frameworks::scratch::Scratch::unmade(format!(
        "cv-proxies-{test}-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&root);
    for (path, text) in files {
        let path = root.join(path);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }
    let table = Table::load().expect("the table of defaults loads");
    assert!(
        table.get("nginx.server_tokens").is_some(),
        "the setup: the table is the real one"
    );
    let checked = check(&root, &table);
    let _ = std::fs::remove_dir_all(&root);
    checked
}

fn one<'a>(checked: &'a Checked, rule: &str) -> &'a Assessed {
    let found: Vec<&Assessed> = checked
        .assessed
        .iter()
        .filter(|a| a.rule_id == rule)
        .collect();
    assert_eq!(
        found.len(),
        1,
        "{rule}: {:?} (read {:?}, unread {:?})",
        checked.assessed,
        checked.read,
        checked.unread
    );
    found[0]
}

fn none(checked: &Checked, rule: &str) {
    assert!(
        !checked.assessed.iter().any(|a| a.rule_id == rule),
        "{rule}: {:?}",
        checked.assessed
    );
}

const MAIN: &str = "events {}\nhttp {\n    include mime.types;\n    server {\n        listen 443 ssl;\n        ssl_certificate /c.pem;\n    }\n}\n";

fn finding_for(checked: &Checked, rule: &str) -> bool {
    checked.evidence.findings.iter().any(|f| f.rule_id == rule)
}

#[test]
fn server_tokens_left_out_of_a_whole_configuration_is_nginx_s_unsafe_default() {
    let c = run("tokens-missing", &[("nginx.conf", MAIN)]);
    let a = one(&c, "cv.nginx-server-tokens");
    assert!(
        matches!(a.outcome, Outcome::MissingDefaultUnsafe { .. }),
        "{a:?}"
    );
    assert!(finding_for(&c, "cv.nginx-server-tokens"));
}

#[test]
fn server_tokens_off_in_http_is_inherited_and_on_anywhere_is_a_finding() {
    let off = MAIN.replace("    include mime.types;", "    server_tokens off;");
    let a = one(
        &run("tokens-off", &[("nginx.conf", &off)]),
        "cv.nginx-server-tokens",
    )
    .clone();
    assert!(matches!(a.outcome, Outcome::SetSafe { .. }), "{a:?}");
    // Off for http, turned back on in one location.
    let on = off.replace(
        "        ssl_certificate /c.pem;",
        "        ssl_certificate /c.pem;\n        location /x { server_tokens build; }",
    );
    let c = run("tokens-on", &[("nginx.conf", &on)]);
    let a = one(&c, "cv.nginx-server-tokens");
    match &a.outcome {
        Outcome::SetUnsafe { value, at } => {
            assert_eq!(value, "build");
            assert_eq!(at.line, 7);
        }
        other => panic!("{other:?}"),
    }
}

#[test]
fn a_server_whose_http_block_is_elsewhere_or_that_includes_an_unseen_file_is_not_assessed() {
    // The official image's own nginx.conf includes conf.d/*.conf in its http block, which is not in the folder.
    let c = run(
        "fragment",
        &[("conf.d/site.conf", "server {\n    listen 443 ssl;\n}\n")],
    );
    for rule in ["cv.nginx-server-tokens", "cv.nginx-tls-protocols"] {
        match &one(&c, rule).outcome {
            Outcome::Unknown { why } => assert!(why.contains("no `http` block"), "{why}"),
            other => panic!("{rule}: {other:?}"),
        }
    }
    let unseen = MAIN.replace(
        "    include mime.types;",
        "    include /etc/nginx/extra/*.conf;",
    );
    let c = run("unseen", &[("nginx.conf", &unseen)]);
    match &one(&c, "cv.nginx-server-tokens").outcome {
        Outcome::Unknown { why } => assert!(why.contains("/etc/nginx/extra/*.conf"), "{why}"),
        other => panic!("{other:?}"),
    }
}

#[test]
fn an_include_the_folder_holds_is_followed() {
    let main = MAIN.replace(
        "    include mime.types;",
        "    include /etc/nginx/conf.d/*.conf;",
    );
    let c = run(
        "followed",
        &[
            ("nginx.conf", &main),
            (
                "conf.d/hardening.conf",
                "server_tokens off;\nssl_protocols TLSv1.2 TLSv1.3;\n",
            ),
        ],
    );
    let a = one(&c, "cv.nginx-server-tokens");
    match &a.outcome {
        Outcome::SetSafe { at, .. } => assert_eq!(at.file, "conf.d/hardening.conf"),
        other => panic!("{other:?}"),
    }
    assert!(matches!(
        one(&c, "cv.nginx-tls-protocols").outcome,
        Outcome::SetSafe { .. }
    ));
}

#[test]
fn ssl_protocols_left_out_is_judged_only_for_a_version_the_table_holds() {
    let with = |image: &str| {
        run(
            &format!("tls-{}", image.replace([':', '/', '.'], "-")),
            &[
                ("nginx.conf", MAIN),
                ("Dockerfile", &format!("FROM {image}\n")),
            ],
        )
    };
    let c = with("nginx:1.29-alpine");
    assert!(matches!(
        one(&c, "cv.nginx-tls-protocols").outcome,
        Outcome::MissingDefaultSafe { .. }
    ));
    let c = with("nginx:1.25.4");
    assert!(matches!(
        one(&c, "cv.nginx-tls-protocols").outcome,
        Outcome::MissingDefaultUnsafe { .. }
    ));
    assert!(finding_for(&c, "cv.nginx-tls-protocols"));
    // 1.27's default changed at 1.27.3; an image with no version says nothing of it.
    for image in [
        "nginx:1.27",
        "nginx:alpine",
        "nginxinc/nginx-unprivileged:latest",
    ] {
        let c = with(image);
        assert!(
            matches!(
                one(&c, "cv.nginx-tls-protocols").outcome,
                Outcome::Unknown { .. }
            ),
            "{image}"
        );
    }
    let c = run("tls-no-image", &[("nginx.conf", MAIN)]);
    match &one(&c, "cv.nginx-tls-protocols").outcome {
        Outcome::Unknown { why } => assert!(why.contains("names the nginx version"), "{why}"),
        other => panic!("{other:?}"),
    }
}

#[test]
fn ssl_protocols_with_an_old_version_is_a_finding_and_without_tls_nothing_is_said() {
    let old = MAIN.replace(
        "        ssl_certificate /c.pem;",
        "        ssl_protocols TLSv1.1 TLSv1.2;",
    );
    let c = run("tls-old", &[("nginx.conf", &old)]);
    assert!(matches!(
        one(&c, "cv.nginx-tls-protocols").outcome,
        Outcome::SetUnsafe { .. }
    ));
    let plain = MAIN.replace("listen 443 ssl;", "listen 80;");
    none(
        &run("tls-none", &[("nginx.conf", &plain)]),
        "cv.nginx-tls-protocols",
    );
}

#[test]
fn a_file_named_as_nginx_s_that_cannot_be_read_is_said_and_another_conf_is_passed_over() {
    let c = run(
        "unread",
        &[
            ("nginx.conf", "http {\n"),
            (
                "conf.d/supervisor.conf",
                "[program:web]\ncommand=gunicorn\n",
            ),
        ],
    );
    assert!(
        c.unread.iter().any(|u| u.file == "nginx.conf"),
        "{:?}",
        c.unread
    );
    assert!(
        !c.unread.iter().any(|u| u.file == "conf.d/supervisor.conf"),
        "{:?}",
        c.unread
    );
    none(&c, "cv.nginx-server-tokens");
}

const SITE: &str = "shop.example {\n\treverse_proxy web:8000\n}\n";

#[test]
fn caddy_left_out_is_its_safe_default_and_an_old_minimum_is_a_finding() {
    let c = run("caddy-default", &[("Caddyfile", SITE)]);
    assert!(matches!(
        one(&c, "cv.caddy-tls-protocols").outcome,
        Outcome::MissingDefaultSafe { .. }
    ));
    let old = SITE.replace(
        "\treverse_proxy",
        "\ttls {\n\t\tprotocols tls1.0\n\t}\n\treverse_proxy",
    );
    let c = run("caddy-old", &[("Caddyfile", &old)]);
    match &one(&c, "cv.caddy-tls-protocols").outcome {
        Outcome::SetUnsafe { value, at } => assert_eq!((value.as_str(), at.line), ("tls1.0", 3)),
        other => panic!("{other:?}"),
    }
    assert!(finding_for(&c, "cv.caddy-tls-protocols"));
    let set = SITE.replace(
        "\treverse_proxy",
        "\ttls {\n\t\tprotocols tls1.2\n\t}\n\treverse_proxy",
    );
    assert!(matches!(
        one(
            &run("caddy-set", &[("Caddyfile", &set)]),
            "cv.caddy-tls-protocols"
        )
        .outcome,
        Outcome::SetSafe { .. }
    ));
}

#[test]
fn caddy_s_snippets_are_followed_and_an_unseen_import_is_not_assessed() {
    let snippet = "(tls_old) {\n\ttls {\n\t\tprotocols tls1.1 tls1.3\n\t}\n}\nshop.example {\n\timport tls_old\n}\n";
    assert!(matches!(
        one(
            &run("caddy-snippet", &[("Caddyfile", snippet)]),
            "cv.caddy-tls-protocols"
        )
        .outcome,
        Outcome::SetUnsafe { .. }
    ));
    let unseen = "shop.example {\n\timport /etc/caddy/common/*\n}\n";
    match &one(
        &run("caddy-unseen", &[("Caddyfile", unseen)]),
        "cv.caddy-tls-protocols",
    )
    .outcome
    {
        Outcome::Unknown { why } => assert!(why.contains("imports"), "{why}"),
        other => panic!("{other:?}"),
    }
}

#[test]
fn a_caddy_site_served_without_tls_is_not_judged() {
    for text in [
        "http://shop.example {\n\trespond hi\n}\n",
        ":8080 {\n\trespond hi\n}\n",
        "{\n\tauto_https off\n}\nshop.example {\n\trespond hi\n}\n",
    ] {
        none(
            &run("caddy-plain", &[("Caddyfile", text)]),
            "cv.caddy-tls-protocols",
        );
    }
}
