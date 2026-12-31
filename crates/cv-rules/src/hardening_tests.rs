//! What a compose service writes to have less than a container is given is credited only where it holds, and left out is
//! a finding only where nothing else can say otherwise (backlog 0820).

use super::*;
use crate::rules::{
    COMPOSE_CAPABILITIES_KEPT as CAPABILITIES, COMPOSE_ESCALATION as ESCALATION,
    COMPOSE_PRIVILEGED, COMPOSE_READ_ONLY as READ_ONLY,
};
use crate::{Checked, check};
use sv_core::Severity;

fn run(test: &str, files: &[(&str, &str)]) -> Checked {
    let root = sv_frameworks::scratch::Scratch::unmade(format!(
        "cv-rules-hardening-{test}-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&root);
    for (name, text) in files {
        let path = root.join(name);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }
    let checked = check(&root, &Table::load().expect("the table of defaults loads"));
    let _ = std::fs::remove_dir_all(&root);
    for (name, _) in files {
        let read = checked.read.iter().any(|(_, file)| file == name);
        assert!(read, "the setup: {name} was read: {:?}", checked.unread);
    }
    checked
}

/// One service, `web`, with `more` (each line already indented under it) added.
fn web(more: &str) -> String {
    format!("services:\n  web:\n    image: shop/web:1.4\n{more}")
}

const SAFE: &str =
    "    cap_drop: [ALL]\n    security_opt:\n      - no-new-privileges:true\n    read_only: true\n";

/// What a rule said of the services of a file, in the file's order.
fn said<'a>(checked: &'a Checked, rule: &Rule, file: &str) -> Vec<&'a Outcome> {
    checked
        .assessed
        .iter()
        .filter(|a| a.rule_id == rule.id && a.unit_at.file == file)
        .map(|a| &a.outcome)
        .collect()
}

fn one<'a>(checked: &'a Checked, rule: &Rule) -> &'a Outcome {
    let said = said(checked, rule, "compose.yaml");
    assert_eq!(said.len(), 1, "one line for the one service: {said:?}");
    said[0]
}

fn why(outcome: &Outcome) -> &str {
    let Outcome::Unknown { why } = outcome else {
        panic!("not \"not assessed\": {outcome:?}");
    };
    why
}

#[test]
fn a_service_that_writes_all_three_is_credited_in_part_for_no_requirement() {
    let checked = run("safe", &[("compose.yaml", &web(SAFE))]);
    for (rule, value, line) in [
        (&CAPABILITIES, "ALL", 4),
        (&ESCALATION, "true", 6),
        (&READ_ONLY, "true", 7),
    ] {
        let Outcome::SetSafe { value: got, at } = one(&checked, rule) else {
            panic!("{}: {:?}", rule.id, one(&checked, rule));
        };
        assert_eq!((got.as_str(), at.line), (value, line), "{}", rule.id);
        let credit = checked
            .evidence
            .verified
            .iter()
            .find(|v| v.check_id == rule.id)
            .unwrap();
        assert!(credit.requirement_ids.is_empty(), "{credit:?}");
    }
    // Read, so none is also said to be read past.
    assert!(checked.read_past.is_empty(), "{:?}", checked.read_past);
}

#[test]
fn a_service_that_writes_none_of_them_has_two_low_findings_and_no_word_on_its_own_files() {
    let checked = run("none", &[("compose.yaml", &web(""))]);
    for rule in [&CAPABILITIES, &ESCALATION] {
        assert!(
            matches!(one(&checked, rule), Outcome::MissingDefaultUnsafe { .. }),
            "{:?}",
            one(&checked, rule)
        );
        let finding = checked
            .evidence
            .findings
            .iter()
            .find(|f| f.rule_id == rule.id)
            .unwrap();
        assert_eq!(finding.severity, Severity::Low);
        assert!(finding.requirement_ids.is_empty());
        assert!(
            finding.description.contains("docs.docker.com"),
            "{finding:?}"
        );
    }
    assert!(said(&checked, &READ_ONLY, "compose.yaml").is_empty());
}

#[test]
fn a_setting_that_is_off_or_drops_only_some_is_a_finding_at_its_line() {
    let checked = run(
        "off",
        &[(
            "compose.yaml",
            &web(
                "    cap_drop: [NET_RAW, cap_mknod]\n    security_opt: [\"no-new-privileges=false\"]\n    read_only: false\n",
            ),
        )],
    );
    for (rule, value, line) in [
        (&CAPABILITIES, "NET_RAW, cap_mknod", 4),
        (&ESCALATION, "false", 5),
    ] {
        let Outcome::SetUnsafe { value: got, at } = one(&checked, rule) else {
            panic!("{:?}", one(&checked, rule));
        };
        assert_eq!((got.as_str(), at.line), (value, line));
    }
    // Not a finding, and not passed over either.
    assert!(said(&checked, &READ_ONLY, "compose.yaml").is_empty());
    assert_eq!(checked.read_past[0].settings, ["read_only: false"]);
}

