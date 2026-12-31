//! Flask's session cookie (backlog 0899). What each form does was tried on Flask 3.1.3 and 2.0.3.

use crate::traefik_tests::{all, kind};

const RULE: &str = "cv.flask-session-cookie-secure";
const USES: &str = "from flask import Flask, session\napp = Flask(__name__)\n";

fn with(files: &[(&str, &str)]) -> String {
    let mut files = files.to_vec();
    if !files.iter().any(|(f, _)| *f == "requirements.txt") {
        files.push(("requirements.txt", "Flask==3.1.2\n"));
    }
    let said = all(RULE, &files);
    assert_eq!(said.len(), 1, "{said:?}");
    said[0].clone()
}

/// What is said of an app whose one file ends with `more`.
fn app(more: &str) -> String {
    with(&[("app.py", &format!("{USES}{more}\n"))])
}

fn credited(said: &str) -> bool {
    kind(said).ends_with("credit")
}

#[test]
fn each_way_of_setting_it_on_the_apps_config_is_read() {
    for (on, off) in [
        ("app.config['X'] = True", "app.config['X'] = False"),
        ("app.config.update(X=True)", "app.config.update(X=None)"),
        (
            "app.config.update(\n  A=1,\n  X=True,\n)",
            "app.config.update(\n  A=1,\n  X=False,\n)",
        ),
        (
            "app.config.update({'X': True})",
            "app.config.update({'X': False})",
        ),
        (
            "app.config.from_mapping(X=True)",
            "app.config.from_mapping({'X': False})",
        ),
        (
            "def make():\n  app.config['X'] = True\nmake()",
            "def make():\n  app.config['X'] = False",
        ),
    ] {
        let name = |text: &str| text.replace('X', "SESSION_COOKIE_SECURE");
        assert!(credited(&app(&name(on))), "{on}: {}", app(&name(on)));
        assert!(
            kind(&app(&name(off))) == "finding",
            "{off}: {}",
            app(&name(off))
        );
    }
}

#[test]
fn a_class_or_a_file_of_settings_counts_as_on_only_when_the_app_loads_it() {
    let class = "class Prod:\n  SESSION_COOKIE_SECURE = True\n";
    for (load, is) in [
        ("app.config.from_object(Prod)", true),
        ("app.config.from_object(Prod())", true),
        ("app.config.from_object('app.Prod')", true),
        (
            "class Live(Prod):\n  A = 1\napp.config.from_object(Live)",
            true,
        ),
        // Another one is loaded, or none, or one named when the app starts, or only on one way of running.
        ("", false),
        ("class Dev:\n  A = 1\napp.config.from_object(Dev)", false),
        ("app.config.from_object(MODES[mode])", false),
        ("app.config.from_object(f'app.{mode}')", false),
        ("if mode:\n  app.config.from_object(Prod)", false),
        ("print('app.config.from_object(Prod)')", false),
    ] {
        let said = app(&format!("{class}{load}"));
        assert_eq!(credited(&said), is, "{load}: {said}");
        assert!(is || kind(&said) == "unknown", "{load}: {said}");
    }
    let settings = ("config.py", "SESSION_COOKIE_SECURE = True\n");
    for (load, is) in [
        ("app.config.from_object('config')", true),
        ("app.config.from_pyfile('config.py')", true),
        ("app.config.from_object('other')", false),
        ("app.config.from_pyfile('settings.cfg')", false),
    ] {
        let said = with(&[settings, ("app.py", &format!("{USES}{load}\n"))]);
        assert_eq!(credited(&said), is, "{load}: {said}");
    }
}

