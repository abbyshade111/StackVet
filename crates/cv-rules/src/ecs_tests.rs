//! What hands an Amazon ECS container the computer it runs on (backlog 1045), asked of the same task written as a plan and
//! as a `.tf` file, which one reader reads.

use crate::outcome::{Assessed, Outcome};
use crate::{Checked, check, defaults, rules};
use serde_json::{Value, json};
use sv_frameworks::scratch::Scratch;

fn checked(files: &[(&str, &str)]) -> Checked {
    let root = Scratch::new("cv-ecs");
    for (path, text) in files {
        std::fs::write(root.path().join(path), text).unwrap();
    }
    check(root.path(), &defaults::Table::load().unwrap())
}

/// The same task in both: `task` is its settings, `volumes` its volumes, and `container` what its container sets beside
/// a name and an image.
fn both(task: &Value, volumes: &Value, container: &Value) -> [Checked; 2] {
    let mut one = json!({"name": "web", "image": "shop/web:1"});
    one.as_object_mut()
        .unwrap()
        .extend(container.as_object().unwrap().clone());
    let mut values = task.clone();
    values["container_definitions"] = json!(json!([one]).to_string());
    values["volume"] = volumes.clone();
    let plan = json!({"format_version": "1.2", "planned_values": {"root_module": {"resources": [
        {"address": "aws_ecs_task_definition.web", "mode": "managed", "type": "aws_ecs_task_definition",
         "name": "web", "values": values}]}}});
    let settings = |of: &Value| -> String {
        of.as_object()
            .unwrap()
            .iter()
            .map(|(name, value)| format!("  {name} = {value}\n"))
            .collect()
    };
    let volumes: String = volumes
        .as_array()
        .unwrap()
        .iter()
        .map(|v| format!("  volume {{\n{}  }}\n", settings(v)))
        .collect();
    let source = format!(
        "resource \"aws_ecs_task_definition\" \"web\" {{\n{}{volumes}  container_definitions = jsonencode([{one}])\n}}\n",
        settings(task)
    );
    [
        checked(&[("plan.json", &plan.to_string())]),
        checked(&[("main.tf", &source)]),
    ]
}

/// What a rule settled of the units whose name starts with `of`.
fn said<'a>(checked: &'a Checked, rule: &str, of: &str) -> Option<&'a Outcome> {
    let all: Vec<&Assessed> = checked
        .assessed
        .iter()
        .filter(|a| a.rule_id == rule && a.unit.starts_with(of))
        .collect();
    assert!(all.len() < 2, "{all:?}");
    all.first().map(|a| &a.outcome)
}

fn found(outcome: Option<&Outcome>) -> &str {
    let Some(Outcome::SetUnsafe { value, .. }) = outcome else {
        panic!("no finding: {outcome:?}")
    };
    value
}

fn privileged(checked: &Checked) -> Option<&Outcome> {
    said(checked, rules::ECS_PRIVILEGED.id, "ECS container ")
}

fn mounted(checked: &Checked) -> Option<&Outcome> {
    said(checked, rules::ECS_HOST_PATH.id, "ECS container ")
}

#[test]
fn a_container_that_is_given_more_of_the_host_is_a_finding() {
    let add = |names: Value| json!({"linuxParameters": {"capabilities": {"add": names}}});
    for (container, says) in [
        (json!({"privileged": true}), "privileged: true"),
        (
            add(json!(["NET_BIND_SERVICE", "SYS_ADMIN", "NET_ADMIN"])),
            "linuxParameters.capabilities.add: SYS_ADMIN, linuxParameters.capabilities.add: NET_ADMIN",
        ),
        (
            // AWS's provider reads the names whatever their letters' case.
            json!({"Privileged": true, "LinuxParameters": {"Capabilities": {"Add": ["ALL"]}}}),
            "privileged: true, linuxParameters.capabilities.add: ALL",
        ),
    ] {
        for read in both(&json!({}), &json!([]), &container) {
            assert_eq!(found(privileged(&read)), says);
            let findings = &read.evidence.findings;
            assert_eq!(findings.len(), 1, "{findings:?}");
            assert_eq!(findings[0].rule_id, "cv.ecs-privileged");
        }
    }
}