#[test]
fn every_way_docker_takes_them_is_read_as_docker_does() {
    for more in [
        "    cap_drop: [all]\n",
        "    cap_drop: [ALL]\n    cap_add: [NET_BIND_SERVICE]\n",
        "    cap_drop: [ALL]\n    cap_add: [cap_net_bind_service]\n",
        // Every one of the 14 but the one for low ports, by name.
        "    cap_drop: [AUDIT_WRITE, CHOWN, DAC_OVERRIDE, FOWNER, FSETID, KILL, MKNOD, NET_RAW, SETFCAP, SETGID, SETPCAP, \
         SETUID, SYS_CHROOT]\n",
    ] {
        let checked = run("caps", &[("compose.yaml", &web(more))]);
        assert!(
            matches!(one(&checked, &CAPABILITIES), Outcome::SetSafe { .. }),
            "{more}: {:?}",
            one(&checked, &CAPABILITIES)
        );
    }
    for (entries, on) in [
        ("no-new-privileges", true),
        ("no-new-privileges=true", true),
        ("no-new-privileges:1", true),
        // The last word is the one Docker takes.
        ("no-new-privileges:false, no-new-privileges:true", true),
        ("no-new-privileges:true, no-new-privileges:false", false),
        ("no-new-privileges:true, seccomp=builtin", true),
    ] {
        let more = format!("    security_opt: [{}]\n", quoted(entries));
        let checked = run("nnp", &[("compose.yaml", &web(&more))]);
        let outcome = one(&checked, &ESCALATION);
        assert_eq!(
            matches!(outcome, Outcome::SetSafe { .. }),
            on,
            "{entries}: {outcome:?}"
        );
        assert_eq!(
            matches!(outcome, Outcome::SetUnsafe { .. }),
            !on,
            "{entries}: {outcome:?}"
        );
    }
}

fn quoted(entries: &str) -> String {
    entries
        .split(", ")
        .map(|e| format!("\"{e}\""))
        .collect::<Vec<_>>()
        .join(", ")
}

/// Services that write all three and do not have what they say (ADR-169): each is made to look right.
#[test]
fn nothing_is_credited_to_a_service_that_only_looks_right() {
    let undone = [
        ("privileged", "    privileged: true\n", 3),
        ("privileged by a variable", "    privileged: ${ROOTLY}\n", 3),
        (
            "settings from another service",
            "    extends:\n      service: base\n",
            3,
        ),
        (
            "another file's service",
            "    extends:\n      file: common.yml\n      service: base\n",
            3,
        ),
        ("Windows", "    platform: windows/amd64\n", 3),
        // Docker gives them all: adding ALL wins over dropping it.
        ("all of them added back", "    cap_add: [ALL]\n", 3),
        (
            "a power that undoes the rest",
            "    cap_add: [SYS_ADMIN]\n",
            3,
        ),
        ("one a variable names", "    cap_add: [\"${EXTRA}\"]\n", 3),
        // Only the capabilities: the other two hold.
        ("a few of Docker's own", "    cap_add: [CHOWN, SETUID]\n", 1),
    ];
    for (what, more, how_many) in undone {
        let checked = run(
            "undone",
            &[("compose.yaml", &web(&format!("{SAFE}{more}")))],
        );
        let kept: Vec<&str> = [&CAPABILITIES, &ESCALATION, &READ_ONLY]
            .into_iter()
            .filter(|rule| matches!(one(&checked, rule), Outcome::Unknown { .. }))
            .map(|rule| rule.id)
            .collect();
        assert_eq!(kept.len(), how_many, "{what}: {kept:?}");
        assert!(kept.contains(&CAPABILITIES.id), "{what}: {kept:?}");
    }
}

#[test]
fn what_cannot_be_read_is_not_assessed_and_never_called_left_out() {
    for (rule, more) in [
        (&CAPABILITIES, "    cap_drop: [\"${DROP}\"]\n"),
        (&CAPABILITIES, "    cap_drop: ALL\n"),
        (&CAPABILITIES, "    cap_drop:\n      - name: ALL\n"),
        (
            &ESCALATION,
            "    security_opt: [\"no-new-privileges:${NNP}\"]\n",
        ),
        (&ESCALATION, "    security_opt: [\"${OPT}\"]\n"),
        (
            &ESCALATION,
            "    security_opt: [\"no-new-privileges:true\", \"${OPT}\"]\n",
        ),
        (
            &ESCALATION,
            "    security_opt: [\"no-new-privileges:yes\"]\n",
        ),
        // With a space after the colon it is a map, and compose refuses the file.
        (
            &ESCALATION,
            "    security_opt:\n      - no-new-privileges: true\n",
        ),
        (&ESCALATION, "    security_opt: no-new-privileges\n"),
        (&READ_ONLY, "    read_only: ${RO:-true}\n"),
    ] {
        let checked = run("unread", &[("compose.yaml", &web(more))]);
        let why = why(one(&checked, rule));
        assert!(why.contains("compose.yaml line"), "{more}: {why}");
    }
}

