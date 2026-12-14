//! The joins (backlog 0733): each with both layers given, with the safe setting, and with each layer missing, which
//! must say not assessed and never pass.

use crate::defaults::Table;
use crate::joins::{PROXY_HEADER_OPEN_PORT, SECRET_KEY_FALLBACK, fallback_read};
use crate::outcome::{Assessed, Outcome};
use crate::{Checked, check};

fn run(test: &str, files: &[(&str, &str)]) -> Checked {
    let root =
        sv_frameworks::scratch::Scratch::unmade(format!("cv-joins-{test}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    for (path, text) in files {
        let path = root.join(path);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }
    let checked = check(&root, &Table::load().unwrap());
    let _ = std::fs::remove_dir_all(&root);
    checked
}

fn of<'a>(checked: &'a Checked, rule: &str) -> Vec<&'a Assessed> {
    checked
        .assessed
        .iter()
        .filter(|a| a.rule_id == rule)
        .collect()
}

const TRUSTS: (&str, &str) = (
    "web/settings.py",
    "import os\nDEBUG = False\nSECURE_PROXY_SSL_HEADER = (\"HTTP_X_FORWARDED_PROTO\", \"https\")\n",
);
const DOCKERFILE: (&str, &str) = (
    "Dockerfile",
    "FROM python:3.13-slim\nUSER app\nCMD [\"gunicorn\", \"web.wsgi\"]\n",
);

fn compose(service: &str) -> (&'static str, String) {
    (
        "compose.yaml",
        format!("services:\n  web:\n    build: .\n{service}"),
    )
}

fn proxy(test: &str, service: &str) -> Vec<Assessed> {
    let (name, text) = compose(service);
    let checked = run(test, &[TRUSTS, DOCKERFILE, (name, &text)]);
    of(&checked, PROXY_HEADER_OPEN_PORT.id)
        .into_iter()
        .cloned()
        .collect()
}

fn only(found: &[Assessed]) -> &Outcome {
    assert_eq!(found.len(), 1, "one assessment: {found:#?}");
    &found[0].outcome
}

#[test]
fn a_trusted_proxy_header_with_the_port_published_on_every_address_is_a_finding() {
    for (ports, line) in [
        ("    ports:\n      - \"8000:8000\"\n", 5),
        ("    ports:\n      - \"8000\"\n", 5),
        ("    ports:\n      - \"0.0.0.0:8000:8000\"\n", 5),
        (
            "    ports:\n      - target: 8000\n        published: 8000\n",
            5,
        ),
        ("    ports:\n      - \"10.0.0.5:8000:8000\"\n", 5),
    ] {
        let found = proxy("proxy-open", ports);
        match only(&found) {
            Outcome::Joined { at, found: value } => {
                assert_eq!(
                    (at.file.as_str(), at.line),
                    ("compose.yaml", line),
                    "{ports}"
                );
                assert!(
                    value.contains("SECURE_PROXY_SSL_HEADER set in web/settings.py line 3"),
                    "{value}"
                );
            }
            other => panic!("{ports}: {other:?}"),
        }
    }
}

#[test]
fn the_port_published_only_on_the_host_itself_or_not_at_all_is_credited() {
    for ports in [
        "    ports:\n      - \"127.0.0.1:8000:8000\"\n",
        "    ports:\n      - \"[::1]:8000:8000\"\n",
        "    ports:\n      - target: 8000\n        host_ip: 127.0.0.1\n",
        "    expose:\n      - \"8000\"\n",
    ] {
        let found = proxy("proxy-closed", ports);
        assert!(
            matches!(only(&found), Outcome::JoinHolds { .. }),
            "{ports}: {found:#?}"
        );
    }
}

#[test]
fn a_port_left_to_the_shell_or_the_host_s_own_network_is_not_assessed() {
    for service in [
        "    ports:\n      - \"${BIND}:8000:8000\"\n",
        "    ports:\n      - \"${PORT:-8000}:8000\"\n",
        "    network_mode: host\n",
    ] {
        let found = proxy("proxy-unread", service);
        assert!(
            matches!(only(&found), Outcome::Unknown { .. }),
            "{service}: {found:#?}"
        );
    }
}

