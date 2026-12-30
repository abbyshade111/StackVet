//! Containers written out in Terraform's own files (backlog 1039): what is judged, what is not and says so, and files made
//! to look safe that are not credited.

use crate::outcome::{Assessed, Outcome};
use crate::unit::Layer;
use crate::{Checked, check, defaults, rules};
use sv_frameworks::scratch::Scratch;

fn checked(test: &str, files: &[(&str, &str)]) -> Checked {
    let root = Scratch::new(format!("cv-terraform-source-{test}"));
    for (path, text) in files {
        let path = root.path().join(path);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }
    check(root.path(), &defaults::Table::load().unwrap())
}

/// A task whose container definitions are `written`, with `more` beside them.
fn task(written: &str, more: &str) -> String {
    format!(
        "resource \"aws_ecs_task_definition\" \"web\" {{\n  family = \"web\"\n{more}  container_definitions = {written}\n}}\n"
    )
}

fn container(settings: &str) -> String {
    task(
        &format!(
            "jsonencode([{{\n    name = \"web\"\n    image = \"shop/web:1\"\n{settings}\n  }}])"
        ),
        "",
    )
}

fn of<'a>(checked: &'a Checked, rule: &str) -> &'a Assessed {
    let mut all = checked.assessed.iter().filter(|a| a.rule_id == rule);
    let one = all
        .next()
        .unwrap_or_else(|| panic!("nothing of {rule}: {checked:?}"));
    assert!(all.next().is_none(), "more than one of {rule}: {checked:?}");
    one
}

/// Whether nothing was said of any container: the task itself is still asked what it shares with the host.
fn no_container(checked: &Checked) -> bool {
    checked
        .assessed
        .iter()
        .all(|a| a.unit.starts_with("ECS task "))
}

fn root(checked: &Checked) -> &Outcome {
    &of(checked, rules::CONTAINER_ROOT.id).outcome
}

fn why(outcome: &Outcome) -> &str {
    let Outcome::Unknown { why } = outcome else {
        panic!("it was settled: {outcome:?}")
    };
    why
}

const EXPRESS: (&str, &str) = (
    "package.json",
    "{\"dependencies\":{\"express\":\"4.21.2\"}}",
);

#[test]
fn a_container_written_out_is_judged_where_it_is_written() {
    let read = checked(
        "root",
        &[("infra/main.tf", &container("    user = \"root\""))],
    );
    assert_eq!(
        read.read,
        [(Layer::TerraformSource, "infra/main.tf".to_owned())]
    );
    let one = of(&read, rules::CONTAINER_ROOT.id);
    assert_eq!(
        one.unit,
        "ECS container `web` of `aws_ecs_task_definition.web` in infra/main.tf"
    );
    let Outcome::SetUnsafe { value, at } = &one.outcome else {
        panic!("{one:?}")
    };
    assert_eq!((value.as_str(), at.line), ("root", 6));
    assert_eq!(read.evidence.findings.len(), 1);

    let safe = checked(
        "not-root",
        &[("main.tf", &container("    user = \"1000\""))],
    );
    assert!(matches!(root(&safe), Outcome::SetSafe { .. }), "{safe:?}");
    assert!(safe.in_part.is_empty() && safe.unread.is_empty());
}

#[test]
fn json_in_a_text_is_judged_too() {
    let text = task(
        "<<EOF\n[\n  {\n    \"name\": \"web\",\n    \"image\": \"${var.image}\",\n    \"user\": \"0\"\n  }\n]\nEOF",
        "",
    );
    let read = checked("heredoc", &[("main.tofu", &text)]);
    let Outcome::SetUnsafe { at, .. } = root(&read) else {
        panic!("{read:?}")
    };
    assert_eq!(at.line, 8);
}

#[test]
fn a_setting_left_out_is_judged_by_the_default() {
    let text = container("").replace("shop/web:1", "node:22");
    let read = checked("missing", &[("main.tf", &text), EXPRESS]);
    assert!(matches!(root(&read), Outcome::MissingDefaultUnsafe { .. }));
    assert!(matches!(
        of(&read, rules::NODE_ENV.id).outcome,
        Outcome::MissingDefaultUnsafe { .. }
    ));
}

#[test]
fn a_value_terraform_works_out_is_not_assessed() {
    for user in [
        "var.user",
        "local.user",
        "\"${var.user}\"",
        "\"${var.user}:1000\"",
        "var.x ? \"root\" : \"app\"",
        "\"%{ if var.x }root%{ else }app%{ endif }\"",
        "lower(\"ROOT\")",
        "true",
        "<<EOF\napp\nEOF",
    ] {
        let read = checked(
            "worked-out",
            &[("main.tf", &container(&format!("    user = {user}")))],
        );
        why(root(&read));
        assert!(read.evidence.findings.is_empty(), "{user}");
    }
}