const BESIDE: &str = "compose.override.yaml";

#[test]
fn another_compose_file_that_undoes_a_setting_takes_the_credit_away() {
    for (rule, theirs) in [
        (&CAPABILITIES, "    cap_add: [CHOWN]\n"),
        (&CAPABILITIES, "    privileged: true\n"),
        (
            &ESCALATION,
            "    security_opt: [\"no-new-privileges:false\"]\n",
        ),
        (&ESCALATION, "    cap_add: [SYS_ADMIN]\n"),
        (&READ_ONLY, "    read_only: false\n"),
        (&READ_ONLY, "    extends: {service: base}\n"),
        // A service cv could not read may hold any of these.
        (&CAPABILITIES, "    <<: *shared\n"),
    ] {
        let other = format!("x-shared: &shared\n  init: true\nservices:\n  web:\n{theirs}");
        let checked = run(
            "undone-beside",
            &[("compose.yaml", &web(SAFE)), (BESIDE, &other)],
        );
        let why = why(one(&checked, rule));
        assert!(why.contains(BESIDE), "{theirs}: {why}");
        // Of another folder, or of another service, it changes nothing here.
        for (file, name) in [("other/compose.yaml", "web"), (BESIDE, "db")] {
            let other = other.replace("  web:\n", &format!("  {name}:\n"));
            let checked = run(
                "not-beside",
                &[("compose.yaml", &web(SAFE)), (file, &other)],
            );
            assert!(
                matches!(one(&checked, rule), Outcome::SetSafe { .. }),
                "{file} {name} {theirs}: {:?}",
                one(&checked, rule)
            );
        }
    }
}

#[test]
fn a_setting_another_compose_file_writes_is_not_called_left_out_here() {
    let checked = run(
        "beside",
        &[
            ("compose.yaml", &web("")),
            (
                BESIDE,
                "services:\n  web:\n    cap_drop: [ALL]\n    security_opt: [no-new-privileges]\n",
            ),
        ],
    );
    for rule in [&CAPABILITIES, &ESCALATION] {
        assert!(why(one(&checked, rule)).contains(BESIDE));
    }
    // And a piece of a service, with no image and no build, is not a service that left them out.
    let checked = run(
        "piece",
        &[
            ("compose.yaml", &web("")),
            (BESIDE, "services:\n  web:\n    ports: [\"8080:80\"]\n"),
        ],
    );
    for rule in [&CAPABILITIES, &ESCALATION] {
        assert!(matches!(
            one(&checked, rule),
            Outcome::MissingDefaultUnsafe { .. }
        ));
        assert!(why(said(&checked, rule, BESIDE)[0]).contains("a piece of one"));
    }
}

/// The trap this rule's own advice would lead into: until now each capability added back was a High finding, so a
/// service that dropped them all and named the five its image needs was told off harder than one that dropped none.
#[test]
fn adding_back_what_docker_gives_anyway_is_no_finding_and_anything_else_still_is() {
    let five =
        "    cap_drop: [ALL]\n    cap_add: [CHOWN, DAC_OVERRIDE, FOWNER, SETGID, cap_setuid]\n";
    let checked = run("five", &[("compose.yaml", &web(five))]);
    assert!(
        !checked
            .evidence
            .findings
            .iter()
            .any(|f| f.rule_id == COMPOSE_PRIVILEGED.id)
    );
    assert!(why(one(&checked, &CAPABILITIES)).contains("which of them the app needs"));
    for name in [
        "SYS_ADMIN",
        "NET_ADMIN",
        "SYS_PTRACE",
        "ALL",
        "CAP_BPF",
        "CHOWN_ALL",
    ] {
        let more = format!("    cap_drop: [ALL]\n    cap_add: [CHOWN, {name}]\n");
        let checked = run("beyond", &[("compose.yaml", &web(&more))]);
        let Outcome::SetUnsafe { value, .. } = one(&checked, &COMPOSE_PRIVILEGED) else {
            panic!("{name}: {:?}", one(&checked, &COMPOSE_PRIVILEGED));
        };
        assert_eq!(value, &format!("cap_add: {name}"));
    }
}
