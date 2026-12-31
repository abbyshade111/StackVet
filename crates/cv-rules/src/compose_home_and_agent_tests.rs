//! Four compose mounts that backlog 0929 left out (backlog 0930). A person's home folder mounted whole is a finding of
//! the two host-folder rules: High when it may be changed, Medium read-only. A writable list of the keys that may sign
//! in as someone (`authorized_keys`), and a writable program of the host (`/usr/bin/docker`), are High findings of the
//! writable rule, and neither is a finding read-only. An SSH agent's socket is a Medium finding of a rule of its own,
//! `cv.compose-ssh-agent`. Before, `cv check` named the first three as read past and said the fourth was a source it
//! could not read.

use crate::compose::{self, Mount};
use crate::defaults::Table;
use crate::outcome::{Assessed, Outcome};
use crate::rules::{
    COMPOSE_DOCKER_SOCKET, COMPOSE_HOST_READABLE, COMPOSE_HOST_WRITABLE, COMPOSE_KEYS,
    COMPOSE_SSH_AGENT,
};
use crate::{Checked, check};
use std::collections::BTreeMap;

const HOME: &str = "a person's home folder, with their own files and any keys kept there";
const WAY_IN: &str = "the list of keys that may sign in as its owner";
const PROGRAM: &str = "a program the host runs";

fn run(test: &str, compose: &str) -> Checked {
    let root = sv_frameworks::scratch::Scratch::unmade(format!(
        "cv-rules-compose-home-agent-{test}-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    std::fs::write(
        root.join("compose.yaml"),
        crate::sample_tests::hardened(compose),
    )
    .unwrap();
    let checked = check(&root, &Table::load().expect("the table of defaults loads"));
    let _ = std::fs::remove_dir_all(&root);
    checked
}

/// One service, `deploy`, with `volumes` (already indented under it) added.
fn file(volumes: &str) -> String {
    format!("services:\n  deploy:\n    image: shop/deploy:1.4\n    user: \"1000\"\n{volumes}")
}

fn of<'a>(checked: &'a Checked, rule: &str) -> Vec<&'a Assessed> {
    checked
        .assessed
        .iter()
        .filter(|a| a.rule_id == rule)
        .collect()
}

fn found(checked: &Checked, rule: &str) -> (String, usize) {
    let lines = of(checked, rule);
    assert_eq!(lines.len(), 1, "{rule}: {lines:?}");
    let Outcome::SetUnsafe { value, at } = &lines[0].outcome else {
        panic!("{rule}: {:?}", lines[0].outcome);
    };
    (value.clone(), at.line)
}

fn past(checked: &Checked) -> Vec<&str> {
    checked
        .read_past
        .iter()
        .flat_map(|p| p.settings.iter().map(String::as_str))
        .collect()
}

/// What one short-form mount is read as.
fn mount(entry: &str) -> Mount {
    let text = file(&format!("    volumes:\n      - \"{entry}\"\n"));
    let document = sv_yaml::parse_marking_aliases(&text).unwrap();
    let deploy = document.get("services").unwrap().get("deploy").unwrap();
    let mounts = compose::mounts(deploy, &BTreeMap::new());
    assert_eq!(mounts.len(), 1, "{entry}: {mounts:?}");
    mounts[0].2
}

#[test]
fn the_control_a_folder_in_a_home_a_read_only_program_and_another_socket_are_no_finding_and_are_named_as_read_past()
 {
    // Without this, every "is a finding" below would pass on a rule that finds every mount under a home folder, every
    // mount of a program, or every socket.
    let checked = run(
        "control",
        &file(
            "    volumes:\n      - ~/projects/shop:/app\n      - /home/ana/shop/data:/data\n      \
             - /usr/bin/docker:/usr/bin/docker:ro\n      - ~/.ssh/authorized_keys:/keys:ro\n      \
             - /run/postgresql/.s.PGSQL.5432:/pg.sock\n      - /Users/Shared/shop:/shared\n",
        ),
    );
    for rule in [
        &COMPOSE_HOST_WRITABLE,
        &COMPOSE_HOST_READABLE,
        &COMPOSE_SSH_AGENT,
        &COMPOSE_KEYS,
    ] {
        assert!(of(&checked, rule.id).is_empty(), "{}", rule.id);
    }
    assert!(
        checked.evidence.findings.is_empty(),
        "{:?}",
        checked.evidence.findings
    );
    assert_eq!(
        past(&checked),
        [
            "volumes: ~/projects/shop:/app",
            "volumes: /home/ana/shop/data:/data",
            "volumes: /usr/bin/docker:/usr/bin/docker:ro",
            "volumes: ~/.ssh/authorized_keys:/keys:ro",
            "volumes: /run/postgresql/.s.PGSQL.5432:/pg.sock",
            "volumes: /Users/Shared/shop:/shared",
        ]
    );
}

