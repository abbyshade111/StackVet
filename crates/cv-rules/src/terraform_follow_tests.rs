//! Values a `.tf` file takes from beside it (backlog 1044): what is followed and where it is said to be, and what is made
//! to look followed and is not.

use crate::outcome::Outcome;
use crate::{Checked, check, defaults, rules};
use sv_frameworks::scratch::Scratch;

fn checked(files: &[(&str, &str)]) -> Checked {
    let root = Scratch::new("cv-terraform-follow");
    for (path, text) in files {
        let path = root.path().join(path);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }
    check(root.path(), &defaults::Table::load().unwrap())
}

fn task(definitions: &str) -> String {
    format!(
        "resource \"aws_ecs_task_definition\" \"web\" {{\n  container_definitions = {definitions}\n}}\n"
    )
}

const ROOT: &str = "{ name = \"web\", image = \"shop/web:1\", user = \"root\" }";

/// The user each container runs as: how it was settled, and where.
fn users(checked: &Checked) -> Vec<(&'static str, String, usize)> {
    checked
        .assessed
        .iter()
        .filter(|a| a.rule_id == rules::CONTAINER_ROOT.id)
        .map(|a| match &a.outcome {
            Outcome::SetUnsafe { at, .. } | Outcome::SetSafe { at, .. } => {
                (a.outcome.name(), at.file.clone(), at.line)
            }
            other => (other.name(), a.unit_at.file.clone(), a.unit_at.line),
        })
        .collect()
}

fn one(checked: &Checked) -> (&'static str, String, usize) {
    let users = users(checked);
    assert_eq!(users.len(), 1, "{checked:?}");
    users.into_iter().next().unwrap()
}

/// Why a task's containers were not read, when none of them was.
fn gap(checked: &Checked) -> &str {
    assert!(users(checked).is_empty(), "{checked:?}");
    let [part] = checked.in_part.as_slice() else {
        panic!("{:?}", checked.in_part)
    };
    &part.why
}

#[test]
fn a_local_value_is_followed_to_where_it_is_written() {
    let place = |files: &[(&str, &str)]| {
        let (settled, file, line) = one(&checked(files));
        assert_eq!(settled, "set, unsafe");
        (file, line)
    };
    let at = |file: &str, line: usize| (file.to_owned(), line);
    // The whole list, in a file of its own.
    let list = format!("locals {{\n  all = [\n    {ROOT}\n  ]\n}}\n");
    let main = task("jsonencode(local.all)");
    assert_eq!(
        place(&[("main.tf", &main), ("locals.tf", &list)]),
        at("locals.tf", 3)
    );
    // One container of a list, through two names.
    let two = format!("locals {{\n  web = local.app\n}}\nlocals {{\n  app = {ROOT}\n}}\n");
    let main = task("jsonencode([local.web])");
    assert_eq!(
        place(&[("main.tf", &main), ("locals.tf", &two)]),
        at("locals.tf", 5)
    );
    // The text itself, already JSON.
    let text = format!("locals {{\n  json = jsonencode([\n    {ROOT}\n  ])\n}}\n");
    let main = task("local.json");
    assert_eq!(
        place(&[("main.tf", &main), ("locals.tf", &text)]),
        at("locals.tf", 3)
    );
    // One setting: on the line of the container that sets it, whichever file the local value is in.
    let main = task("jsonencode([{\n    name = \"web\"\n    user = local.user\n  }])");
    let user = "locals {\n  user = \"root\"\n}\n";
    assert_eq!(
        place(&[("main.tf", &main), ("locals.tf", user)]),
        at("main.tf", 4)
    );
    let same = format!("{main}{user}");
    assert_eq!(place(&[("main.tf", &same)]), at("main.tf", 4));
}

#[test]
fn a_file_named_as_it_is_written_is_read_where_it_is() {
    let json = "[\n  {\n    \"name\": \"web\",\n    \"user\": \"root\"\n  }\n]\n";
    for (named, to) in [
        ("file(\"web.json\")", "infra/web.json"),
        ("file(\"./web.json\")", "infra/web.json"),
        (
            "file(\"${path.module}/tasks/web.json\")",
            "infra/tasks/web.json",
        ),
        ("file(\"${path.root}/../web.json\")", "web.json"),
        (
            "templatefile(\"${path.module}/web.json.tpl\", { x = var.x })",
            "infra/web.json.tpl",
        ),
    ] {
        let read = checked(&[("infra/main.tf", &task(named)), (to, json)]);
        assert_eq!(one(&read), ("set, unsafe", to.to_owned(), 4), "{named}");
        assert!(
            read.read.iter().any(|(_, file)| file == to),
            "it is said to be read: {:?}",
            read.read
        );
    }
    // Through a local value, and a template with parts to fill in.
    let main = format!(
        "locals {{\n  json = templatefile(\"web.json\", {{ user = var.user }})\n}}\n{}",
        task("local.json")
    );
    let filled = json.replace("root", "${user}");
    let read = checked(&[("main.tf", &main), ("web.json", &filled)]);
    assert_eq!(one(&read).0, "not assessed");
}