#[test]
fn with_either_layer_missing_the_proxy_join_is_not_assessed_or_not_asked() {
    // No compose file: Django's side alone.
    let checked = run("proxy-no-compose", &[TRUSTS, DOCKERFILE]);
    let found: Vec<Assessed> = of(&checked, PROXY_HEADER_OPEN_PORT.id)
        .into_iter()
        .cloned()
        .collect();
    assert!(
        matches!(only(&found), Outcome::Unknown { why } if why.contains("no compose service")),
        "{found:#?}"
    );

    // A compose service built from somewhere else, or run from an image: not tied to these settings.
    for service in [
        "  web:\n    build: ./other\n    ports:\n      - \"8000:8000\"\n",
        "  web:\n    image: python:3.13\n    ports:\n      - \"8000:8000\"\n",
    ] {
        let text = format!("services:\n{service}");
        let checked = run("proxy-not-tied", &[TRUSTS, ("compose.yaml", &text)]);
        let found: Vec<Assessed> = of(&checked, PROXY_HEADER_OPEN_PORT.id)
            .into_iter()
            .cloned()
            .collect();
        assert!(
            matches!(only(&found), Outcome::Unknown { .. }),
            "{service}: {found:#?}"
        );
    }

    // Django trusting no header: nothing to join, whatever compose publishes.
    let (name, text) = compose("    ports:\n      - \"8000:8000\"\n");
    for settings in ["DEBUG = False\n", "SECURE_PROXY_SSL_HEADER = None\n"] {
        let checked = run(
            "proxy-not-trusted",
            &[("web/settings.py", settings), (name, &text)],
        );
        assert!(
            of(&checked, PROXY_HEADER_OPEN_PORT.id).is_empty(),
            "{settings}"
        );
    }
}

#[test]
fn a_settings_folder_under_a_build_context_is_tied_to_that_service_only() {
    let text = "services:\n  api:\n    build: ./api\n    ports:\n      - \"8000:8000\"\n  other:\n    build: ./other\n    ports:\n      - \"9000:9000\"\n";
    let checked = run(
        "proxy-context",
        &[("api/proj/settings.py", TRUSTS.1), ("compose.yaml", text)],
    );
    let found = of(&checked, PROXY_HEADER_OPEN_PORT.id);
    assert_eq!(found.len(), 1, "{found:#?}");
    assert!(found[0].unit.contains("`api`"), "{}", found[0].unit);
    assert!(matches!(found[0].outcome, Outcome::Joined { .. }));
}

// ---- SECRET_KEY ---------------------------------------------------------------------------------------------------

/// Built at run time, so nothing committed looks like a key.
fn written_value() -> String {
    ["written", "in", "the", "code"].join("-")
}

fn falls_back() -> String {
    format!(
        "import os\nSECRET_KEY = os.environ.get(\"DJANGO_SECRET_KEY\", \"{}\")\n",
        written_value()
    )
}

fn key_join(test: &str, service: &str, dockerfile: &str) -> Vec<Assessed> {
    let (name, text) = compose(service);
    let settings = falls_back();
    let checked = run(
        test,
        &[
            ("web/settings.py", &settings),
            ("Dockerfile", dockerfile),
            (name, &text),
        ],
    );
    of(&checked, SECRET_KEY_FALLBACK.id)
        .into_iter()
        .cloned()
        .collect()
}

#[test]
fn a_secret_key_fallback_no_layer_overrides_is_a_finding_that_never_shows_the_value() {
    let found = key_join(
        "secret-unset",
        "    environment:\n      DEBUG: \"0\"\n",
        DOCKERFILE.1,
    );
    match only(&found) {
        Outcome::Joined { at, found: value } => {
            assert_eq!((at.file.as_str(), at.line), ("web/settings.py", 2));
            assert!(value.contains("DJANGO_SECRET_KEY"), "{value}");
            assert!(
                !value.contains(&written_value()),
                "the value itself was shown: {value}"
            );
        }
        other => panic!("{other:?}"),
    }
    assert!(!format!("{found:?}").contains(&written_value()));
}

