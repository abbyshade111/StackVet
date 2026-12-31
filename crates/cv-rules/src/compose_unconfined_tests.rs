//! A compose service whose `security_opt` turns off seccomp, AppArmor, SELinux's labels, or the cover over the
//! system's own paths is a finding, an entry `cv` cannot say leaves a guard on is not assessed, and `userns_mode`,
//! `cgroup`, and `uts` set to `host` are three more of the host's namespaces for `cv.compose-privileged` (backlog
//! 0921). Before, `cv check` named each among what it read past and had no finding.

use crate::compose::{self, Guard};
use crate::defaults::Table;
use crate::outcome::{Assessed, Outcome};
use crate::rules::{COMPOSE_PRIVILEGED, COMPOSE_UNCONFINED};
use crate::{Checked, check};

fn run(test: &str, compose: &str) -> Checked {
    let root = sv_frameworks::scratch::Scratch::unmade(format!(
        "cv-rules-compose-unconfined-{test}-{}",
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

/// One service, `web`, with `more` (already indented under it) added.
fn service(more: &str) -> String {
    format!("services:\n  web:\n    image: shop/web:1.4\n    user: \"1000\"\n{more}")
}

fn of<'a>(checked: &'a Checked, rule: &str) -> &'a Assessed {
    let found: Vec<&Assessed> = checked
        .assessed
        .iter()
        .filter(|a| a.rule_id == rule)
        .collect();
    assert_eq!(found.len(), 1, "one line for the one service: {found:?}");
    found[0]
}

fn past(checked: &Checked) -> Vec<&str> {
    checked
        .read_past
        .iter()
        .flat_map(|p| p.settings.iter().map(String::as_str))
        .collect()
}

/// What a `security_opt` holding `entry` alone is read as.
fn guard(entry: &str) -> Guard {
    let text = service(&format!("    security_opt:\n      - \"{entry}\"\n"));
    let document = sv_yaml::parse_marking_aliases(&text).unwrap();
    let guards = compose::guards(document.get("services").unwrap().get("web").unwrap());
    assert_eq!(guards.len(), 1, "{entry}: {guards:?}");
    assert_eq!(guards[0].0, format!("security_opt: {entry}"));
    guards[0].2
}

#[test]
fn the_control_a_service_that_turns_nothing_off_has_no_finding_and_is_not_credited() {
    // Without this, every "is a finding" below would pass on a rule that finds every `security_opt`.
    for more in [
        "",
        "    security_opt:\n      - no-new-privileges:true\n      - seccomp=builtin\n      - apparmor=docker-default\n",
    ] {
        let checked = run("control", &service(more));
        assert!(
            checked.evidence.findings.is_empty(),
            "{:?}",
            checked.evidence.findings
        );
        let unconfined = of(&checked, COMPOSE_UNCONFINED.id);
        let Outcome::Unknown { why } = &unconfined.outcome else {
            panic!(
                "never credited: the table of defaults has no entry: {:?}",
                unconfined.outcome
            );
        };
        assert!(why.contains("turns off none of"), "{why}");
        // The setting was read, so it is not also said to be read past.
        assert!(past(&checked).is_empty(), "{:?}", past(&checked));
    }
}

#[test]
fn a_service_that_turns_a_guard_off_is_a_finding_naming_each_entry() {
    let checked = run(
        "off",
        &service(
            "    security_opt:\n      - no-new-privileges\n      - seccomp:unconfined\n      - apparmor=unconfined\n      \
             - label:disable\n      - systempaths=unconfined\n",
        ),
    );
    let unconfined = of(&checked, COMPOSE_UNCONFINED.id);
    let Outcome::SetUnsafe { value, at } = &unconfined.outcome else {
        panic!("{:?}", unconfined.outcome);
    };
    assert_eq!(
        value,
        "seccomp:unconfined, apparmor=unconfined, label:disable, systempaths=unconfined"
    );
    assert_eq!((at.file.as_str(), at.line), ("compose.yaml", 7));
    let findings = &checked.evidence.findings;
    assert_eq!(findings.len(), 1, "{findings:?}");
    assert_eq!(findings[0].rule_id, COMPOSE_UNCONFINED.id);
    assert_eq!(findings[0].severity, sv_core::Severity::High);
    assert!(
        findings[0].requirement_ids.is_empty(),
        "no requirement asks this of a container, so none is cited"
    );
    // The user is still credited as not root: seccomp off does not make a user root.
    assert!(
        checked.assessed.iter().any(|a| {
            a.rule_id == crate::rules::CONTAINER_ROOT.id
                && matches!(a.outcome, Outcome::SetSafe { .. })
        }),
        "{:?}",
        checked.assessed
    );
}

#[test]
fn an_entry_is_read_as_docker_reads_it() {
    for off in [
        "seccomp=unconfined",
        "seccomp:unconfined",
        "apparmor=unconfined",
        "apparmor:unconfined",
        "label=disable",
        "label:disable",
        "systempaths=unconfined",
    ] {
        assert_eq!(guard(off), Guard::Off, "{off}");
    }
    for kept in [
        "no-new-privileges",
        "no-new-privileges:true",
        "no-new-privileges=false",
        "seccomp=builtin",
        "apparmor=docker-default",
    ] {
        assert_eq!(guard(kept), Guard::Kept, "{kept}");
    }
    // A profile or a label of the person's own is not read, so it is never said to keep the guard on; nor is an
    // entry a variable fills in, or one Docker has no option for (its names are matched letter for letter).
    for unclear in [
        "seccomp=./profile.json",
        "seccomp:${PROFILE}",
        "apparmor=my-profile",
        "label=type:spc_t",
        "label:user:USER",
        "${OPT}",
        "Seccomp=Unconfined",
        "no-new-privileges=maybe",
        "writable-cgroups=true",
        "unconfined",
    ] {
        assert_eq!(guard(unclear), Guard::Unclear, "{unclear}");
    }
}

#[test]
fn an_entry_cv_cannot_judge_is_not_assessed_and_never_said_to_turn_nothing_off() {
    for (name, more, said) in [
        (
            "profile",
            "    security_opt:\n      - no-new-privileges:true\n      - seccomp=./profile.json\n",
            "`security_opt: seccomp=./profile.json` (compose.yaml line 7)",
        ),
        (
            "variable",
            "    security_opt:\n      - ${SECURITY_OPT}\n",
            "`security_opt: ${SECURITY_OPT}` (compose.yaml line 6)",
        ),
        (
            "not-a-list",
            "    security_opt: seccomp=unconfined\n",
            "`security_opt, not written as a list` (compose.yaml line 5)",
        ),
        (
            "not-text",
            "    security_opt:\n      - seccomp: unconfined\n",
            "`security_opt, with an entry that is not text`",
        ),
    ] {
        let checked = run(name, &service(more));
        let unconfined = of(&checked, COMPOSE_UNCONFINED.id);
        let Outcome::Unknown { why } = &unconfined.outcome else {
            panic!("{name}: {:?}", unconfined.outcome);
        };
        assert!(why.contains(said), "{name}: {why}");
        assert!(!why.contains("turns off none of"), "{name}: {why}");
        assert!(checked.evidence.findings.is_empty(), "{name}");
    }
    // A guard turned off beside one cv cannot judge is still the finding.
    let checked = run(
        "both",
        &service(
            "    security_opt:\n      - seccomp=./profile.json\n      - apparmor=unconfined\n",
        ),
    );
    assert!(
        matches!(
            &of(&checked, COMPOSE_UNCONFINED.id).outcome,
            Outcome::SetUnsafe { value, at } if value == "apparmor=unconfined" && at.line == 7
        ),
        "{:?}",
        of(&checked, COMPOSE_UNCONFINED.id).outcome
    );
}

#[test]
fn the_hosts_user_cgroup_and_uts_namespaces_are_three_more_for_the_privileged_rule() {
    for (setting, line) in [("userns_mode", 5), ("cgroup", 5), ("uts", 5)] {
        let checked = run(setting, &service(&format!("    {setting}: host\n")));
        let privileged = of(&checked, COMPOSE_PRIVILEGED.id);
        let Outcome::SetUnsafe { value, at } = &privileged.outcome else {
            panic!("{setting}: {:?}", privileged.outcome);
        };
        assert_eq!(value, &format!("{setting}: host"));
        assert_eq!(at.line, line);
        assert!(past(&checked).is_empty(), "{setting}: {:?}", past(&checked));
        // Written with a variable, it reads neither as the host's nor as the container's own.
        let checked = run(setting, &service(&format!("    {setting}: ${{MODE}}\n")));
        let Outcome::Unknown { why } = &of(&checked, COMPOSE_PRIVILEGED.id).outcome else {
            panic!("{setting}, with a variable");
        };
        assert!(
            why.contains(&format!("`{setting}: ${{MODE}}`")) && !why.contains("sets none of"),
            "{why}"
        );
    }
    // The control: a namespace of the container's own is no finding.
    let checked = run("private", &service("    cgroup: private\n"));
    let Outcome::Unknown { why } = &of(&checked, COMPOSE_PRIVILEGED.id).outcome else {
        panic!("a private cgroup namespace is the container's own");
    };
    assert!(why.contains("sets none of"), "{why}");
}

#[test]
fn sysctls_has_no_rule_and_is_still_named_as_read_past() {
    // Decided, not forgotten (ADR-157, Later, 25 December 2026): Docker refuses a kernel setting that would reach the
    // host, and cv cannot say whether one of the container's own is right for the app.
    let checked = run(
        "sysctls",
        &service("    sysctls:\n      net.core.somaxconn: 1024\n"),
    );
    assert_eq!(past(&checked), ["sysctls"]);
    assert!(checked.evidence.findings.is_empty());
}