#[test]
fn a_file_that_is_not_there_to_read_is_named_and_not_guessed_at() {
    let json = "[{\"name\": \"web\", \"user\": \"1000\"}]";
    let why = |named: &str, more: &[(&str, &str)]| {
        let main = task(named);
        let mut files = vec![("infra/main.tf", main.as_str()), ("web.json", json)];
        files.extend(more);
        gap(&checked(&files)).to_owned()
    };
    for named in [
        "file(\"web.json\")",
        "file(\"../../web.json\")",
        "file(\"/web.json\")",
        "file(\"~/web.json\")",
        "file(\"${path.cwd}/web.json\")",
        "file(\"${path.module}/${var.name}.json\")",
    ] {
        assert!(
            why(named, &[]).contains("which cv does not find"),
            "{named}: {}",
            why(named, &[])
        );
    }
    assert!(why("file(var.name)", &[]).contains("named by `${var.name}`"));
    // A folder that another calls as a module is run from the other, where a bare name is another file.
    let caller = ("main.tf", "module \"infra\" {\n  source = \"./infra\"\n}\n");
    let beside = ("infra/web.json", json);
    assert!(
        why("file(\"web.json\")", &[caller, beside]).contains("the folder that calls this one")
    );
    assert!(why("file(\"${path.root}/web.json\")", &[caller, beside]).contains("calls this one"));
    // Named from the module itself, it is the same file whoever calls.
    let main = task("file(\"${path.module}/web.json\")");
    let read = checked(&[("infra/main.tf", &main), caller, beside]);
    assert_eq!(one(&read).0, "set, safe");
}

/// A finding's line is one of the file it names, though a list in the container is set in another.
#[test]
fn a_line_is_never_one_of_another_file() {
    let main = task(
        "jsonencode([{\n    name = \"web\"\n    image = \"node:22\"\n    environment = local.env\n  }])",
    );
    let env = "locals {\n\n\n\n\n\n  env = [\n    { name = \"NODE_ENV\", value = \"development\" }\n  ]\n}\n";
    let line = |files: &[(&str, &str)]| {
        let mut all = vec![(
            "package.json",
            "{\"dependencies\":{\"express\":\"4.21.2\"}}",
        )];
        all.extend(files);
        let read = checked(&all);
        let found = &read.evidence.findings;
        let one = found
            .iter()
            .find(|f| f.rule_id == rules::NODE_ENV.id)
            .unwrap_or_else(|| panic!("{read:?}"));
        (one.location.file.clone(), one.location.line)
    };
    let at = |line: usize| ("main.tf".to_owned(), line);
    assert_eq!(line(&[("main.tf", &main), ("locals.tf", env)]), at(5));
    // In the same file, it is the line the variable is on.
    assert_eq!(line(&[("main.tf", &format!("{main}{env}"))]), at(15));
}

/// Each says `user = "1000"` in a local value that is not what Terraform takes. None is credited.
#[test]
fn a_local_value_made_to_look_safe_is_not_credited() {
    let main = task("jsonencode([{ name = \"web\", image = \"shop/web:1\", user = local.user }])");
    let safe = "locals {\n  user = \"1000\"\n}\n";
    let unsafe_one = "locals {\n  user = \"root\"\n}\n";
    let settled = |files: &[(&str, &str)]| {
        let mut all = vec![("main.tf", main.as_str())];
        all.extend(files);
        one(&checked(&all)).0
    };
    // The setup: with nothing else there, it is credited.
    assert_eq!(settled(&[("locals.tf", safe)]), "set, safe");
    let last = "override.tf";
    for (what, files, says) in [
        (
            "an override sets it again",
            vec![("a.tf", safe), (last, unsafe_one)],
            "set, unsafe",
        ),
        (
            "the last override counts",
            vec![("a_override.tf", safe), (last, unsafe_one)],
            "set, unsafe",
        ),
        (
            "an override cv cannot read",
            vec![("a.tf", safe), (last, "a = \"\n")],
            "not assessed",
        ),
        (
            "two files set it",
            vec![("a.tf", safe), ("b.tf", unsafe_one)],
            "not assessed",
        ),
        (
            "an override with a variable",
            vec![("a.tf", safe), (last, "locals {\n  user = var.user\n}\n")],
            "not assessed",
        ),
        (
            "another folder's",
            vec![("other/a.tf", safe)],
            "not assessed",
        ),
        (
            "a variable's default",
            vec![("a.tf", "variable \"user\" {\n  default = \"1000\"\n}\n")],
            "not assessed",
        ),
        (
            "one that names itself",
            vec![(
                "a.tf",
                "locals {\n  user = local.other\n  other = local.user\n}\n",
            )],
            "not assessed",
        ),
        (
            "one with a text to fill in",
            vec![("a.tf", "locals {\n  user = \"${var.user}\"\n}\n")],
            "not assessed",
        ),
    ] {
        assert_eq!(settled(&files), says, "{what}");
    }
    // What fills in a text goes in as it is, quotes and all, so a local value there is not taken for the value.
    let main = task("<<EOF\n[{\"name\": \"web\", \"user\": ${local.user}}]\nEOF");
    let read = checked(&[("main.tf", &main), ("locals.tf", safe)]);
    assert_eq!(one(&read).0, "not assessed");
}

/// Sixty names, each a list of the next one twice, is a small file and no end of values.
#[test]
fn local_values_that_never_end_are_given_up_on() {
    let mut text = "locals {\n  a0 = \"x\"\n".to_owned();
    for n in 1..60 {
        text += &format!("  a{n} = [local.a{}, local.a{}]\n", n - 1, n - 1);
    }
    text += "  loop = [local.loop]\n}\n";
    text += &task(
        "jsonencode([{ name = \"web\", user = \"root\", cpu = local.a59, command = local.loop }])",
    );
    let started = std::time::Instant::now();
    assert_eq!(one(&checked(&[("main.tf", &text)])).0, "set, unsafe");
    assert!(started.elapsed().as_secs() < 20, "{:?}", started.elapsed());
}
