//! The join between the header `stackvet.toml` says a proxy names who is signed in with, and the ports a compose
//! service built from the folder publishes (backlog 0821; ADR-171). Each side given and missing, the folders made to
//! look wrong when they are right and right when they are not, and the one line that is always not assessed.

use crate::defaults::Table;
use crate::joins::IDENTITY_HEADER_OPEN_PORT as RULE;
use crate::outcome::{Assessed, Outcome};
use crate::{Checked, Declared, IdentityHeader, check, check_declared};
use sv_core::Severity;

const PROXY: &str = "the proxy in front of the app";
const DOCKERFILE: (&str, &str) = (
    "Dockerfile",
    "FROM python:3.13-slim\nUSER app\nCMD [\"python\", \"app.py\"]\n",
);

fn named(header: &str) -> Declared {
    Declared {
        identity_header: Some(IdentityHeader {
            file: "stackvet.toml".to_owned(),
            header: header.to_owned(),
        }),
    }
}

fn run(test: &str, files: &[(&str, &str)], declared: Declared) -> Checked {
    let root = sv_frameworks::scratch::Scratch::unmade(format!(
        "cv-identity-header-{test}-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&root);
    for (path, text) in files {
        let path = root.join(path);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }
    let checked = check_declared(&root, &Table::load().unwrap(), declared);
    let _ = std::fs::remove_dir_all(&root);
    checked
}

/// One service, `web`, built from the folder, with these lines under it.
fn one_service(test: &str, service: &str) -> Checked {
    let text = format!("services:\n  web:\n    build: .\n{service}");
    run(
        test,
        &[DOCKERFILE, ("compose.yaml", &text)],
        named("Tailscale-User-Login"),
    )
}

fn asked(checked: &Checked) -> Vec<&Assessed> {
    checked
        .assessed
        .iter()
        .filter(|a| a.rule_id == RULE.id)
        .collect()
}

/// What was said of one unit, and the setup: that it was said exactly once.
fn of<'a>(checked: &'a Checked, unit: &str) -> &'a Outcome {
    let found: Vec<&Assessed> = asked(checked)
        .into_iter()
        .filter(|a| a.unit.starts_with(unit))
        .collect();
    assert_eq!(found.len(), 1, "one line for {unit}: {:#?}", asked(checked));
    &found[0].outcome
}

fn findings(checked: &Checked) -> Vec<&sv_core::Finding> {
    checked
        .evidence
        .findings
        .iter()
        .filter(|f| f.rule_id == RULE.id)
        .collect()
}

fn never_credited(checked: &Checked) {
    assert!(
        checked
            .evidence
            .verified
            .iter()
            .all(|v| v.check_id != RULE.id && !v.requirement_ids.iter().any(|r| r == "V4.1.3")),
        "{:#?}",
        checked.evidence.verified
    );
}

#[test]
fn a_port_open_to_more_than_the_host_is_a_finding_that_names_the_header_and_the_port() {
    for (ports, on) in [
        ("\"8770:8770\"", "every address the host has"),
        ("\"8770\"", "every address the host has"),
        ("\"0.0.0.0:8770:8770\"", "every address the host has"),
        ("\"100.64.0.5:8770:8770\"", "the host's address 100.64.0.5"),
    ] {
        let checked = one_service("open", &format!("    ports:\n      - {ports}\n"));
        match of(&checked, "compose service `web`") {
            Outcome::Joined { found, at } => {
                assert!(found.contains("`Tailscale-User-Login`"), "{found}");
                assert!(found.contains(on), "{ports}: {found}");
                assert_eq!((at.file.as_str(), at.line), ("compose.yaml", 5), "{ports}");
            }
            other => panic!("{ports}: {other:?}"),
        }
        let found = findings(&checked);
        assert_eq!(found.len(), 1, "{ports}: {found:#?}");
        assert_eq!(found[0].requirement_ids, ["V4.1.3"]);
        assert_eq!(found[0].severity, Severity::High);
        assert_eq!(found[0].location.file, "compose.yaml");
        never_credited(&checked);
    }
}