#[test]
fn a_home_folder_a_way_in_and_a_program_that_may_be_changed_are_high_findings() {
    let checked = run(
        "writable",
        &file(
            "    volumes:\n      - ./data:/data\n      - ~:/home/dev\n      - ~/.ssh/authorized_keys:/a\n      \
             - /usr/bin/docker:/usr/bin/docker\n",
        ),
    );
    assert_eq!(
        found(&checked, COMPOSE_HOST_WRITABLE.id),
        (
            format!(
                "~:/home/dev ({HOME}), ~/.ssh/authorized_keys:/a ({WAY_IN}), /usr/bin/docker:/usr/bin/docker \
                 ({PROGRAM})"
            ),
            7
        )
    );
    assert_eq!(checked.evidence.findings.len(), 1);
    let finding = &checked.evidence.findings[0];
    assert_eq!(finding.rule_id, COMPOSE_HOST_WRITABLE.id);
    assert_eq!(finding.severity, sv_core::Severity::High);
    assert_eq!(past(&checked), ["volumes: ./data:/data"]);
}

#[test]
fn a_home_folder_mounted_read_only_is_a_medium_finding_and_the_other_two_read_only_are_none() {
    let checked = run(
        "readable",
        &file(
            "    volumes:\n      - /home/ana:/home/dev:ro\n      - ~/.ssh/authorized_keys:/a:ro\n      \
             - /usr/local/bin/kubectl:/usr/local/bin/kubectl:ro\n",
        ),
    );
    assert_eq!(
        found(&checked, COMPOSE_HOST_READABLE.id),
        (format!("/home/ana:/home/dev:ro ({HOME})"), 6)
    );
    assert!(of(&checked, COMPOSE_HOST_WRITABLE.id).is_empty());
    assert_eq!(checked.evidence.findings.len(), 1);
    assert_eq!(
        checked.evidence.findings[0].severity,
        sv_core::Severity::Medium
    );
    assert_eq!(
        past(&checked),
        [
            "volumes: ~/.ssh/authorized_keys:/a:ro",
            "volumes: /usr/local/bin/kubectl:/usr/local/bin/kubectl:ro"
        ]
    );
}

#[test]
fn an_ssh_agents_socket_is_a_medium_finding_of_its_own_read_only_or_not() {
    let checked = run(
        "agent",
        &file(
            "    environment:\n      SSH_AUTH_SOCK: /ssh-agent\n    volumes:\n      - ./data:/data\n      \
             - ${SSH_AUTH_SOCK}:/ssh-agent:ro\n      - type: bind\n        source: /run/host-services/ssh-auth.sock\n        \
             target: /agent\n",
        ),
    );
    assert_eq!(
        found(&checked, COMPOSE_SSH_AGENT.id),
        (
            "${SSH_AUTH_SOCK}:/ssh-agent:ro, /run/host-services/ssh-auth.sock:/agent".to_owned(),
            9
        )
    );
    // It was the socket rule's "a source cv cannot read"; it is read now, so that line is gone.
    assert!(of(&checked, COMPOSE_DOCKER_SOCKET.id).is_empty());
    assert_eq!(checked.evidence.findings.len(), 1);
    let finding = &checked.evidence.findings[0];
    assert_eq!(finding.rule_id, COMPOSE_SSH_AGENT.id);
    assert_eq!(finding.severity, sv_core::Severity::Medium);
    assert!(
        finding.requirement_ids.is_empty(),
        "no requirement asks this of a container, so none is cited"
    );
    assert_eq!(past(&checked), ["volumes: ./data:/data"]);
}