/// The task's own setting is one finding, however many containers it has.
#[test]
fn a_task_that_shares_the_host_s_namespaces_is_a_finding() {
    let task = json!({"pid_mode": "host", "ipc_mode": "task", "network_mode": "host"});
    for read in both(&task, &json!([]), &json!({})) {
        let one = said(&read, rules::ECS_PRIVILEGED.id, "ECS task ");
        assert_eq!(found(one), "pid_mode: host, network_mode: host");
        assert_eq!(read.evidence.findings.len(), 1);
    }
}

/// AWS leaves them off unless asked, and the table of defaults does not say so, so nothing is credited.
#[test]
fn one_that_asks_for_nothing_is_neither_a_finding_nor_a_credit() {
    let task = json!({"pid_mode": "task", "ipc_mode": "none", "network_mode": "awsvpc"});
    let container = json!({"privileged": false, "linuxParameters": {"capabilities": {"add": [], "drop": ["ALL"]}}});
    for read in both(&task, &json!([]), &container) {
        assert!(matches!(privileged(&read), Some(Outcome::Unknown { .. })));
        let of_task = said(&read, rules::ECS_PRIVILEGED.id, "ECS task ");
        assert!(matches!(of_task, Some(Outcome::Unknown { .. })));
        assert!(mounted(&read).is_none());
        assert!(read.evidence.findings.is_empty() && read.evidence.verified.is_empty());
    }
}

/// The one capability AWS lets a task add on Fargate, and only where the task can run nowhere else.
#[test]
fn a_debugger_s_capability_is_no_finding_on_fargate_alone() {
    let container = |name: &str| json!({"linuxParameters": {"capabilities": {"add": [name]}}});
    for (on, name, findings) in [
        (json!(["FARGATE"]), "SYS_PTRACE", 0),
        (json!(["FARGATE"]), "SYS_ADMIN", 1),
        (json!(["FARGATE", "EC2"]), "SYS_PTRACE", 1),
        (json!([]), "SYS_PTRACE", 1),
    ] {
        for read in both(
            &json!({"requires_compatibilities": on}),
            &json!([]),
            &container(name),
        ) {
            assert_eq!(read.evidence.findings.len(), findings, "{on} {name}");
            let named = read.read_past.iter().any(|p| {
                p.settings
                    .contains(&format!("linuxParameters.capabilities.add: {name}"))
            });
            assert_eq!(named, findings == 0, "it is named: {:?}", read.read_past);
        }
    }
}

#[test]
fn a_mount_that_gives_the_host_is_a_finding() {
    let mount = |path: &str, more: &Value| {
        let mut point = json!({"sourceVolume": "v", "containerPath": "/in"});
        point
            .as_object_mut()
            .unwrap()
            .extend(more.as_object().unwrap().clone());
        let volumes = json!([{"name": "v", "host_path": path}, {"name": "w"}]);
        both(&json!({}), &volumes, &json!({"mountPoints": [point]}))
    };
    let read_only = json!({"readOnly": true});
    for (path, more, says) in [
        // Read-only does not keep orders from going through a socket.
        (
            "/var/run/docker.sock",
            &read_only,
            "/var/run/docker.sock, read-only as volume `v` (",
        ),
        ("/run/containerd/containerd.sock", &read_only, "the socket"),
        (
            "/",
            &read_only,
            "a folder that holds the node's container engine's socket",
        ),
        ("/etc", &json!({}), "/etc as volume `v` ("),
        ("/etc", &json!({"readOnly": false}), "/etc as volume `v` ("),
        ("/home/ec2-user/.ssh", &read_only, "SSH keys"),
    ] {
        for read in mount(path, more) {
            assert!(found(mounted(&read)).contains(says), "{path}: {read:?}");
            assert_eq!(read.evidence.findings.len(), 1);
        }
    }
    for (path, more) in [("/srv/app-data", &json!({})), ("/etc", &read_only)] {
        for read in mount(path, more) {
            assert!(mounted(&read).is_none(), "{path}: {read:?}");
            let past = &read.read_past[0].settings;
            assert!(past.contains(&format!("mountPoints: {path}")), "{past:?}");
        }
    }
}

