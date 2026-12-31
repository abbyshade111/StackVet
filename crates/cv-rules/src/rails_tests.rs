//! `config.force_ssl` (backlog 0899). What each form does was tried on Rails 8.1.0 and 7.0.8.

use crate::traefik_tests::{all, kind};

const RULE: &str = "cv.rails-force-ssl";
const APPLICATION: (&str, &str) = (
    "config/application.rb",
    "module Shop\n  class Application < Rails::Application\n    config.load_defaults 8.0\n  end\nend\n",
);
const LOCK: (&str, &str) = (
    "Gemfile.lock",
    "GEM\n  specs:\n    rails (8.0.1)\n      actionpack (= 8.0.1)\n",
);

fn files(more: &[(&str, &str)]) -> String {
    let mut files = more.to_vec();
    for file in [APPLICATION, LOCK] {
        if !files.iter().any(|(f, _)| *f == file.0) {
            files.push(file);
        }
    }
    let said = all(RULE, &files);
    assert_eq!(said.len(), 1, "{said:?}");
    said[0].clone()
}

fn production(lines: &str) -> String {
    format!("Rails.application.configure do\n{lines}\nend\n")
}

fn app(lines: &str) -> String {
    files(&[("config/environments/production.rb", &production(lines))])
}

#[test]
fn on_off_and_left_out() {
    for (lines, is) in [
        ("  config.force_ssl = true", "credit"),
        (
            "  config.force_ssl = true # always\n  config.eager_load = true",
            "credit",
        ),
        (
            "  config.assume_ssl = true\n  config.force_ssl = true",
            "credit",
        ),
        ("  config.force_ssl = false", "finding"),
        ("  config.force_ssl = nil", "finding"),
        (
            "  config.force_ssl = true\n  config.force_ssl = false",
            "finding",
        ),
        ("  config.eager_load = true", "default finding"),
        ("  # config.force_ssl = true", "default finding"),
    ] {
        let said = app(lines);
        assert_eq!(kind(&said), is, "{lines}: {said}");
    }
}

/// Made to look on, and turned away (ADR-169).
#[test]
fn what_only_looks_on_is_never_a_credit() {
    for lines in [
        "=begin\nconfig.force_ssl = true\n=end",
        "  puts 'config.force_ssl = true'",
        "  config.force_ssl = true if ENV['SSL']",
        "  config.force_ssl = true unless local",
        "  if ENV['SSL']\n    config.force_ssl = true\n  end",
        "  unless x\n    a\n  else\n    config.force_ssl = true\n  end",
        "  config.after_initialize do\n    config.force_ssl = true\n  end",
        "  config.force_ssl = ENV['SSL']",
        "  config.force_ssl = ENV.fetch('SSL', true)",
        "  config.force_ssl = 'false'",
        "  config.force_ssl ||= true",
        "  config.force_ssl = true\n  config.ssl_options = { hsts: false }",
        "  config.force_ssl = true\n  config.ssl_options = { secure_cookies: false }",
        "  config.force_ssl = true\n  config.ssl_options = { redirect: false }",
        "  config.force_ssl = true\n  config.ssl_options = { redirect: { exclude: x }, hsts: false }",
        "  config.force_ssl = true\n  config.ssl_options = options",
        "  config.x.force_ssl = true",
        "  config.force_ssl == true",
        "  config.force_ssl = true\n  require_relative 'more'",
    ] {
        let said = app(lines);
        assert!(!kind(&said).ends_with("credit"), "{lines}: {said}");
    }
    let on = production("  config.force_ssl = true");
    for more in [
        (
            "config/initializers/ssl.rb",
            "Rails.application.config.force_ssl = false\n",
        ),
        (
            "config/initializers/ssl.rb",
            "Rails.application.config.ssl_options = { hsts: false }\n",
        ),
    ] {
        let said = files(&[("config/environments/production.rb", &on), more]);
        assert_eq!(kind(&said), "unknown", "{more:?}: {said}");
    }
    // Another environment's settings are not production's.
    let off = production("  config.eager_load = true");
    let said = files(&[
        ("config/environments/production.rb", &off),
        ("config/environments/staging.rb", &on),
    ]);
    assert_eq!(kind(&said), "default finding", "{said}");
}