#[test]
fn the_variable_set_by_compose_or_the_dockerfile_is_credited() {
    let found = key_join(
        "secret-compose",
        "    environment:\n      DJANGO_SECRET_KEY: from-the-vault\n",
        DOCKERFILE.1,
    );
    assert!(
        matches!(only(&found), Outcome::JoinHolds { .. }),
        "{found:#?}"
    );
    let found = key_join(
        "secret-list",
        "    environment:\n      - DJANGO_SECRET_KEY=from-the-vault\n",
        DOCKERFILE.1,
    );
    assert!(
        matches!(only(&found), Outcome::JoinHolds { .. }),
        "{found:#?}"
    );
    let found = key_join(
        "secret-dockerfile",
        "",
        "FROM python:3.13-slim\nENV DJANGO_SECRET_KEY=set-at-build\nUSER app\n",
    );
    assert!(
        matches!(only(&found), Outcome::JoinHolds { at, .. } if at.file == "Dockerfile"),
        "{found:#?}"
    );
}

#[test]
fn a_layer_cv_cannot_read_in_full_makes_the_secret_join_not_assessed() {
    for service in [
        "    environment:\n      - DJANGO_SECRET_KEY\n",
        "    environment:\n      DJANGO_SECRET_KEY: ${KEY}\n",
        "    env_file: .env.production\n",
    ] {
        let found = key_join("secret-unread", service, DOCKERFILE.1);
        assert!(
            matches!(only(&found), Outcome::Unknown { .. }),
            "{service}: {found:#?}"
        );
    }
    // Built from a Dockerfile that is not there.
    let (name, text) = (
        "compose.yaml",
        "services:\n  web:\n    build:\n      context: .\n      dockerfile: docker/Missing\n",
    );
    let settings = falls_back();
    let checked = run(
        "secret-no-dockerfile",
        &[("web/settings.py", &settings), (name, text)],
    );
    let found: Vec<Assessed> = of(&checked, SECRET_KEY_FALLBACK.id)
        .into_iter()
        .cloned()
        .collect();
    assert!(
        matches!(only(&found), Outcome::Unknown { .. }),
        "{found:#?}"
    );
}

#[test]
fn with_no_layer_that_runs_it_the_secret_join_is_not_assessed() {
    let settings = falls_back();
    let checked = run(
        "secret-no-compose",
        &[("web/settings.py", &settings), DOCKERFILE],
    );
    let found: Vec<Assessed> = of(&checked, SECRET_KEY_FALLBACK.id)
        .into_iter()
        .cloned()
        .collect();
    assert!(
        matches!(only(&found), Outcome::Unknown { .. }),
        "{found:#?}"
    );
}

#[test]
fn only_a_written_non_empty_fallback_is_this_join() {
    assert_eq!(
        fallback_read("os.environ.get(\"K\", \"v\")").as_deref(),
        Some("K")
    );
    assert_eq!(fallback_read("os.getenv('K', 'v')").as_deref(), Some("K"));
    for not_it in [
        "os.environ[\"K\"]",
        "os.environ.get(\"K\")",
        "os.environ.get(\"K\", \"\")",
        "os.environ.get(\"K\", DEFAULT)",
        "\"a value written outright\"",
        "env(\"K\")",
    ] {
        assert_eq!(fallback_read(not_it), None, "{not_it}");
    }
    let (name, text) = compose("");
    let checked = run(
        "secret-not-fallback",
        &[
            (
                "web/settings.py",
                "import os\nSECRET_KEY = os.environ[\"DJANGO_SECRET_KEY\"]\n",
            ),
            DOCKERFILE,
            (name, &text),
        ],
    );
    assert!(of(&checked, SECRET_KEY_FALLBACK.id).is_empty());
}