#[test]
fn containers_that_are_not_written_out_are_named() {
    for (written, says) in [
        (
            "templatefile(\"web.json\", {})",
            "the file `web.json`, which cv does not find",
        ),
        ("file(\"web.json\")", "the file `web.json`"),
        ("jsonencode(local.containers)", "`local.containers`"),
        (
            "jsonencode(concat([{ user = \"root\" }], []))",
            "the function `concat`",
        ),
        (
            "jsonencode([for c in var.all : c])",
            "`[for c in var.all : c]`",
        ),
        ("module.web.json", "`module.web.json`"),
        (
            "<<EOF\n[%{ if var.x }{}%{ endif }]\nEOF",
            "parts that Terraform fills in",
        ),
    ] {
        let read = checked("not-written", &[("main.tf", &task(written, ""))]);
        assert!(no_container(&read), "{written}: {read:?}");
        let [part] = read.in_part.as_slice() else {
            panic!("{written}: {:?}", read.in_part)
        };
        assert_eq!(part.part, "the containers of `aws_ecs_task_definition.web`");
        assert!(part.why.contains(says), "{written}: {}", part.why);
        assert!(part.why.contains("terraform show -json"), "{}", part.why);
    }
}

#[test]
fn one_container_that_is_not_written_out_does_not_hide_the_others() {
    let text = task(
        "jsonencode([\n  { name = \"a\", image = \"x\", user = \"root\" },\n  var.sidecar,\n  merge({ user = \"1000\" }, var.more)\n])",
        "",
    );
    let read = checked("sidecar", &[("main.tf", &text)]);
    assert!(matches!(root(&read), Outcome::SetUnsafe { .. }));
    let said: Vec<(usize, bool)> = read
        .in_part
        .iter()
        .map(|p| {
            (
                p.line,
                p.why.contains("var.sidecar") || p.why.contains("`merge`"),
            )
        })
        .collect();
    assert_eq!(said, [(5, true), (6, true)]);
}

/// What makes it doubtful, the files, and what the report says of it.
type Case = (&'static str, Vec<(&'static str, String)>, &'static str);

/// Each says `user = "1000"`, and something else says that it may not be so. None is credited.
#[test]
fn a_file_made_to_look_safe_is_not_credited() {
    let safe = "    user = \"1000\"";
    let with = |more: &str| {
        task(
            "jsonencode([{ name = \"web\", image = \"shop/web:1\", user = \"1000\" }])",
            more,
        )
    };
    let again = |text: &str| text.replace("  family = \"web\"\n", "");
    let cases: Vec<Case> = vec![
        (
            "an override with containers of its own",
            vec![
                ("main.tf", with("")),
                ("web_override.tf", again(&task("var.containers", ""))),
            ],
            "web_override.tf line 2 takes its place",
        ),
        (
            "an override cv cannot read",
            vec![
                ("main.tf", with("")),
                ("override.tf", "a = \"\n".to_owned()),
            ],
            "override.tf can take its place",
        ),
        (
            "an override written as JSON",
            vec![("main.tf", with("")), ("override.tf.json", "{}".to_owned())],
            "override.tf.json can take its place",
        ),
        (
            "a count",
            vec![("main.tf", with("  count = var.on ? 1 : 0\n"))],
            "`count` decides",
        ),
        (
            "a count of none",
            vec![("main.tf", with("  count = 0\n"))],
            "Terraform makes none",
        ),
        (
            "for_each",
            vec![("main.tf", with("  for_each = var.all\n"))],
            "`for_each` decides",
        ),
        (
            "a count an override adds",
            vec![
                ("main.tf", with("")),
                (
                    "override.tf",
                    "resource \"aws_ecs_task_definition\" \"web\" {\n  count = var.on\n}\n"
                        .to_owned(),
                ),
            ],
            "`count` decides",
        ),
        (
            "containers Terraform leaves alone",
            vec![(
                "main.tf",
                with("  lifecycle {\n    ignore_changes = [tags, container_definitions]\n  }\n"),
            )],
            "`ignore_changes`",
        ),
        (
            "everything left alone",
            vec![(
                "main.tf",
                with("  lifecycle {\n    ignore_changes = all\n  }\n"),
            )],
            "`ignore_changes`",
        ),
        (
            "OpenTofu's switch",
            vec![(
                "main.tf",
                with("  lifecycle {\n    enabled = var.on\n  }\n"),
            )],
            "`enabled` decides",
        ),
        (
            "a setting whose name is worked out",
            vec![(
                "main.tf",
                container(&format!("{safe}\n    (var.key) = \"root\"")),
            )],
            "whose name Terraform works out",
        ),
        (
            "a privileged container",
            vec![(
                "main.tf",
                container(&format!("{safe}\n    privileged = true")),
            )],
            "privileged",
        ),
        (
            "a container that may be privileged",
            vec![(
                "main.tf",
                container(&format!("{safe}\n    privileged = var.on")),
            )],
            "privileged",
        ),
    ];
    // The setup: with nothing in doubt, it is credited.
    let plain = checked("plain", &[("main.tf", &with("  count = 2\n"))]);
    assert!(matches!(root(&plain), Outcome::SetSafe { .. }), "{plain:?}");
    for (what, files, says) in cases {
        let files: Vec<(&str, &str)> = files.iter().map(|(p, t)| (*p, t.as_str())).collect();
        let read = checked("looks-safe", &files);
        assert!(
            why(root(&read)).contains(says),
            "{what}: {}",
            why(root(&read))
        );
        assert!(read.evidence.verified.is_empty(), "{what}");
    }
}