#[test]
fn what_leaves_a_part_out_of_the_redirect_keeps_the_credit() {
    let said = app(
        "  config.force_ssl = true\n  config.ssl_options = { redirect: { exclude: ->(request) { request.path == \"/up\" } } }",
    );
    assert_eq!(kind(&said), "credit", "{said}");
}

#[test]
fn application_rb_counts_and_productions_own_file_is_over_it() {
    let with = |own: &str, production_says: &str| {
        let own = APPLICATION.1.replace("load_defaults 8.0", own);
        files(&[
            ("config/application.rb", &own),
            (
                "config/environments/production.rb",
                &production(production_says),
            ),
        ])
    };
    assert_eq!(kind(&with("force_ssl = true", "")), "credit");
    assert_eq!(
        kind(&with("force_ssl = true", "  config.force_ssl = false")),
        "finding"
    );
    assert_eq!(
        kind(&with(
            "force_ssl = !Rails.env.test?",
            "  config.force_ssl = true"
        )),
        "credit"
    );
    assert_eq!(kind(&with("force_ssl = !Rails.env.test?", "")), "unknown");
    // Its options hold for production too.
    let options = with("ssl_options = { hsts: false }", "  config.force_ssl = true");
    assert_eq!(kind(&options), "unknown", "{options}");
}

#[test]
fn something_else_may_send_requests_on() {
    let off = production("  config.eager_load = true");
    for own in [
        "middleware.use Rack::SslEnforcer",
        "middleware.insert_before 0, ActionDispatch::SSL",
    ] {
        let own = APPLICATION.1.replace("load_defaults 8.0", own);
        let said = files(&[
            ("config/application.rb", &own),
            ("config/environments/production.rb", &off),
        ]);
        assert_eq!(kind(&said), "unknown", "{own}: {said}");
    }
}

#[test]
fn a_version_or_a_file_that_is_not_known_is_not_assessed() {
    let off = production("  config.eager_load = true");
    let production = ("config/environments/production.rb", off.as_str());
    for (lock, is) in [
        ("GEM\n  specs:\n    rails (5.2.8)\n", "unknown"),
        ("GEM\n  specs:\n    rails (9.0.0)\n", "unknown"),
        // Only what another package asks for.
        ("GEM\n  specs:\n      rails (8.0.1)\n", "unknown"),
        ("GEM\n  specs:\n    rails (7.0.8)\n", "default finding"),
    ] {
        let said = files(&[production, ("Gemfile.lock", lock)]);
        assert_eq!(kind(&said), is, "{lock}: {said}");
    }
    let said = all(
        RULE,
        &[
            APPLICATION,
            production,
            ("Gemfile", "gem \"rails\", \"~> 8.0.1\"\n"),
        ],
    );
    assert_eq!(kind(&said[0]), "default finding", "{said:?}");
    // No production.rb.
    assert_eq!(kind(&files(&[])), "unknown");
    // One whose blocks do not close as it reads.
    let said = files(&[(
        "config/environments/production.rb",
        "config.force_ssl = true\nend\n",
    )]);
    assert_eq!(kind(&said), "unknown", "{said}");
    // Ruby that is no Rails app.
    let said = all(
        RULE,
        &[("config/application.rb", "config.force_ssl = false\n")],
    );
    assert!(said.is_empty(), "{said:?}");
}

#[test]
fn two_apps_in_one_folder_are_each_judged_by_their_own_files() {
    let on = production("  config.force_ssl = true");
    let off = production("  config.force_ssl = false");
    let said = all(
        RULE,
        &[
            ("a/config/application.rb", APPLICATION.1),
            ("a/config/environments/production.rb", &on),
            ("b/config/application.rb", APPLICATION.1),
            ("b/config/environments/production.rb", &off),
        ],
    );
    let kinds: Vec<&str> = said.iter().map(|s| kind(s)).collect();
    assert_eq!(kinds, ["credit", "finding"], "{said:?}");
    assert!(
        said[1].contains("b/config/environments/production.rb"),
        "{said:?}"
    );
}