#[test]
fn a_join_finds_with_its_citation_and_never_credits_its_requirement() {
    // Both joins hold: the port is only on the host, and compose sets the key. Neither is a credit: one way in being
    // closed does not show the header cannot be overridden (V4.1.3), or that a vault keeps the key (V13.3.1).
    let settings = format!("{}{}", TRUSTS.1, falls_back().replace("import os\n", ""));
    let (name, text) = compose(
        "    ports:\n      - \"127.0.0.1:8000:8000\"\n    environment:\n      DJANGO_SECRET_KEY: from-the-vault\n",
    );
    let held = run(
        "join-holds",
        &[("web/settings.py", &settings), DOCKERFILE, (name, &text)],
    );
    assert_eq!(
        of(&held, PROXY_HEADER_OPEN_PORT.id).len() + of(&held, SECRET_KEY_FALLBACK.id).len(),
        2,
        "the setup: both joins were asked"
    );
    let joins = [PROXY_HEADER_OPEN_PORT.id, SECRET_KEY_FALLBACK.id];
    assert!(
        held.evidence
            .verified
            .iter()
            .all(|v| !joins.contains(&v.check_id.as_str())),
        "a join was credited: {:#?}",
        held.evidence.verified
    );
    assert!(
        held.evidence
            .findings
            .iter()
            .all(|f| !joins.contains(&f.rule_id.as_str()))
    );

    // Both found: each a finding with its citation.
    let (name, text) = compose("    ports:\n      - \"8000:8000\"\n");
    let found = run(
        "join-finds",
        &[("web/settings.py", &settings), DOCKERFILE, (name, &text)],
    );
    for (id, cited) in [
        (PROXY_HEADER_OPEN_PORT.id, "V4.1.3"),
        (SECRET_KEY_FALLBACK.id, "V13.3.1"),
    ] {
        let f = found
            .evidence
            .findings
            .iter()
            .find(|f| f.rule_id == id)
            .unwrap_or_else(|| panic!("no finding for {id}"));
        assert_eq!(f.requirement_ids, vec![cited.to_owned()]);
        assert!(
            f.description
                .starts_with("compose service `web` in compose.yaml: "),
            "{}",
            f.description
        );
    }
}

// ---- Flexible SSL under Django's HSTS (join 3) --------------------------------------------------------------------

mod flexible {
    use crate::Folder;
    use crate::joins::{Behind, FLEXIBLE_UNDER_HSTS, flexible_under_hsts};
    use crate::outcome::{Evidence, Outcome};

    const SENDS_HSTS: &str = "SECURE_HSTS_SECONDS = 31_536_000\nSECURE_PROXY_SSL_HEADER = (\"HTTP_X_FORWARDED_PROTO\", \"https\")\n";

