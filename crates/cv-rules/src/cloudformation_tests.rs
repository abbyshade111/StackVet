//! CloudFormation's templates (backlog 1036): the same task gives the answers Terraform's files give, what CloudFormation
//! works out is never taken for what it is not, and no template that was not read whole goes unmentioned.

use crate::outcome::Outcome;
use crate::unit::Layer;
use crate::{Checked, check, defaults};
use sv_frameworks::scratch::Scratch;

const EXPRESS: (&str, &str) = ("package.json", r#"{"dependencies": {"express": "^5.0.0"}}"#);

fn checked(files: &[(&str, &str)]) -> Checked {
    let root = Scratch::new("cv-cloudformation");
    for (path, text) in files {
        std::fs::write(root.path().join(path), text).unwrap();
    }
    check(root.path(), &defaults::Table::load().unwrap())
}

/// A template of one task with one container. `task` is indented by six spaces, `container` by ten.
fn template(task: &str, container: &str) -> String {
    format!(
        "Resources:\n  Web:\n    Type: AWS::ECS::TaskDefinition\n    Properties:\n{task}      ContainerDefinitions:\n        - Name: web\n          Image: node:22\n{container}"
    )
}

fn one(task: &str, container: &str) -> Checked {
    let checked = checked(&[EXPRESS, ("template.yaml", &template(task, container))]);
    assert!(
        checked
            .read
            .contains(&(Layer::CloudFormation, "template.yaml".to_owned())),
        "the template was not read: {:?} {:?}",
        checked.read,
        checked.unread
    );
    checked
}

fn said<'a>(checked: &'a Checked, rule: &str, of: &str) -> &'a Outcome {
    let all: Vec<_> = checked
        .assessed
        .iter()
        .filter(|a| a.rule_id == rule && a.unit.starts_with(of))
        .collect();
    assert_eq!(all.len(), 1, "{rule} of {of}: {all:?}");
    &all[0].outcome
}

/// The value a finding rests on, and its line.
fn finding(outcome: &Outcome) -> (&str, usize) {
    match outcome {
        Outcome::SetUnsafe { value, at } => (value, at.line),
        other => panic!("no finding: {other:?}"),
    }
}

fn unknown(outcome: &Outcome) -> &str {
    match outcome {
        Outcome::Unknown { why } => why,
        other => panic!("settled: {other:?}"),
    }
}

const ROOT: &str = "cv.container-root";
const HOST: &str = "cv.ecs-privileged";
const PATH: &str = "cv.ecs-host-path";
const NODE: &str = "cv.express-node-env";

#[test]
fn a_task_is_judged_by_the_rules_terraforms_is_at_its_own_lines_and_by_its_own_names() {
    let task = "      PidMode: host\n      Volumes:\n        - Name: all\n          Host:\n            SourcePath: /\n";
    let container = "          User: root\n          Privileged: true\n          LinuxParameters:\n            Capabilities:\n              Add: [SYS_ADMIN]\n          MountPoints:\n            - SourceVolume: all\n              ContainerPath: /host\n          Environment:\n            - Name: NODE_ENV\n              Value: development\n";
    let checked = one(task, container);
    assert_eq!(
        finding(said(&checked, HOST, "ECS task `Web`")),
        ("PidMode: host", 5)
    );
    let of = "ECS container `web` of `Web`";
    assert_eq!(finding(said(&checked, ROOT, of)), ("root", 13));
    assert_eq!(finding(said(&checked, NODE, of)), ("development", 23));
    let (value, line) = finding(said(&checked, HOST, of));
    assert!(
        value.contains("privileged: true") && value.contains("SYS_ADMIN"),
        "{value}"
    );
    assert_eq!(line, 14);
    let (value, line) = finding(said(&checked, PATH, of));
    assert!(value.starts_with("/ as volume `all`"), "{value}");
    assert_eq!(line, 19);
    assert!(checked.read_past.is_empty(), "{:?}", checked.read_past);
}

/// A user of its own is no comfort in a container that holds the host's devices, whatever the user is.
#[test]
fn a_privileged_containers_user_is_never_credited() {
    let checked = one("", "          User: app\n          Privileged: true\n");
    let why = unknown(said(&checked, ROOT, "ECS container `web`"));
    assert!(why.contains("privileged"), "{why}");
}

#[test]
fn a_template_written_with_all_of_it_indented_is_read() {
    let text: String = template("", "          User: root\n")
        .lines()
        .map(|line| format!("  {line}\n"))
        .collect();
    let checked = checked(&[("template.yaml", &format!("---\n\n# A note\n{text}"))]);
    let (value, line) = finding(said(&checked, ROOT, "ECS container `web`"));
    assert_eq!((value, line), ("root", 11));
}