/// A volume that no container mounts gives nobody anything, and one that is no folder of the host is no folder of it.
#[test]
fn a_volume_is_judged_where_it_is_mounted() {
    let volumes = json!([{"name": "sock", "host_path": "/var/run/docker.sock"}, {"name": "data"}]);
    let points =
        json!({"mountPoints": [{"sourceVolume": "data", "containerPath": "/var/run/docker.sock"}]});
    for read in both(&json!({}), &volumes, &points) {
        assert!(mounted(&read).is_none(), "{read:?}");
        assert!(
            read.read_past[0]
                .settings
                .contains(&"mountPoints".to_owned())
        );
    }
}

fn source(task: &str, container: &str) -> String {
    format!(
        "resource \"aws_ecs_task_definition\" \"web\" {{\n{task}\n  container_definitions = jsonencode([{{\n    \
         name = \"web\"\n    image = \"shop/web:1\"\n{container}\n  }}])\n}}\n"
    )
}

/// Each may come to nothing or to the whole host, so it is neither a finding nor passed over.
#[test]
fn what_terraform_works_out_is_not_assessed() {
    for container in [
        "privileged = var.on",
        "linuxParameters = var.linux",
        "linuxParameters = { capabilities = var.capabilities }",
        "linuxParameters = { capabilities = { add = var.added } }",
        "linuxParameters = { capabilities = { add = [var.one] } }",
        "linuxParameters = { capabilities = { add = [\"${var.one}\"] } }",
        "linuxParameters = { (var.key) = { add = [\"SYS_ADMIN\"] } }",
        "linuxParameters = { capabilities = { (var.key) = [\"SYS_ADMIN\"] } }",
    ] {
        let read = checked(&[("main.tf", &source("", container))]);
        let Some(Outcome::Unknown { why }) = privileged(&read) else {
            panic!("{container}: {read:?}")
        };
        assert!(why.contains("Terraform works out"), "{container}: {why}");
    }
    for task in [
        "pid_mode = var.mode",
        "network_mode = var.on ? \"host\" : \"bridge\"",
    ] {
        let read = checked(&[("main.tf", &source(task, ""))]);
        let Some(Outcome::Unknown { why }) = said(&read, rules::ECS_PRIVILEGED.id, "ECS task ")
        else {
            panic!("{task}: {read:?}")
        };
        assert!(why.contains("Terraform works out"), "{task}: {why}");
    }
    const SOCKET: &str = "volume {\n name = \"v\"\n host_path = \"/var/run/docker.sock\"\n }";
    let mount = "mountPoints = [{ sourceVolume = \"v\", containerPath = \"/in\" }]";
    for (task, container) in [
        ("volume {\n name = \"v\"\n host_path = var.path\n }", mount),
        (
            "volume {\n name = var.name\n host_path = \"/var/run/docker.sock\"\n }",
            mount,
        ),
        (
            "dynamic \"volume\" {\n for_each = var.all\n content {}\n }",
            mount,
        ),
        (SOCKET, "mountPoints = var.points"),
        (SOCKET, "mountPoints = [var.point]"),
        (
            SOCKET,
            "mountPoints = [{ sourceVolume = var.v, containerPath = \"/in\" }]",
        ),
        (
            "volume {\n name = \"v\"\n host_path = \"/etc\"\n }",
            "mountPoints = [{ sourceVolume = \"v\", containerPath = \"/in\", readOnly = var.ro }]",
        ),
    ] {
        let read = checked(&[("main.tf", &source(task, container))]);
        assert!(
            matches!(mounted(&read), Some(Outcome::Unknown { .. })),
            "{task} {container}: {read:?}"
        );
    }
    // The setup: written out, the last two are findings.
    let read = checked(&[("main.tf", &source(SOCKET, mount))]);
    assert!(found(mounted(&read)).starts_with("/var/run/docker.sock as volume"));
}