#[test]
fn a_port_on_the_host_alone_is_no_finding_and_never_a_credit() {
    // Made to look as right as a compose file can: the port is on the host itself, or not published at all. That
    // closes one way in. It is not said to meet the requirement, and the proxy is still not assessed.
    for ports in [
        "    ports:\n      - \"127.0.0.1:8770:8770\"\n",
        "    ports:\n      - \"[::1]:8770:8770\"\n",
        "    expose:\n      - \"8770\"\n",
        "",
    ] {
        let checked = one_service("closed", ports);
        assert!(
            matches!(
                of(&checked, "compose service `web`"),
                Outcome::JoinHolds { .. }
            ),
            "{ports}: {:#?}",
            asked(&checked)
        );
        assert!(findings(&checked).is_empty(), "{ports}");
        never_credited(&checked);
        assert!(
            matches!(of(&checked, PROXY), Outcome::Unknown { .. }),
            "{ports}"
        );
        assert!(
            checked
                .evidence
                .not_assessed
                .iter()
                .any(|n| n.rule_id == RULE.id
                    && n.unit == PROXY
                    && n.requirement_ids == ["V4.1.3"]),
            "{:#?}",
            checked.evidence.not_assessed
        );
    }
}

#[test]
fn a_port_decided_elsewhere_is_not_assessed() {
    for service in [
        "    ports:\n      - \"${BIND}:8770:8770\"\n",
        "    network_mode: host\n",
    ] {
        let checked = one_service("elsewhere", service);
        assert!(
            matches!(
                of(&checked, "compose service `web`"),
                Outcome::Unknown { .. }
            ),
            "{service}: {:#?}",
            asked(&checked)
        );
        assert!(findings(&checked).is_empty());
        never_credited(&checked);
    }
}

