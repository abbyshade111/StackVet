//! The nginx and Caddyfile readers (backlog 0737): what each takes from a file, and what each refuses to read.

use crate::{caddy, nginx};

#[test]
fn nginx_directives_blocks_lines_quotes_and_comments() {
    let text = "# top\nevents {}\nhttp {\n    server_tokens off; # trailing\n    log_format main '$remote_addr \"$request\"';\n    server {\n        listen 443 ssl;\n        set $x ${host}x;\n        location / { return 200 \"a; b\"; }\n    }\n}\n";
    let d = nginx::parse(text).expect("it parses");
    assert_eq!(d.len(), 2);
    assert_eq!((d[1].name.as_str(), d[1].line), ("http", 3));
    let http = d[1].block.as_ref().unwrap();
    assert_eq!(http[0].name, "server_tokens");
    assert_eq!(http[0].args, ["off"]);
    assert_eq!(http[0].line, 4);
    assert_eq!(http[1].args, ["main", "$remote_addr \"$request\""]);
    let server = http[2].block.as_ref().unwrap();
    assert_eq!(server[0].args, ["443", "ssl"]);
    assert_eq!(server[1].args, ["$x", "${host}x"]);
    let location = &server[2];
    assert_eq!(location.args, ["/"]);
    assert_eq!(location.block.as_ref().unwrap()[0].args, ["200", "a; b"]);
}

#[test]
fn nginx_refuses_what_it_cannot_read_whole() {
    for (text, says) in [
        ("http {\n server_tokens off;\n", "never closed"),
        ("server_tokens off;\n}\n", "closes no block"),
        ("http {\n server_tokens off\n}\n", "has no `;`"),
        ("server_tokens off", "has no `;`"),
        ("log_format 'never closed;\n", "never closed"),
        ("; listen 80;", "no directive"),
    ] {
        let why = nginx::parse(text).expect_err(text);
        assert!(why.contains(says), "{text:?}: {why}");
    }
}

#[test]
fn nginx_files_are_known_by_their_name_or_folder() {
    for yes in [
        "nginx.conf",
        "deploy/nginx.conf",
        "site.nginx",
        "nginx/site.conf",
        "docker/conf.d/default.conf",
        "sites-enabled/shop.conf",
        "snippets/ssl.conf",
    ] {
        assert!(nginx::is_nginx(yes), "{yes}");
    }
    for no in [
        "app.conf",
        "supervisor/app.ini",
        "conf.d/app.yaml",
        "nginx/README.md",
    ] {
        assert!(!nginx::is_nginx(no), "{no}");
    }
    assert!(nginx::named_nginx("deploy/nginx.conf"));
    assert!(!nginx::named_nginx("conf.d/default.conf"));
}

#[test]
fn an_include_pattern_matches_by_file_name() {
    assert!(nginx::name_matches("/etc/nginx/conf.d/*.conf", "site.conf"));
    assert!(nginx::name_matches(
        "snippets/ssl-params.conf",
        "ssl-params.conf"
    ));
    assert!(!nginx::name_matches(
        "/etc/nginx/conf.d/*.conf",
        "site.nginx"
    ));
    assert!(nginx::name_matches("*", "anything"));
    assert!(nginx::is_parameters_file("mime.types"));
    assert!(nginx::is_parameters_file("/etc/nginx/fastcgi_params"));
    assert!(!nginx::is_parameters_file("/etc/nginx/conf.d/*.conf"));
}

#[test]
fn a_caddyfile_s_global_options_snippets_and_sites() {
    let text = "# Caddy\n{\n\temail ops@shop.example\n\tauto_https off\n}\n\n(hardened) {\n\theader -Server\n}\n\nshop.example, www.shop.example {\n\timport hardened\n\ttls {\n\t\tprotocols tls1.2 tls1.3 # pinned\n\t}\n\trespond \"a # b\"\n}\n";
    let d = caddy::parse(text).expect("it parses");
    assert_eq!(d.len(), 3);
    assert_eq!(d[0].name, "", "the global options block");
    assert_eq!(d[0].block.as_ref().unwrap()[1].args, ["off"]);
    assert_eq!(d[1].name, "(hardened)");
    assert_eq!((d[2].name.as_str(), d[2].line), ("shop.example", 11));
    assert_eq!(d[2].args, ["www.shop.example"]);
    let site = d[2].block.as_ref().unwrap();
    let tls = &site[1];
    assert_eq!(tls.name, "tls");
    let protocols = &tls.block.as_ref().unwrap()[0];
    assert_eq!(
        (protocols.args.clone(), protocols.line),
        (vec!["tls1.2".to_owned(), "tls1.3".to_owned()], 14)
    );
    assert_eq!(site[2].args, ["a # b"]);
}

#[test]
fn a_caddyfile_of_one_site_with_no_braces_is_that_site() {
    let d = caddy::parse("shop.example\n\nreverse_proxy web:8000\ntls ops@shop.example\n").unwrap();
    assert_eq!(d.len(), 1);
    assert_eq!(d[0].name, "shop.example");
    let site = d[0].block.as_ref().unwrap();
    assert_eq!(
        site.iter().map(|x| x.name.as_str()).collect::<Vec<_>>(),
        ["reverse_proxy", "tls"]
    );
    assert_eq!(site[1].line, 4);
}

#[test]
fn a_caddyfile_cv_cannot_read_whole_is_refused() {
    for (text, says) in [
        ("shop.example {\n\trespond hi\n", "never closed"),
        ("}\n", "closes no block"),
        ("shop.example { respond hi }\n", "mid-line"),
        ("shop.example {\n\trespond \\\n\t\thi\n}\n", "continues"),
        ("shop.example {\n\trespond <<EOF\nhi\nEOF\n}\n", "heredoc"),
        ("shop.example {\n\trespond \"never\n}\n", "never closed"),
    ] {
        let why = caddy::parse(text).expect_err(text);
        assert!(why.contains(says), "{text:?}: {why}");
    }
    assert!(caddy::is_caddyfile("Caddyfile"));
    assert!(caddy::is_caddyfile("Caddyfile.prod"));
    assert!(caddy::is_caddyfile("prod.caddyfile"));
    assert!(!caddy::is_caddyfile("caddy.json"));
}