#[test]
fn a_setting_written_twice_leaves_its_container_unread() {
    for twice in [
        "user = \"root\"\n    user = \"1000\"",
        "User = \"root\"\n    user = \"1000\"",
    ] {
        let read = checked("twice", &[("main.tf", &container(&format!("    {twice}")))]);
        assert!(no_container(&read), "{read:?}");
        assert!(read.in_part[0].why.contains("sets `user` twice"));
    }
    // AWS's provider reads a setting's name whatever its letters' case.
    let read = checked("case", &[("main.tf", &container("    User = \"root\""))]);
    assert!(matches!(root(&read), Outcome::SetUnsafe { .. }));
}

#[test]
fn a_finding_stands_when_only_whether_it_is_made_is_in_doubt() {
    let made = |more: &str, user: &str| {
        let text = task(
            &format!("jsonencode([{{ name = \"web\", image = \"node:22\"{user} }}])"),
            more,
        );
        checked("stands", &[("main.tf", &text)])
    };
    for user in ["", ", user = \"root\""] {
        assert_eq!(made("  count = var.on\n", user).evidence.findings.len(), 1);
        assert_eq!(made("  count = 0\n", user).evidence.findings.len(), 0);
    }
    // One whose name is worked out may be the one left out, and takes the place of none.
    assert_eq!(made("", ", (var.k) = 1").evidence.findings.len(), 0);
    assert_eq!(
        made("", ", (var.k) = 1, user = \"0\"")
            .evidence
            .findings
            .len(),
        1
    );
}

#[test]
fn what_an_override_says_is_judged_in_its_place() {
    let base = container("    user = \"root\"");
    let read = checked(
        "override",
        &[
            ("main.tf", &base),
            ("override.tf", &container("    user = \"1000\"")),
            // Another folder is another module, whose resource of the same name is its own.
            ("other/main.tf", &base),
        ],
    );
    let said: Vec<(&str, &str)> = read
        .assessed
        .iter()
        .filter(|a| a.rule_id == rules::CONTAINER_ROOT.id)
        .map(|a| (a.unit_at.file.as_str(), a.outcome.name()))
        .collect();
    assert_eq!(
        said,
        [
            ("main.tf", "not assessed"),
            ("other/main.tf", "set, unsafe"),
            ("override.tf", "set, safe"),
        ]
    );
}

#[test]
fn an_environment_that_is_partly_worked_out_settles_nothing() {
    let env = |list: &str| {
        let text = container(&format!("    environment = {list}")).replace("shop/web:1", "node:22");
        let read = checked("environment", &[("main.tf", &text), EXPRESS]);
        of(&read, rules::NODE_ENV.id).outcome.clone()
    };
    let named = "{ name = \"NODE_ENV\", value = \"production\" }";
    assert!(matches!(
        env(&format!("[{named}]")),
        Outcome::SetSafe { .. }
    ));
    assert!(matches!(
        env(&format!("[{}]", named.replace("production", "development"))),
        Outcome::SetUnsafe { .. }
    ));
    for list in [
        format!("[{named}, var.more]"),
        format!("[{named}, {{ name = var.name, value = \"development\" }}]"),
        format!("[{named}, {{ (var.key) = \"NODE_ENV\", value = \"development\" }}]"),
        "[{ name = \"NODE_ENV\", value = var.env }]".to_owned(),
        "[{ name = \"NODE_ENV\", value = \"%{ if var.x }development%{ endif }\" }]".to_owned(),
        "var.environment".to_owned(),
        "concat([], var.environment)".to_owned(),
    ] {
        why(&env(&list));
    }
    let files = "[]\n    environmentFiles = [{ value = \"arn:x\", type = \"s3\" }]";
    assert!(why(&env(files)).contains("environmentFiles"));
    let secret = "[]\n    secrets = [{ name = \"NODE_ENV\", valueFrom = \"arn:x\" }]";
    why(&env(secret));
}

