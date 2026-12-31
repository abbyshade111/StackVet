//! Which nginx files are read, and which of them an `include` brings in (backlog 1085). What nginx loads from a folder
//! was seen by running nginx 1.24.0.

use crate::nginx::{is_site, opens_a_server};
use crate::outcome::Outcome;
use crate::traefik_tests::checked;

const TOKENS: &str = "cv.nginx-server-tokens";
const TLS: &str = "cv.nginx-tls-protocols";

/// What a rule says of the nginx files, in a word and a place.
fn says(files: &[(&str, &str)], rule: &str) -> String {
    let checked = checked(files);
    let all: Vec<String> = checked
        .assessed
        .iter()
        .filter(|a| a.rule_id == rule)
        .map(|a| match &a.outcome {
            Outcome::SetUnsafe { at, .. } => format!("unsafe {}", at.file),
            Outcome::SetSafe { at, .. } => format!("safe {}", at.file),
            Outcome::MissingDefaultUnsafe { .. } => "missing".to_owned(),
            Outcome::Unknown { why } => format!("unknown {why}"),
            other => format!("{other:?}"),
        })
        .collect();
    all.join(" and ")
}

fn read(files: &[(&str, &str)]) -> Vec<String> {
    checked(files).read.into_iter().map(|(_, f)| f).collect()
}

fn unread(files: &[(&str, &str)]) -> Vec<String> {
    checked(files).unread.into_iter().map(|u| u.file).collect()
}

/// Ubuntu's `nginx.conf`, but for what says nothing of the rules here, with this in `http`.
fn ubuntu(http: &str) -> String {
    format!(
        "user www-data;\ninclude /etc/nginx/modules-enabled/*.conf;\nevents {{}}\nhttp {{\n  {http}\n  include \
         /etc/nginx/mime.types;\n  include /etc/nginx/conf.d/*.conf;\n  include /etc/nginx/sites-enabled/*;\n}}\n"
    )
}

const SITE: &str = "server {\n  listen 80;\n}\n";
const OLD: &str = "server {\n  listen 443 ssl;\n  ssl_protocols TLSv1;\n}\n";

#[test]
fn a_site_is_read_whatever_its_name() {
    for file in [
        "sites-enabled/default",
        "sites-available/default",
        "nginx/sites-available/shop.example.com",
        // nginx loads a backup left among the enabled ones.
        "sites-enabled/shop.bak",
        "sites-enabled/default~",
    ] {
        assert_eq!(says(&[(file, OLD)], TLS), format!("unsafe {file}"));
        assert_eq!(read(&[(file, OLD)]), [file]);
    }
    // One that holds no `server` sets something for those that do.
    for file in ["sites-enabled/hardening", "sites-available/hardening"] {
        assert_eq!(read(&[(file, "server_tokens off;\n")]), [file]);
    }
    for file in [
        "sites-available/shop.bak",
        "sites-available/default~",
        "sites-available/default.dpkg-dist",
        "sites-enabled/.hidden",
        "sites-enabled/old/default",
        "default",
        "site/default",
    ] {
        assert!(!is_site(file), "{file}");
        assert_eq!(read(&[(file, OLD)]), [""; 0], "{file}");
    }
}

#[test]
fn what_is_no_site_of_nginx_s_is_passed_over_and_one_that_cannot_be_read_is_said() {
    let apache = "<VirtualHost *:80>\n  ServerName shop.example\n</VirtualHost>\n";
    for (file, text) in [
        ("sites-available/shop", apache),
        ("sites-available/000-default.conf", apache),
        ("sites-available/README", "Put each site here.\n"),
        // It is written as nginx's settings are, and is a style sheet.
        ("sites-available/theme.css", "body { color: red; }\n"),
        ("sites-available/none", ""),
        ("sites-enabled/shop", "../sites-available/shop"),
    ] {
        assert_eq!(read(&[(file, text)]), [""; 0], "{file}");
        assert_eq!(unread(&[(file, text)]), [""; 0], "{file}");
    }
    let broken = "# the shop\nserver\n{\n  listen 443 ssl\n}\n";
    for file in [
        "sites-enabled/default",
        "sites-enabled/a.conf",
        "conf.d/a.conf",
    ] {
        assert_eq!(unread(&[(file, broken)]), [file]);
    }
    assert!(!opens_a_server("# server {\nlisten 80\n"));
    assert!(!opens_a_server("server_name {\n"));
    // A file of another kind there is still read as what it is.
    let compose = [(
        "sites-available/compose.yaml",
        "services:\n  a:\n    image: a\n",
    )];
    assert_eq!(read(&compose), ["sites-available/compose.yaml"]);
}