/// Two on one line: which was meant is not known, so neither is quoted.
#[test]
fn a_tag_is_quoted_only_where_it_is_the_settings_own() {
    let line = "        - {Name: b, Image: !Ref Image, User: !Ref User}\n";
    let checked = one("", line);
    let why = unknown(said(&checked, ROOT, "ECS container `b`"));
    assert!(
        why.contains("a YAML tag or alias") && !why.contains("!Ref"),
        "{why}"
    );
}

#[test]
fn json_is_read_as_yaml_is_with_tabs_and_on_one_line() {
    let spread = "{\n\t\"AWSTemplateFormatVersion\": \"2010-09-09\",\n\t\"Resources\": {\n\t\t\"Web\": {\n\t\t\t\"Type\": \"AWS::ECS::TaskDefinition\",\n\t\t\t\"Properties\": {\"ContainerDefinitions\": [\n\t\t\t\t{\"Name\": \"web\", \"Image\": \"a\", \"Privileged\": true}\n\t\t\t]}\n\t\t}\n\t}\n}\n";
    for (name, text, line) in [
        ("stack.json", spread.to_owned(), 7),
        ("web.template", spread.to_owned(), 7),
        ("one.json", spread.replace(['\n', '\t'], ""), 1),
    ] {
        let checked = checked(&[(name, &text)]);
        let (value, at) = finding(said(&checked, HOST, "ECS container"));
        assert_eq!((value, at), ("privileged: true", line), "{name}");
    }
}

/// Each of these looks like a safe setting, or like none, to a reader that does not know who fills it in.
#[test]
fn what_cloudformation_works_out_is_neither_credited_nor_a_finding() {
    let of = "ECS container `web` of `Web`";
    for user in [
        "!Ref AppUser",
        "!If [InProd, app, !Ref \"AWS::NoValue\"]",
        "{Ref: AppUser}",
        "{\"Fn::If\": [InProd, app, root]}",
        "'{{resolve:ssm:/shop/user}}'",
        "!Sub 'app'",
    ] {
        let checked = one("", &format!("          User: {user}\n"));
        let why = unknown(said(&checked, ROOT, of));
        assert!(why.contains("line 8"), "{user}: {why}");
    }
    // A name written out is credited, so the cases above were not turned away for something else.
    let app = one("", "          User: app\n");
    assert!(matches!(said(&app, ROOT, of), Outcome::SetSafe { .. }));

    let env = "          Environment:\n            - Name: NODE_ENV\n              Value: '{{resolve:ssm:/shop/env}}'\n";
    unknown(said(&one("", env), NODE, of));
    for (written, says) in [
        ("!Ref Privileged", "CloudFormation works out"),
        ("yes", "cv cannot read"),
    ] {
        let checked = one("", &format!("          Privileged: {written}\n"));
        let why = unknown(said(&checked, HOST, of));
        assert!(why.contains(says) && !why.contains("Terraform"), "{why}");
    }
    let mode = one("      NetworkMode: !Ref Mode\n", "");
    let why = unknown(said(&mode, HOST, "ECS task"));
    assert!(why.contains("NetworkMode: ${!Ref Mode}"), "{why}");
    // Which volumes there are is not known, so a mount of one is no safe one.
    for volumes in [
        "!Ref Volumes",
        "[!If [A, {Name: data}, {Name: data}]]",
        "[{Name: data, Host: !Ref Host}]",
        "[{Name: data, Host: {Ref: Host}}]",
    ] {
        let mount = "          MountPoints: [{SourceVolume: data, ContainerPath: /d}]\n";
        let checked = one(&format!("      Volumes: {volumes}\n"), mount);
        unknown(said(&checked, PATH, of));
    }
}

/// A resource that may not be made, or not as it is written, is never credited.
#[test]
fn what_may_change_a_task_takes_its_credit_away() {
    let whole = template("", "          User: app\n");
    let of = "ECS container `web` of `Web`";
    let with = |text: &str| {
        let checked = checked(&[EXPRESS, ("template.yaml", text)]);
        said(&checked, ROOT, of).clone()
    };
    assert!(matches!(with(&whole), Outcome::SetSafe { .. }));
    let sam = format!("Transform: AWS::Serverless-2016-10-31\n{whole}");
    assert!(matches!(with(&sam), Outcome::SetSafe { .. }));
    for (what, text) in [
        ("a macro", format!("Transform: [OurMacro]\n{whole}")),
        (
            "an include",
            format!("Transform:\n  Name: AWS::Include\n{whole}"),
        ),
        (
            "a transform function",
            format!("Fn::Transform:\n  Name: Ours\n{whole}"),
        ),
        (
            "a condition",
            whole.replace("    Properties:", "    Condition: InProd\n    Properties:"),
        ),
        (
            "settings brought in",
            whole.replace(
                "    Properties:\n",
                "    Properties:\n      Fn::Transform: {Name: AWS::Include}\n",
            ),
        ),
    ] {
        assert_ne!(text, whole, "{what}");
        assert!(
            matches!(with(&text), Outcome::Unknown { .. }),
            "{what}: {:?}",
            with(&text)
        );
    }
}