fn plan(address: &str, containers: serde_json::Value) -> String {
    let name = address.rsplit('.').next().unwrap();
    serde_json::json!({"format_version": "1.2", "planned_values": {"root_module": {"resources": [
        {"address": address, "type": "aws_ecs_task_definition", "name": name,
         "values": {"container_definitions": containers}}
    ]}}})
    .to_string()
}

#[test]
fn a_plan_beside_the_source_answers_what_the_source_cannot() {
    let source = task("jsonencode(var.containers)", "");
    let of_web = "aws_ecs_task_definition.web";
    let holds = |containers| plan(of_web, containers);
    let gaps = |plan: String| {
        checked("plan", &[("main.tf", &source), ("plan.json", &plan)])
            .in_part
            .len()
    };
    assert_eq!(gaps(holds(serde_json::json!("[]"))), 0);
    assert_eq!(
        gaps(holds(serde_json::Value::Null)),
        1,
        "the plan does not know them"
    );
    let other = plan("aws_ecs_task_definition.api", serde_json::json!("[]"));
    assert_eq!(gaps(other), 1, "the plan is of another task");
}

/// A plan's privileged container was credited as not running as root until 30 December 2026.
#[test]
fn a_privileged_container_in_a_plan_is_not_credited() {
    let user = |privileged: bool| {
        let one = serde_json::json!([{"name": "web", "image": "x", "user": "1000", "privileged": privileged}]);
        let text = plan(
            "aws_ecs_task_definition.web",
            serde_json::json!(one.to_string()),
        );
        checked("plan-privileged", &[("plan.json", &text)])
    };
    assert!(matches!(root(&user(false)), Outcome::SetSafe { .. }));
    assert!(why(root(&user(true))).contains("the container is privileged"));
}

#[test]
fn what_no_rule_speaks_of_is_named() {
    let text = "module \"vpc\" {\n  source = \"terraform-aws-modules/vpc/aws\"\n}\nmodule \"here\" {\n  source = \"./here\"\n}\n\
                resource \"aws_s3_bucket\" \"a\" {}\nresource \"aws_s3_bucket\" \"b\" {}\ndata \"aws_ami\" \"c\" {}\n"
        .to_owned()
        + &container("    linuxParameters = { initProcessEnabled = true }\n    cpu = 1").replace(
            "  family = \"web\"\n",
            "  family = \"web\"\n  ephemeral_storage {\n    size_in_gib = 30\n  }\n  volume {\n    name = \"v\"\n    configure_at_launch = true\n  }\n",
        );
    let read = checked("past", &[("main.tf", &text)]);
    let said: Vec<(&str, usize, Vec<&str>)> = read
        .read_past
        .iter()
        .map(|p| {
            let settings = p.settings.iter().map(String::as_str).collect();
            (p.part.as_str(), p.line, settings)
        })
        .collect();
    assert_eq!(
        said,
        [
            (
                "ECS container `web` of `aws_ecs_task_definition.web`",
                19,
                vec!["cpu", "linuxParameters.initProcessEnabled"]
            ),
            (
                "`aws_ecs_task_definition.web`",
                10,
                vec!["ephemeral_storage", "volume"]
            ),
            ("the Terraform file", 1, vec!["module.vpc", "aws_s3_bucket"]),
        ]
    );
}

#[test]
fn a_file_that_is_not_read_is_named_and_a_downloaded_module_is_not_the_app_s() {
    let bad = container("    user = \"root\"");
    let read = checked(
        "files",
        &[
            ("broken.tf", "a = \"\n"),
            ("main.tf.json", "{}"),
            (".terraform/modules/ecs/main.tf", &bad),
            ("terraform.tfvars", "user = \"root\"\n"),
            ("examples/main.tf", &bad),
        ],
    );
    let unread: Vec<&str> = read.unread.iter().map(|u| u.file.as_str()).collect();
    assert_eq!(unread, ["broken.tf", "main.tf.json"]);
    assert!(read.unread[0].why.contains("line 2"), "{:?}", read.unread);
    assert!(read.read.is_empty() && read.assessed.is_empty());
    let aside: Vec<(&str, &str)> = read
        .left_out
        .iter()
        .map(|l| (l.file.as_str(), l.kind))
        .collect();
    assert_eq!(aside, [("examples/main.tf", "Terraform source")]);
}