#[test]
fn ubuntu_s_own_layout_is_read_as_nginx_reads_it() {
    // `modules-enabled` is outside `http`. A site taken for one of its files was read as if nothing set the version.
    let off = ubuntu("server_tokens off;");
    for site in [
        "conf.d/site.conf",
        "sites-enabled/default",
        "sites-available/default",
    ] {
        assert_eq!(
            says(&[("nginx.conf", &off), (site, SITE)], TOKENS),
            "safe nginx.conf",
            "{site}"
        );
    }
    // Nor is one taken there that is in no folder of nginx's.
    let odd = off.replace("modules-enabled", "main.d");
    let files = [("nginx.conf", odd.as_str()), ("nginx/site.conf", SITE)];
    assert_eq!(says(&files, TOKENS), "safe nginx.conf");
    let left_out = ubuntu("");
    let both = [
        ("nginx.conf", left_out.as_str()),
        ("conf.d/a.conf", "gzip on;\n"),
        ("sites-enabled/default", SITE),
    ];
    assert_eq!(says(&both, TOKENS), "missing");
    // With no site here, what is included could turn it off.
    let alone = [("nginx.conf", left_out.as_str()), ("conf.d/a.conf", SITE)];
    let said = says(&alone, TOKENS);
    assert!(
        said.starts_with("unknown") && said.contains("sites-enabled/*"),
        "{said}"
    );
}

#[test]
fn an_include_is_answered_by_the_folder_it_names() {
    let main = |include: &str| {
        format!("events {{}}\nhttp {{\n  include {include};\n  server {{ listen 80; }}\n}}\n")
    };
    let off = "server_tokens off;\n";
    let of = |include: &str, file: &str| {
        let main = main(include);
        says(&[("nginx.conf", &main), (file, off)], TOKENS)
    };
    for (include, file) in [
        ("/etc/nginx/conf.d/*.conf", "conf.d/a.conf"),
        ("conf.d/a.conf", "deploy/nginx/conf.d/a.conf"),
        ("/etc/nginx/sites-enabled/*", "sites-enabled/a"),
        ("/etc/nginx/sites-available/a", "sites-available/a"),
    ] {
        assert_eq!(of(include, file), format!("safe {file}"), "{include}");
    }
    for (include, file) in [
        ("/etc/nginx/conf.d/*.conf", "snippets/a.conf"),
        ("/etc/nginx/snippets/a.conf", "conf.d/a.conf"),
        ("/etc/nginx/sites-enabled/*", "snippets/a.conf"),
        ("/etc/nginx/modules-enabled/*.conf", "nginx/a.conf"),
        ("/etc/nginx/conf.d/*.conf", "nginx/a.nginx"),
        // Each of these may be the one meant, and may not be loaded at all: it can earn no credit.
        ("/etc/nginx/conf.d/*.conf", "nginx/a.conf"),
        ("/etc/nginx/extra/*.conf", "nginx/a.conf"),
        ("/etc/nginx/*/a.conf", "conf.d/a.conf"),
        ("/etc/nginx/sites-enabled/*", "sites-available/a"),
        ("a.conf", "snippets/a.conf"),
    ] {
        let said = of(include, file);
        assert!(
            said.starts_with("unknown") && said.contains(include),
            "{include}: {said}"
        );
    }
    // What such a file sets that is not safe is a finding all the same, and a site in one has what `http` sets.
    let guessed = main("/etc/nginx/conf.d/*.conf");
    assert_eq!(
        says(
            &[
                ("nginx.conf", &guessed),
                ("nginx/a.conf", "server_tokens on;\n")
            ],
            TOKENS
        ),
        "unsafe nginx/a.conf"
    );
    let off_in_http = guessed.replace("  include", "  server_tokens off;\n  include");
    let site = [("nginx.conf", off_in_http.as_str()), ("nginx/a.conf", SITE)];
    assert_eq!(says(&site, TOKENS), "safe nginx.conf");
    // Where a file is in the folder asked for, one beside it that would do is not taken too.
    let main = main("/etc/nginx/conf.d/*.conf");
    let said = says(
        &[
            ("nginx.conf", &main),
            ("conf.d/a.conf", "gzip on;\n"),
            ("nginx/b.conf", off),
        ],
        TOKENS,
    );
    assert_eq!(said, "missing");
}

#[test]
fn a_site_kept_in_both_folders_is_one_site() {
    let main = "http {\n  server_tokens off;\n  include /etc/nginx/sites-enabled/*;\n}\n";
    let more = format!("autoindex on;\n{SITE}");
    let files = [
        ("nginx.conf", main),
        ("sites-available/shop", &more),
        ("sites-enabled/shop", &more),
    ];
    let folder: Vec<_> = files
        .iter()
        .map(|(f, t)| ((*f).to_owned(), crate::nginx::parse(t).unwrap()))
        .collect();
    let brought = crate::nginx::included(&folder, "nginx.conf", &[], "/etc/nginx/sites-enabled/*");
    let brought: Vec<&str> = brought.iter().map(|i| i.file).collect();
    assert_eq!(brought, ["sites-enabled/shop"]);
}