/// Made to look set, and turned away (ADR-169).
#[test]
fn what_only_looks_set_is_never_a_credit() {
    for text in [
        "# app.config['SESSION_COOKIE_SECURE'] = True",
        "'''\napp.config['SESSION_COOKIE_SECURE'] = True\n'''",
        "print(\"app.config['SESSION_COOKIE_SECURE'] = True\")",
        "if live:\n  app.config['SESSION_COOKIE_SECURE'] = True",
        "if live: app.config['SESSION_COOKIE_SECURE'] = True",
        "for a in b:\n  app.config['SESSION_COOKIE_SECURE'] = True",
        "def dev_app():\n  app.config['SESSION_COOKIE_SECURE'] = True",
        "app.config['SESSION_COOKIE_SECURE'] = True if live else False",
        "app.config['SESSION_COOKIE_SECURE'] = 'False'",
        "app.config['SESSION_COOKIE_SECURE'] = 0",
        "app.config['SESSION_COOKIE_SECURE'] = os.environ.get('S', True)",
        "app.config['SESSION_COOKIE_SECURE'] == True",
        "app.config['REMEMBER_COOKIE_SECURE'] = True",
        "app.config['session_cookie_secure'] = True",
        "other['SESSION_COOKIE_SECURE'] = True",
        "def never():\n  app.config['SESSION_COOKIE_SECURE'] = True",
        "@app.cli.command()\ndef once():\n  app.config['SESSION_COOKIE_SECURE'] = True\nonce",
        "app.config['SESSION_COOKIE_SECURE'] = True\ndel app.config['SESSION_COOKIE_SECURE']",
        "app.config['SESSION_COOKIE_SECURE'] = True\napp.config.pop('SESSION_COOKIE_SECURE')",
        "app.config['SESSION_COOKIE_SECURE'] = True\napp.config = other",
        "app.config['SESSION_COOKIE_SECURE'] = True\nother = Flask('other')",
        "app.config['SESSION_COOKIE_SECURE'] = True\napp.config['SESSION_COOKIE_SECURE'] = False",
        "app.config['SESSION_COOKIE_SECURE'] = True\napp.config.from_prefixed_env()",
        "app.config['SESSION_COOKIE_SECURE'] = True\napp.config.from_envvar('S')",
        "app.config['SESSION_COOKIE_SECURE'] = True\napp.config.update(**more)",
        "app.config['SESSION_COOKIE_SECURE'] = True\napp.config[name] = value",
        "app.config['SESSION_COOKIE_SECURE'] = True\napp.config.setdefault('SESSION_COOKIE_SECURE', x)",
    ] {
        let said = app(text);
        assert!(!credited(&said), "{text}: {said}");
    }
}

#[test]
fn left_out_it_is_a_finding_where_the_session_is_used() {
    let unset = app("app.secret_key = key");
    assert!(kind(&unset) == "default finding", "{unset}");
    for uses in [
        "from flask import (\n  Flask,\n  flash,\n)\n",
        "import flask\nflask.session['a'] = 1\n",
        "from flask_login import LoginManager\n",
        "import flask_wtf\n",
    ] {
        let said = with(&[("app.py", uses)]);
        assert!(kind(&said) == "default finding", "{uses}: {said}");
    }
    // Nothing here is known to send the cookie, or something may set it.
    for text in [
        "from flask import Flask\napp = Flask('a')\nsession = 1\n",
        "from flask import Flask, session\nfrom flask_talisman import Talisman\nTalisman(app)\n",
        "from flask import Flask, session\napp.session_interface = Mine()\n",
        "from flask import Flask, session\napp.config.from_envvar('S')\n",
        "from flask import Flask, session\napp.config['SESSION_COOKIE_PARTITIONED'] = True\n",
    ] {
        let said = with(&[("app.py", text)]);
        assert!(kind(&said) == "unknown", "{text}: {said}");
    }
}

#[test]
fn a_version_not_read_or_a_file_not_read_is_not_assessed() {
    for deps in ["Flask\n", "Flask>=3.0\n", "Flask==1.1.4\n", "Flask==4.0\n"] {
        let said = with(&[("requirements.txt", deps), ("app.py", USES)]);
        assert!(kind(&said) == "unknown", "{deps}: {said}");
    }
    let said = with(&[
        ("app.py", USES),
        ("more.py", "app.config['SESSION_COOKIE_SECURE'] = 'a\n"),
    ]);
    assert!(kind(&said) == "unknown", "{said}");
    // No Flask, or only a package named like it.
    for deps in ["Django==5.2\n", "flask-login==0.6\n"] {
        let said = all(RULE, &[("requirements.txt", deps), ("app.py", USES)]);
        assert!(said.is_empty(), "{deps}: {said:?}");
    }
    // Test code sets what it likes.
    let said = with(&[
        ("app.py", USES),
        (
            "tests/test_app.py",
            "app.config['SESSION_COOKIE_SECURE'] = True\n",
        ),
    ]);
    assert!(kind(&said) == "default finding", "{said}");
}