    /// A test's name, the settings file's text, the zone's mode, and what the zone sends requests on to.
    type Case<'a> = (&'a str, Option<&'a str>, Option<&'a str>, Behind);
    /// A case that settles with no finding, and words its answer must hold.
    type Safe<'a> = (&'a str, Option<&'a str>, Option<&'a str>, Behind, &'a str);

    fn settings(test: &str, text: Option<&str>) -> Folder {
        let root = sv_frameworks::scratch::Scratch::unmade(format!(
            "cv-join3-{test}-{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("web")).unwrap();
        if let Some(text) = text {
            std::fs::write(root.join("web/settings.py"), text).unwrap();
        } else {
            std::fs::write(root.join("README.md"), "an app\n").unwrap();
        }
        let folder = Folder::read(&root);
        let _ = std::fs::remove_dir_all(&root);
        folder
    }

    fn join(test: &str, text: Option<&str>, mode: Option<&str>, behind: Behind) -> Outcome {
        flexible_under_hsts(&settings(test, text), "stackvet.dev", mode, &behind).outcome
    }

    #[test]
    fn flexible_with_a_server_under_django_s_hsts_is_a_finding_at_the_hsts_line() {
        match join(
            "finds",
            Some(SENDS_HSTS),
            Some("flexible"),
            Behind::Servers(2),
        ) {
            Outcome::Joined { found, at } => {
                assert_eq!((at.file.as_str(), at.line), ("web/settings.py", 1));
                assert!(
                    found.contains("Flexible, with 2 proxied DNS records to a server"),
                    "{found}"
                );
                assert!(
                    found.contains("SECURE_PROXY_SSL_HEADER (web/settings.py line 2)"),
                    "{found}"
                );
            }
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn any_one_side_read_and_safe_settles_it_with_no_finding() {
        let cases: [Safe; 6] = [
            (
                "full",
                Some(SENDS_HSTS),
                Some("full"),
                Behind::Servers(1),
                "not Flexible",
            ),
            (
                "no-server",
                Some(SENDS_HSTS),
                Some("flexible"),
                Behind::Nothing,
                "no plain leg",
            ),
            (
                "hsts-unset",
                Some("SECURE_PROXY_SSL_HEADER = (\"HTTP_X_FORWARDED_PROTO\", \"https\")\n"),
                Some("flexible"),
                Behind::Servers(1),
                "SECURE_HSTS_SECONDS is not set",
            ),
            (
                "hsts-zero",
                Some(
                    "SECURE_HSTS_SECONDS = 0\nSECURE_PROXY_SSL_HEADER = (\"HTTP_X_FORWARDED_PROTO\", \"https\")\n",
                ),
                Some("flexible"),
                Behind::Servers(1),
                "is 0",
            ),
            (
                "proxy-unset",
                Some("SECURE_HSTS_SECONDS = 3600\n"),
                Some("flexible"),
                Behind::Servers(1),
                "SECURE_PROXY_SSL_HEADER is not set",
            ),
            (
                "proxy-none",
                Some("SECURE_HSTS_SECONDS = 3600\nSECURE_PROXY_SSL_HEADER = None\n"),
                Some("flexible"),
                Behind::Servers(1),
                "is None",
            ),
        ];
        for (test, text, mode, behind, says) in cases {
            match join(test, text, mode, behind) {
                Outcome::JoinHolds { said, .. } => assert!(said.contains(says), "{test}: {said}"),
                other => panic!("{test}: {other:?}"),
            }
        }
        // One certain side settles it, even with another not read.
        assert!(matches!(
            join(
                "full-dns-unknown",
                Some(SENDS_HSTS),
                Some("full"),
                Behind::NotKnown("refused".into())
            ),
            Outcome::JoinHolds { .. }
        ));
    }

    #[test]
    fn a_side_not_read_is_not_assessed_never_a_pass() {
        let cases: [Case; 4] = [
            ("mode-unread", Some(SENDS_HSTS), None, Behind::Servers(1)),
            (
                "dns-unread",
                Some(SENDS_HSTS),
                Some("flexible"),
                Behind::NotKnown("the zone's DNS records were not read".into()),
            ),
            (
                "hsts-from-env",
                Some(
                    "SECURE_HSTS_SECONDS = int(os.environ[\"HSTS\"])\nSECURE_PROXY_SSL_HEADER = (\"HTTP_X_FORWARDED_PROTO\", \"https\")\n",
                ),
                Some("flexible"),
                Behind::Servers(1),
            ),
            ("no-django", None, Some("flexible"), Behind::Servers(1)),
        ];
        for (test, text, mode, behind) in cases {
            assert!(
                matches!(join(test, text, mode, behind), Outcome::Unknown { .. }),
                "{test}"
            );
        }
    }

    #[test]
    fn the_join_cites_nothing_of_its_own_and_never_credits() {
        let folder = settings("evidence", Some(SENDS_HSTS));
        let mut e = Evidence::default();
        let found = flexible_under_hsts(
            &folder,
            "stackvet.dev",
            Some("flexible"),
            &Behind::Servers(1),
        );
        e.add(&FLEXIBLE_UNDER_HSTS, &found);
        let held =
            flexible_under_hsts(&folder, "stackvet.dev", Some("strict"), &Behind::Servers(1));
        e.add(&FLEXIBLE_UNDER_HSTS, &held);
        assert_eq!(e.findings.len(), 1);
        assert!(
            e.findings[0].requirement_ids.is_empty(),
            "V12.3.1 is the mode's own finding's"
        );
        assert!(e.verified.is_empty(), "a holding join was credited");
    }
}