#[test]
fn with_no_header_named_nothing_is_asked_whatever_is_published() {
    let text = "services:\n  web:\n    build: .\n    ports:\n      - \"8770:8770\"\n";
    let files = [DOCKERFILE, ("compose.yaml", text)];
    // The setup: the same folder with the header named is a finding.
    assert_eq!(
        findings(&run("named", &files, named("X-Forwarded-User"))).len(),
        1
    );
    assert!(asked(&run("not-named", &files, Declared::default())).is_empty());
    // And the plain `check`, which is what a caller with no stackvet.toml to read uses.
    let root = sv_frameworks::scratch::Scratch::unmade(format!(
        "cv-identity-header-plain-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    std::fs::write(root.join("compose.yaml"), text).unwrap();
    let plain = check(&root, &Table::load().unwrap());
    let _ = std::fs::remove_dir_all(&root);
    assert!(
        !plain.read.is_empty(),
        "the setup: the compose file was read"
    );
    assert!(asked(&plain).is_empty());
}

#[test]
fn the_proxy_s_own_open_port_is_not_the_app_s() {
    // Made to look wrong when it is right: a port is open to everybody, and it is the proxy's, run from an image.
    // The app, built from the folder, publishes nothing.
    let text = "services:\n  web:\n    build: .\n  caddy:\n    image: caddy:2\n    ports:\n      - \"443:443\"\n";
    let checked = run(
        "proxy-port",
        &[DOCKERFILE, ("compose.yaml", text)],
        named("X-Forwarded-User"),
    );
    // The setup: the open port was read.
    assert!(
        checked.read.iter().any(|(_, f)| f == "compose.yaml"),
        "{:?}",
        checked.read
    );
    assert!(findings(&checked).is_empty(), "{:#?}", findings(&checked));
    assert!(matches!(
        of(&checked, "compose service `web`"),
        Outcome::JoinHolds { .. }
    ));
    assert!(
        asked(&checked).iter().all(|a| !a.unit.contains("caddy")),
        "{:#?}",
        asked(&checked)
    );
}

#[test]
fn an_app_no_service_here_builds_is_not_assessed_and_says_why() {
    // Run from an image, with its port open: nothing ties the service to the app, so it is not called a finding.
    for files in [
        vec![(
            "compose.yaml",
            "services:\n  web:\n    image: ghcr.io/someone/app:1\n    ports:\n      - \"8770:8770\"\n",
        )],
        vec![DOCKERFILE],
    ] {
        let checked = run("not-built", &files, named("X-Forwarded-User"));
        match of(&checked, "the app stackvet.toml describes") {
            Outcome::Unknown { why } => {
                assert!(
                    why.contains("no compose service read here is built"),
                    "{why}"
                )
            }
            other => panic!("{other:?}"),
        }
        assert!(findings(&checked).is_empty());
        assert!(matches!(of(&checked, PROXY), Outcome::Unknown { .. }));
    }
}

#[test]
fn with_several_services_built_here_an_open_port_is_named_and_not_called_a_finding() {
    let text = "services:\n  site:\n    build: ./site\n    ports:\n      - \"80:80\"\n  api:\n    build: ./api\n";
    let checked = run(
        "several",
        &[
            ("site/Dockerfile", DOCKERFILE.1),
            ("api/Dockerfile", DOCKERFILE.1),
            ("compose.yaml", text),
        ],
        named("X-Forwarded-User"),
    );
    match of(&checked, "compose service `site`") {
        Outcome::Unknown { why } => {
            assert!(why.starts_with("2 compose services are built"), "{why}");
            assert!(why.contains("`ports: 80:80`"), "{why}");
            assert!(why.contains("`X-Forwarded-User`"), "{why}");
        }
        other => panic!("{other:?}"),
    }
    assert!(matches!(
        of(&checked, "compose service `api`"),
        Outcome::JoinHolds { .. }
    ));
    assert!(findings(&checked).is_empty());
    never_credited(&checked);
}

fn proxy_line(checked: &Checked) -> &str {
    match of(checked, PROXY) {
        Outcome::Unknown { why } => why,
        other => panic!("{other:?}"),
    }
}

#[test]
fn the_proxy_is_always_not_assessed_and_the_line_says_what_was_and_was_not_read() {
    let compose = ("compose.yaml", "services:\n  web:\n    build: .\n");
    // Nothing of a proxy in the folder.
    let checked = run(
        "none-read",
        &[DOCKERFILE, compose],
        named("X-Forwarded-User"),
    );
    let why = proxy_line(&checked);
    assert!(why.contains("is in no file cv read"), "{why}");
    assert!(why.contains("in `X-Forwarded-User`"), "{why}");
    assert!(
        why.contains("takes out a `X-Forwarded-User` a client sends"),
        "{why}"
    );
    assert!(!why.contains("Tailscale"), "{why}");

    // A proxy's file in the folder is named. What it does with the header is on a line of its own (backlog 0965), and
    // whether another way leads to the app is still not known.
    let caddyfile = ("Caddyfile", "example.com {\n\treverse_proxy web:8770\n}\n");
    let checked = run(
        "caddy-read",
        &[DOCKERFILE, compose, caddyfile],
        named("X-Forwarded-User"),
    );
    // The setup: the Caddyfile was read as one.
    assert!(
        checked.read.iter().any(|(_, f)| f == "Caddyfile"),
        "{:?}",
        checked.read
    );
    let why = proxy_line(&checked);
    assert!(
        why.contains(
            "cv read Caddyfile, and says on a line of its own what that does with the header"
        ),
        "{why}"
    );
    assert!(!why.contains("is in no file cv read"), "{why}");
    assert!(
        why.contains("whether anything else in front of the app takes out a `X-Forwarded-User`"),
        "{why}"
    );
    never_credited(&checked);
}

#[test]
fn a_tailscale_header_says_where_serve_s_setup_can_be_seen() {
    for header in ["Tailscale-User-Login", "tailscale-user-name"] {
        let checked = run(
            "tailscale",
            &[
                DOCKERFILE,
                ("compose.yaml", "services:\n  web:\n    build: .\n"),
            ],
            named(header),
        );
        let why = proxy_line(&checked);
        assert!(why.contains("`tailscale serve status`"), "{header}: {why}");
        // Where to look, and nothing about what Serve does with the header.
        assert!(why.ends_with("prints it."), "{why}");
    }
}