/// Terraform lays an override over a task one setting at a time, and all its `volume` blocks at once.
#[test]
fn an_override_takes_the_place_of_what_it_sets_and_no_more() {
    let base = source(
        "  pid_mode = \"host\"\n  network_mode = \"host\"\n  volume {\n    name = \"v\"\n    host_path = \"/etc\"\n  }",
        "    mountPoints = [{ sourceVolume = \"v\", containerPath = \"/in\" }]",
    );
    let over = |settings: &str| {
        let text = format!("resource \"aws_ecs_task_definition\" \"web\" {{\n{settings}\n}}\n");
        checked(&[("main.tf", &base), ("override.tf", &text)])
    };
    let task = |read: &Checked| found(said(read, rules::ECS_PRIVILEGED.id, "ECS task ")).to_owned();
    let read = over("  cpu = 256");
    assert_eq!(task(&read), "pid_mode: host, network_mode: host");
    assert!(found(mounted(&read)).starts_with("/etc as volume"));
    let read = over("  pid_mode = null\n  ipc_mode = \"host\"\n  volume {\n    name = \"v\"\n  }");
    assert_eq!(task(&read), "ipc_mode: host, network_mode: host");
    assert!(mounted(&read).is_none(), "{read:?}");
    // It is said of the one task, which a count of none leaves unmade.
    let read = over("  count = 0");
    assert!(read.evidence.findings.is_empty(), "{read:?}");
}

/// A plan names every setting a task can have. Those nobody set say nothing, and each kind of resource is named once.
#[test]
fn what_a_plan_holds_that_no_rule_speaks_of_is_named() {
    let task = json!({"address": "aws_ecs_task_definition.web", "mode": "managed", "type": "aws_ecs_task_definition",
        "name": "web", "values": {"family": "web", "cpu": "256", "pid_mode": null, "skip_destroy": false,
        "network_mode": "awsvpc", "placement_constraints": [], "proxy_configuration": [], "tags": {"a": "b"},
        "volume": [{"name": "v", "host_path": "", "efs_volume_configuration": [{"file_system_id": "fs-1"}]}],
        "container_definitions": "[{\"name\": \"web\", \"image\": \"x\", \"cpu\": 1}]"}});
    let other =
        |kind: &str, mode: &str| json!({"address": "x", "mode": mode, "type": kind, "name": "x"});
    let plan = json!({"format_version": "1.2", "planned_values": {"root_module": {
        "resources": [task, other("aws_s3_bucket", "managed"), other("aws_ami", "data")],
        "child_modules": [{"resources": [other("aws_s3_bucket", "managed"), other("aws_vpc", "managed")]}]}}});
    let read = checked(&[("plan.json", &plan.to_string())]);
    let named: Vec<(&str, Vec<&str>)> = read
        .read_past
        .iter()
        .map(|p| {
            let settings = p.settings.iter().map(String::as_str).collect();
            (p.part.as_str(), settings)
        })
        .collect();
    assert_eq!(
        named,
        [
            ("`aws_ecs_task_definition.web`", vec!["cpu", "volume"]),
            (
                "ECS container `web` of `aws_ecs_task_definition.web`",
                vec!["cpu"]
            ),
            ("the Terraform plan", vec!["aws_s3_bucket", "aws_vpc"]),
        ]
    );
}

/// AWS adds to what Docker gives every container, so adding one of those hands over nothing (backlog 1083).
#[test]
fn adding_what_docker_gives_every_container_is_no_finding_and_anything_beyond_is() {
    let container = |names: &[&str]| json!({"linuxParameters": {"capabilities": {"add": names}}});
    let given = [
        "AUDIT_WRITE",
        "CHOWN",
        "DAC_OVERRIDE",
        "FOWNER",
        "FSETID",
        "KILL",
        "MKNOD",
        "NET_BIND_SERVICE",
        "NET_RAW",
        "SETFCAP",
        "SETGID",
        "SETPCAP",
        "SETUID",
        "SYS_CHROOT",
    ];
    for read in both(&json!({}), &json!([]), &container(&given)) {
        assert!(
            read.evidence.findings.is_empty() && read.evidence.verified.is_empty(),
            "{:?}",
            read.evidence
        );
        assert!(matches!(privileged(&read), Some(Outcome::Unknown { .. })));
    }
    for beyond in [
        "SYS_ADMIN",
        "CHOWNS",
        "CHOWN,SYS_ADMIN",
        "SETUID SYS_PTRACE",
        "ALL",
    ] {
        for read in both(
            &json!({}),
            &json!([]),
            &container(&["CHOWN", beyond, "SETGID"]),
        ) {
            assert_eq!(
                found(privileged(&read)),
                format!("linuxParameters.capabilities.add: {beyond}")
            );
        }
    }
}
