//! `images.remotePatterns` (backlog 0899). Which patterns match any host was asked of Next.js 16's own matching.

use crate::traefik_tests::{all, kind};

const RULE: &str = "cv.next-image-hosts";
const PACKAGE: (&str, &str) = ("package.json", r#"{"dependencies": {"next": "16.0.1"}}"#);

fn files(files: &[(&str, &str)]) -> String {
    let mut files = files.to_vec();
    if !files.iter().any(|(f, _)| *f == "package.json") {
        files.push(PACKAGE);
    }
    let said = all(RULE, &files);
    assert_eq!(said.len(), 1, "{said:?}");
    said[0].clone()
}

fn config(text: &str) -> String {
    files(&[("next.config.js", text)])
}

/// What is said of an app whose `images` holds `text`.
fn images(text: &str) -> String {
    config(&format!(
        "module.exports = {{\n  images: {{ {text} }},\n}};\n"
    ))
}

#[test]
fn a_pattern_for_any_host_is_found_and_one_for_a_named_host_is_not() {
    for any in ["**", "*", "***", "**.*", "*.*.*"] {
        let said = images(&format!(
            "remotePatterns: [{{ protocol: 'https', hostname: '{any}' }}]"
        ));
        assert_eq!(kind(&said), "finding", "{any}: {said}");
        assert!(said.contains("next.config.js:2"), "{said}");
    }
    for named in [
        "a.example",
        "**.example.com",
        "*.a-b.example.com",
        "localhost",
    ] {
        let said = images(&format!("remotePatterns: [{{ hostname: '{named}' }}]"));
        assert_eq!(kind(&said), "credit", "{named}: {said}");
    }
    let one_of_two = images("remotePatterns: [{ hostname: 'a.example' }, { hostname: '**' }]");
    assert_eq!(kind(&one_of_two), "finding", "{one_of_two}");
}

#[test]
fn an_address_made_with_new_url_is_read_too() {
    for (url, is) in [
        ("https://**/**", "finding"),
        ("https://a.example/me/**", "credit"),
        ("https://a.example:8443/**", "credit"),
        ("https://**.example.com/**", "credit"),
    ] {
        let said = images(&format!("remotePatterns: [new URL('{url}')]"));
        assert_eq!(kind(&said), is, "{url}: {said}");
    }
}

#[test]
fn the_older_list_takes_names_as_they_are_written() {
    assert_eq!(
        kind(&images("domains: ['a.example', 'b.example']")),
        "credit"
    );
    // Next.js matches no host by this one.
    assert_eq!(kind(&images("domains: ['**']")), "credit");
    let both = images("domains: ['a.example'], remotePatterns: [{ hostname: '**' }]");
    assert_eq!(kind(&both), "finding", "{both}");
}

/// Made to look like a list of named hosts, and turned away (ADR-169).
#[test]
fn what_only_looks_like_named_hosts_is_never_a_credit() {
    for text in [
        "remotePatterns: [{ hostname: '!a.example' }]",
        "remotePatterns: [{ hostname: '{*,**}' }]",
        "remotePatterns: [{ hostname: '**.test' }]",
        "remotePatterns: [{ hostname: '*.com' }]",
        "remotePatterns: [{ hostname: 'a.example' }, ...more]",
        "remotePatterns: [{ hostname: 'a.example' }].concat(more)",
        "remotePatterns: [{ hostname: host }]",
        "remotePatterns: [{ hostname: 'a.example' + more }]",
        "remotePatterns: [{ ...any, hostname: 'a.example' }]",
        "remotePatterns: hosts",
        "remotePatterns: [any]",
        "domains: hosts",
        "domains: ['a.example', ...more]",
        "// remotePatterns: [{ hostname: 'a.example' }]\n remotePatterns",
        "domains: ['a.example'], ...more",
    ] {
        let said = images(text);
        assert!(!kind(&said).ends_with("credit"), "{text}: {said}");
    }
    for text in [
        "const more = require('./more');\nmodule.exports = more({ images: { domains: ['a.example'] } });",
        "module.exports = { images: { domains: ['a.example'] }, ...more };",
        "import { withX } from 'x';\nexport default withX({ images: { domains: ['a.example'] } });",
    ] {
        let said = config(text);
        assert_eq!(kind(&said), "unknown", "{text}: {said}");
    }
    let two = config(
        "const a = { images: { remotePatterns: [{ hostname: '**' }] } };\nconst b = { images: { remotePatterns: [{ hostname: 'a.example' }] } };\nmodule.exports = live ? b : a;",
    );
    assert_eq!(kind(&two), "unknown", "{two}");
    let changed = config(
        "const a = { images: { domains: ['a.example'] } };\nmodule.exports = a;\nmodule.exports.images = { remotePatterns: hosts };",
    );
    assert_eq!(kind(&changed), "unknown", "{changed}");
    // Next.js matches no host by either of these.
    for none in ["*.", ".**"] {
        let said = images(&format!("remotePatterns: [{{ hostname: '{none}' }}]"));
        assert_eq!(kind(&said), "unknown", "{none}: {said}");
    }
}

#[test]
fn left_out_no_host_is_allowed() {
    let on = files(&[]);
    assert_eq!(kind(&on), "default credit", "{on}");
    for text in [
        "module.exports = { reactStrictMode: true };",
        "// images: { domains: hosts }\nmodule.exports = {};",
        "module.exports = { i18n: { domains: [{ domain: 'a.example' }] } };",
        "import type { NextConfig } from 'next';\nconst c: NextConfig = {};\nexport default c;",
    ] {
        assert_eq!(config(text), on, "{text}");
    }
    // Something else may name some.
    for text in [
        "module.exports = { ...require('./more') };",
        "const withX = require('x');\nmodule.exports = withX({});",
        "module.exports = { images };",
    ] {
        let said = config(text);
        assert_ne!(said, on, "{text}");
        assert_eq!(kind(&said), "unknown", "{text}: {said}");
    }
}

#[test]
fn an_app_whose_own_image_server_is_off_and_a_version_not_read_are_not_assessed() {
    for text in [
        "unoptimized: true, remotePatterns: [{ hostname: '**' }]",
        "loader: 'custom', loaderFile: './l.js', remotePatterns: [{ hostname: '**' }]",
    ] {
        assert_eq!(kind(&images(text)), "unknown", "{text}");
    }
    let export = config(
        "module.exports = { output: 'export', images: { remotePatterns: [{ hostname: '**' }] } };",
    );
    assert_eq!(kind(&export), "unknown", "{export}");
    for next in ["12.3.0", "17.0.0", "latest"] {
        let package = PACKAGE.1.replace("16.0.1", next);
        let said = files(&[("package.json", &package)]);
        assert_eq!(kind(&said), "unknown", "{next}: {said}");
    }
    let two = files(&[
        ("next.config.js", "module.exports = {};"),
        ("next.config.mjs", "export default {};"),
    ]);
    assert_eq!(kind(&two), "unknown", "{two}");
}

#[test]
fn an_app_without_next_js_is_not_spoken_of() {
    let said = all(
        RULE,
        &[
            ("package.json", r#"{"dependencies": {"express": "5.1.0"}}"#),
            (
                "next.config.js",
                "module.exports = { images: { remotePatterns: [{ hostname: '**' }] } };",
            ),
        ],
    );
    assert!(said.is_empty(), "{said:?}");
}