#[test]
fn two_apps_do_not_hide_each_other() {
    let main = "events {}\nhttp {\n  server_tokens on;\n  include /etc/nginx/conf.d/*.conf;\n  server { listen 80; }\n}\n";
    assert_eq!(
        says(&[("a/nginx.conf", main), ("b/nginx.conf", main)], TOKENS),
        "unsafe a/nginx.conf"
    );
    // Nor is one app's site given what the other's `http` sets.
    let (off, left_out) = (
        main.replace("server_tokens on;", "server_tokens off;"),
        main.replace("  server_tokens on;\n", ""),
    );
    let said = says(
        &[("a/nginx.conf", &off), ("b/nginx.conf", &left_out)],
        TOKENS,
    );
    assert!(
        said.starts_with("unknown") && said.contains("b/nginx.conf"),
        "{said}"
    );
    // One is asked for by its name, and is a part of the other.
    let outer = "include http.conf;\n";
    assert_eq!(
        says(&[("nginx.conf", outer), ("nginx/http.conf", main)], TOKENS),
        "unsafe nginx/http.conf"
    );
    // Files that include each other, which nginx refuses: neither is lost.
    let ring = |next: &str| format!("server_tokens on;\ninclude {next};\n");
    let (a, b) = (ring("b.conf"), ring("a.conf"));
    assert_eq!(
        says(&[("nginx/a.conf", &a), ("nginx/b.conf", &b)], TOKENS),
        "unsafe nginx/a.conf"
    );
}

#[test]
fn of_two_apps_the_nearest_folder_answers_an_include() {
    let main =
        "events {}\nhttp {\n  include /etc/nginx/conf.d/*.conf;\n  server { listen 80; }\n}\n";
    let (off, none) = ("server_tokens off;\n", "gzip on;\n");
    let own = [
        ("a/nginx/nginx.conf", main),
        ("a/nginx/conf.d/z.conf", none),
        ("b/nginx/conf.d/off.conf", off),
    ];
    assert_eq!(says(&own, TOKENS), "missing");
    // Where it has none of its own, or two are as near, which is meant is not known.
    let other_s = [
        ("a/nginx/nginx.conf", main),
        ("b/nginx/conf.d/off.conf", off),
    ];
    let two = [
        ("nginx.conf", main),
        ("a/conf.d/z.conf", none),
        ("b/conf.d/off.conf", off),
    ];
    for files in [&other_s[..], &two[..]] {
        let said = says(files, TOKENS);
        assert!(
            said.starts_with("unknown") && said.contains("conf.d/*.conf"),
            "{said}"
        );
    }
    // One folder below, beside, or above the file is taken as the one meant.
    for (file, conf) in [
        ("nginx.conf", "deploy/conf.d/off.conf"),
        ("a/nginx.conf", "a/conf.d/off.conf"),
        ("a/nginx/nginx.conf", "a/conf.d/off.conf"),
    ] {
        assert_eq!(
            says(&[(file, main), (conf, off)], TOKENS),
            format!("safe {conf}")
        );
    }
}

#[cfg(unix)]
#[test]
fn an_enabled_site_that_is_a_link_is_said_unless_the_site_is_here() {
    use std::os::unix::fs::symlink;
    let root = sv_frameworks::scratch::Scratch::new("cv-nginx-links");
    let nginx = root.path().join("nginx");
    for folder in ["sites-available", "sites-enabled"] {
        std::fs::create_dir_all(nginx.join(folder)).unwrap();
    }
    std::fs::write(nginx.join("sites-available/shop"), OLD).unwrap();
    std::fs::write(nginx.join("sites-available/shop.bak"), OLD).unwrap();
    for (link, to) in [
        ("shop", "../sites-available/shop"),
        // As the server has it.
        ("shop-again", "/etc/nginx/sites-available/shop"),
        ("gone", "/etc/nginx/sites-available/gone"),
        ("other", "/etc/nginx/elsewhere/shop"),
        ("copy", "/etc/nginx/sites-available/shop.bak"),
    ] {
        symlink(to, nginx.join("sites-enabled").join(link)).unwrap();
    }
    let table = crate::defaults::Table::load().unwrap();
    let checked = crate::check(root.path(), &table);
    let mut unread: Vec<&str> = checked.unread.iter().map(|u| u.file.as_str()).collect();
    unread.sort_unstable();
    assert_eq!(
        unread,
        [
            "nginx/sites-enabled/copy",
            "nginx/sites-enabled/gone",
            "nginx/sites-enabled/other"
        ]
    );
    let read: Vec<&str> = checked.read.iter().map(|(_, f)| f.as_str()).collect();
    assert_eq!(read, ["nginx/sites-available/shop"]);
}
