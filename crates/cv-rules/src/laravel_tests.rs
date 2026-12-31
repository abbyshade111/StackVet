//! `APP_DEBUG` (backlog 0899). What Laravel makes of each value was tried on Laravel 12.

use crate::traefik_tests::{all, kind};

const RULE: &str = "cv.laravel-app-debug";
const COMPOSER: (&str, &str) = (
    "composer.json",
    r#"{"require": {"php": "^8.2", "laravel/framework": "^12.0"}}"#,
);
const USUAL: &str = "'debug' => (bool) env('APP_DEBUG', false),";

fn settings(line: &str) -> String {
    format!("<?php\nreturn [\n    'name' => env('APP_NAME', 'Laravel'),\n    {line}\n];\n")
}

fn compose(environment: &str) -> String {
    format!("services:\n  web:\n    image: shop/web:1\n{environment}")
}

fn kinds(files: &[(&str, &str)]) -> Vec<String> {
    let mut files = files.to_vec();
    if !files.iter().any(|(f, _)| f.ends_with("composer.json")) {
        files.push(COMPOSER);
    }
    all(RULE, &files)
        .iter()
        .map(|s| kind(s).to_owned())
        .collect()
}

/// What is said of a container given `value`, in an app whose settings are the usual ones.
fn given(value: &str) -> Vec<String> {
    let compose = compose(&format!("    environment:\n      APP_DEBUG: {value}\n"));
    kinds(&[
        ("config/app.php", &settings(USUAL)),
        ("compose.yaml", &compose),
    ])
}

#[test]
fn a_containers_value_is_read_as_laravel_reads_it() {
    for off in [
        "'false'",
        "'False'",
        "'(false)'",
        "'0'",
        "''",
        "'null'",
        "'empty'",
        "'\"\"'",
    ] {
        assert_eq!(given(off), ["credit"], "{off}");
    }
    for on in [
        "'true'",
        "'1'",
        "'no'",
        "'off'",
        "'(true)'",
        "' false'",
        "'\"false\"'",
    ] {
        assert_eq!(given(on), ["finding"], "{on}");
    }
    assert_eq!(given("${APP_DEBUG:-false}"), ["unknown"]);
}

#[test]
fn a_dockerfiles_value_counts_and_the_containers_is_over_it() {
    let app = settings(USUAL);
    let build = |environment: &str| format!("services:\n  web:\n    build: .\n{environment}");
    let dockerfile = (
        "Dockerfile",
        "FROM php:8.3-apache\nENV APP_DEBUG=true\nCOPY . /app\nUSER www-data\n",
    );
    let files = |compose: &str| {
        kinds(&[
            ("config/app.php", &app),
            dockerfile,
            ("compose.yaml", compose),
        ])
    };
    assert_eq!(files(&build("")), ["finding"]);
    let escaped = dockerfile.1.replace("true", r#""\"\"""#);
    let said = kinds(&[("config/app.php", &app), ("Dockerfile", &escaped)]);
    assert_eq!(said, ["unknown"]);
    assert_eq!(
        files(&build("    environment:\n      APP_DEBUG: 'false'\n")),
        ["credit"]
    );
}

/// Nothing given is never the safe default: a `.env` file on the server usually turns it on or off (ADR-169).
#[test]
fn left_out_it_is_not_assessed() {
    let app = settings(USUAL);
    assert_eq!(kinds(&[("config/app.php", &app)]), ["unknown"]);
    assert_eq!(
        kinds(&[("config/app.php", &app), ("compose.yaml", &compose(""))]),
        ["unknown"]
    );
    assert_eq!(kinds(&[]), ["unknown"]);
    for fallback in [
        "'debug' => env('APP_DEBUG'),",
        "'debug' => env('APP_DEBUG', true),",
    ] {
        assert_eq!(
            kinds(&[("config/app.php", &settings(fallback))]),
            ["unknown"],
            "{fallback}"
        );
    }
}

#[test]
fn a_value_written_in_the_settings_counts_and_the_variable_then_does_not() {
    assert_eq!(
        kinds(&[("config/app.php", &settings("'debug' => true,"))]),
        ["finding"]
    );
    assert_eq!(
        kinds(&[("config/app.php", &settings("'debug' => false,"))]),
        ["credit"]
    );
    let on = settings("'debug' => true,");
    let off = compose("    environment:\n      APP_DEBUG: 'false'\n");
    assert_eq!(
        kinds(&[("config/app.php", &on), ("compose.yaml", &off)]),
        ["finding"]
    );
}

/// Made to look off, and turned away (ADR-169).
#[test]
fn what_only_looks_off_is_never_a_credit() {
    let off = compose("    environment:\n      APP_DEBUG: 'false'\n");
    for line in [
        "// 'debug' => env('APP_DEBUG', false),",
        "'debug' => env('DEBUG', false),",
        "'debug' => env('APP_DEBUG', false) || true,",
        "'debug' => ! env('APP_DEBUG', false),",
        "'debug' => env('APP_ENV') !== 'production',",
        "'more' => ['debug' => false],",
        "'debug' => false, 'debug' => env('X'),",
        "'debug' => $debug,",
    ] {
        let said = kinds(&[("config/app.php", &settings(line)), ("compose.yaml", &off)]);
        assert_eq!(said, ["unknown"], "{line}");
    }
    // Which of two apps it runs is not in the files.
    let said = kinds(&[
        ("a/composer.json", COMPOSER.1),
        ("a/config/app.php", &settings(USUAL)),
        ("b/composer.json", COMPOSER.1),
        (
            "b/config/app.php",
            &settings("'debug' => env('B_DEBUG', true),"),
        ),
        ("compose.yaml", &off),
    ]);
    assert_eq!(
        said,
        ["unknown"],
        "the container, and nothing of either app"
    );
}

#[test]
fn an_app_that_is_not_laravels_is_not_spoken_of() {
    let compose = compose("    environment:\n      APP_DEBUG: 'true'\n");
    let said = kinds(&[
        (
            "composer.json",
            r#"{"require": {"symfony/console": "^7.0"}}"#,
        ),
        ("compose.yaml", &compose),
    ]);
    assert!(said.is_empty(), "{said:?}");
}