#[test]
fn each_of_the_four_is_read_by_how_it_is_written() {
    // A person's home folder, whole.
    for home in [
        "~",
        "~/",
        "$HOME",
        "${HOME}",
        "${HOME}/",
        "${HOME:-/root}",
        "${USERPROFILE}",
        "/home/ana",
        "/home/ana/",
        "/home/ana/shop/..",
        "/Users/ana",
    ] {
        assert_eq!(
            mount(&format!("{home}:/x")),
            Mount::HostWritable(HOME),
            "{home}"
        );
        assert_eq!(
            mount(&format!("{home}:/x:ro")),
            Mount::HostReadable(HOME),
            "{home}"
        );
        assert_eq!(
            mount(&format!("{home}:/x:${{MODE}}")),
            Mount::ModeUnclear,
            "{home}"
        );
    }
    // The list of keys that may sign in as someone, and one program of the host: a finding only when it may be changed.
    for (source, what) in [
        ("~/.ssh/authorized_keys", WAY_IN),
        ("${HOME}/.ssh/authorized_keys", WAY_IN),
        ("/home/ana/.ssh/authorized_keys", WAY_IN),
        ("/root/.ssh/authorized_keys", WAY_IN),
        ("./deploy/.ssh/authorized_keys2", WAY_IN),
        ("/usr/bin/docker", PROGRAM),
        ("/usr/local/bin/kubectl", PROGRAM),
        ("/usr/sbin/nologin", PROGRAM),
        ("/bin/sh", PROGRAM),
        ("/sbin/init", PROGRAM),
        ("/usr/local/bin", "the programs the host runs"),
        ("/usr/local/sbin", "the programs the host runs"),
    ] {
        assert_eq!(
            mount(&format!("{source}:/x")),
            Mount::HostWritable(what),
            "{source}"
        );
        assert_eq!(mount(&format!("{source}:/x:ro")), Mount::Other, "{source}");
        assert_eq!(
            mount(&format!("{source}:/x:${{MODE}}")),
            Mount::ModeUnclear,
            "{source}"
        );
    }
    // An SSH agent's socket, whatever the mode.
    for agent in [
        "$SSH_AUTH_SOCK",
        "${SSH_AUTH_SOCK}",
        "${SSH_AUTH_SOCK:-/dev/null}",
        "${SSH_AUTH_SOCK:?start an agent first}",
        "/run/host-services/ssh-auth.sock",
    ] {
        for mode in ["", ":ro", ":${MODE}"] {
            assert_eq!(
                mount(&format!("{agent}:/agent{mode}")),
                Mount::Agent,
                "{agent}{mode}"
            );
        }
    }
    // What only looks like one of the four.
    for other in [
        "~/projects",
        "~/.config",
        "/home/ana/shop",
        "/home/ana/.ssh/known_hosts",
        "/Users/Shared",
        "home/ana",
        "./home/ana",
        "/srv/home/ana",
        "~ana",
        "./authorized_keys",
        "/etc/authorized_keys",
        "/usr/bin/docker/plugins",
        "/usr/share/zoneinfo",
        "/usr/lib/libssl.so",
        "/opt/bin/tool",
        "./bin/run",
        "/run/postgresql/.s.PGSQL.5432",
        "/tmp/ssh-agent.sock",
    ] {
        assert_eq!(mount(&format!("{other}:/x")), Mount::Other, "{other}");
    }
    // Another variable is still a source cv cannot read, and `/home` whole keeps its own words.
    for unclear in [
        "${HOMEDIR}",
        "${MY_HOME}",
        "$HOMES",
        "${SSH_AUTH_SOCKET}",
        "${AGENT}",
        "${HOME}${X}",
        "${HOME:-/srv}/data${N}",
    ] {
        assert_eq!(mount(&format!("{unclear}:/x")), Mount::Unclear, "{unclear}");
    }
    assert_eq!(
        mount("/home:/x"),
        Mount::HostWritable("the home folders of the host's users")
    );
    // Keys in a home folder are still the key rule's, and the Docker socket still comes first.
    assert_eq!(mount("${HOME}/.ssh:/x"), Mount::Keys("SSH keys"));
    assert_eq!(mount("/home/ana/docker.sock:/x"), Mount::Socket);
}