#[test]
fn what_is_not_read_of_a_template_is_named() {
    let part = |text: &str| {
        let checked = checked(&[EXPRESS, ("template.yaml", text)]);
        assert_eq!(checked.unread.len(), 0, "{:?}", checked.unread);
        checked
            .in_part
            .iter()
            .map(|p| format!("{} at {}: {}", p.part, p.line, p.why))
            .collect::<Vec<_>>()
            .join("\n")
    };
    let whole = template("", "");
    assert_eq!(part(&whole), "");
    let containers = whole.split("ContainerDefinitions:").next().unwrap();
    for (text, says) in [
        (
            format!("{containers}ContainerDefinitions: !Ref All\n"),
            "the containers of `Web` at 5: it is written as `${!Ref All}`",
        ),
        (
            format!("{whole}        - !If [A, {{Name: b}}, {{Name: c}}]\n"),
            "a container of `Web` at 8: it is written as `${!If [A",
        ),
        (
            format!("{whole}          Image: other\n"),
            "sets `Image` twice",
        ),
        (
            format!("{whole}      ContainerDefinitions: []\n"),
            "sets `ContainerDefinitions` twice",
        ),
        (
            format!("{whole}    Properties: {{}}\n"),
            "sets `Properties` twice",
        ),
        (
            whole.replace(
                "    Properties:\n",
                "    Properties: !Ref All\n    Metadata:\n",
            ),
            "the settings of `Web`",
        ),
        (
            format!("{whole}  Fn::ForEach::More: [A, [b], {{}}]\n"),
            "`Fn::ForEach::More` under `Resources` at 8: CloudFormation works out what it makes",
        ),
        (
            format!("{whole}  Other: {{Kind: x}}\n"),
            "it says no `Type`",
        ),
    ] {
        let said = part(&text);
        assert!(said.contains(says), "{says}\nin: {said}");
    }

    // The rest of the template, and of the task, is read past.
    let more = format!(
        "{}  Queue:\n    Type: AWS::SQS::Queue\n",
        template("      Cpu: 256\n", "          Interactive: true\n")
    );
    let checked = checked(&[("template.yaml", &more)]);
    let past: Vec<_> = checked
        .read_past
        .iter()
        .flat_map(|p| p.settings.clone())
        .collect();
    assert_eq!(past, ["Cpu", "Interactive", "AWS::SQS::Queue"]);
}

#[test]
fn a_template_cv_cannot_take_in_is_not_read_and_a_file_that_only_mentions_aws_is_no_template() {
    let broken = checked(&[(
        "template.yaml",
        "Resources:\n  Web: {Type: AWS::S3::Bucket\n  B: [\n",
    )]);
    assert_eq!(broken.unread.len(), 1, "{broken:?}");
    let twice = format!("{0}{0}", template("", "          User: app\n"));
    let twice = checked(&[("template.yaml", &twice)]);
    assert!(
        twice.unread[0].why.contains("`Resources` twice"),
        "{twice:?}"
    );
    assert!(twice.read.is_empty(), "{twice:?}");
    for (name, text) in [
        (
            "notes.yaml",
            "Resources:\n  - see AWS::ECS::TaskDefinition\n",
        ),
        (
            "serverless.yml",
            "service: shop\nresources:\n  Resources:\n    Q:\n      Type: AWS::SQS::Queue\n",
        ),
        // Broken, and still no template of CloudFormation's own.
        (
            "serverless.yml",
            "service: [shop\nresources:\n  Resources:\n    Q:\n      Type: AWS::SQS::Queue\n",
        ),
        (
            "data.json",
            "{\"about\": \"AWS::ECS::TaskDefinition\", \"Resources\": 3}",
        ),
    ] {
        let checked = checked(&[(name, text)]);
        assert!(
            checked.read.is_empty() && checked.unread.is_empty(),
            "{name}: {checked:?}"
        );
    }
}
