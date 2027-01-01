//! AWS CloudFormation's templates, in YAML or JSON (backlog 1036), read for the containers of each
//! `AWS::ECS::TaskDefinition`. They are handed to the same reader as Terraform's ([`ecs`]), so a setting means the same in
//! both; every other kind of resource is named as read past.
//!
//! What CloudFormation works out when it deploys (`!Ref`, `!If`, `Fn::Sub`) is never followed: a value holding one is not
//! known, and is said so. A parameter's default is not taken for its value either, since whoever deploys may give another.
//!
//! The names of the settings are from the resource's own schema, as `cfn-lint` 1.64.0 carries it, read on
//! 30 December 2026.

use crate::ecs::{self, Around, Volumes, container};
use crate::hcl::{Item, Member, Value};
use crate::terraform_source::{Doubt, read_past, written_twice};
use crate::unit::Layer;
use crate::{Folder, InPart};
use sv_yaml::Value as Yaml;

const TASK: &str = "AWS::ECS::TaskDefinition";

/// The endings a template's file can have. `.template` is what AWS's own examples and its CDK use.
pub fn may_be_template(file_name: &str) -> bool {
    [".yml", ".yaml", ".json", ".template"]
        .iter()
        .any(|end| file_name.ends_with(end))
}

/// Whether a file's text is a template's, before it is parsed: `Resources` at its top, and AWS's name for a kind of
/// resource or for the format. The `resources:` a Serverless Framework file holds are deeper in, and are not a template.
pub fn looks_like(text: &str) -> bool {
    let indent = |line: &str| line.len() - line.trim_start().len();
    let written = || {
        text.lines().filter(|line| {
            let first = line.trim_start().chars().next();
            !matches!(first, None | Some('#' | '-'))
        })
    };
    // A template can be written with all of it indented.
    let top = written().map(indent).min().unwrap_or(0);
    let at_the_top = written().any(|line| {
        let named = line.trim_start().trim_start_matches(['"', '\'']);
        indent(line) == top && named.starts_with("Resources")
    }) || (text.trim_start().starts_with('{') && text.contains("Resources"));
    at_the_top
        && (text.contains("AWSTemplateFormatVersion")
            || text.lines().any(|line| {
                line.contains("AWS::") && line.replace([' ', '"', '\''], "").contains("Type:AWS::")
            }))
}

/// A template's text, with the words a value CloudFormation works out is written in.
struct Text<'a>(Vec<&'a str>);

impl Text<'_> {
    /// What stands on a line from its tag or alias on: `!Ref Image`. A list or a mapping written on one line can hold
    /// several, and which was meant is not known.
    fn at(&self, line: usize) -> String {
        let written = self.0.get(line.wrapping_sub(1)).copied().unwrap_or("");
        let first = written
            .find(" !")
            .into_iter()
            .chain(written.find(" *"))
            .min();
        match first.and_then(|at| written.split_at_checked(at)) {
            Some((before, tag)) if !before.contains(['{', '[']) => {
                tag.trim().chars().take(60).collect()
            }
            _ => "a YAML tag or alias".to_owned(),
        }
    }
}

/// The function a mapping stands for in the long form (`{"Ref": "Image"}`), if it is one.
fn function(pairs: &[(String, Yaml)]) -> Option<&str> {
    match pairs {
        [(name, _)] if name == "Ref" || name == "Condition" || name.starts_with("Fn::") => {
            Some(name)
        }
        _ => None,
    }
}

/// YAML as the values the shared reader takes.
fn value(yaml: &Yaml, line: usize, text: &Text) -> Value {
    let line = yaml.line().unwrap_or(line);
    match yaml {
        Yaml::Null => Value::Null,
        Yaml::Unread(line) => Value::Unread(text.at(*line)),
        // CloudFormation puts a secret's or a parameter's value in its place.
        Yaml::Scalar(said, _) if said.contains("{{resolve:") => {
            Value::Unread(said.replace("{{", "").replace("}}", ""))
        }
        Yaml::Scalar(said, _) => match said.to_ascii_lowercase().as_str() {
            "true" => Value::Bool(true),
            "false" => Value::Bool(false),
            "null" | "~" => Value::Null,
            _ => Value::Text(said.clone()),
        },
        Yaml::Seq(items) => Value::List(
            items
                .iter()
                .map(|item| Item {
                    line: item.line().unwrap_or(line),
                    value: value(item, line, text),
                })
                .collect(),
        ),
        Yaml::Map(pairs) => match function(pairs) {
            Some(name) => Value::Call {
                name: name.to_owned(),
                args: Vec::new(),
            },
            None => Value::Object(members(pairs, line, text)),
        },
    }
}

fn members(pairs: &[(String, Yaml)], line: usize, text: &Text) -> Vec<Member> {
    pairs
        .iter()
        .map(|(key, one)| Member {
            // What `Fn::Transform` brings in may be any setting, and an alias's merge key (`<<`) the same.
            key: (!key.starts_with("Fn::") && key != "<<").then(|| key.clone()),
            line: one.line().unwrap_or(line),
            value: value(one, line, text),
        })
        .collect()
}

/// Reads a file whose text looks like a template. `false` when it is none after all, so that it is read as what else it
/// may be.
pub fn read(folder: &mut Folder, file: &str, text: &str) -> bool {
    let parsed = match sv_yaml::parse_marking_aliases(text) {
        Ok(parsed) => parsed,
        Err(why) => {
            folder.unread(file, why);
            return true;
        }
    };
    let tops = match &parsed {
        Yaml::Map(tops) => tops.iter().filter(|(key, _)| key == "Resources"),
        _ => return false,
    };
    if tops.count() > 1 {
        folder.unread(
            file,
            "it holds `Resources` twice, and cv does not say which counts".to_owned(),
        );
        return true;
    }
    let Some(Yaml::Map(resources)) = parsed.get("Resources") else {
        return false;
    };
    let kind = |resource: &Yaml| resource.get("Type").and_then(Yaml::text).map(str::to_owned);
    folder.read.push((Layer::CloudFormation, file.to_owned()));
    let text = Text(text.lines().collect());
    let macros = macros(&parsed);
    let mut kinds = Vec::new();
    let mut first = None;
    for (name, resource) in resources {
        let line = resource.line().unwrap_or(1);
        match kind(resource).as_deref() {
            Some(TASK) => task(folder, file, name, resource, &macros, &text),
            Some(kind) => {
                first.get_or_insert(line);
                kinds.push(kind.to_owned());
            }
            None => folder.in_part.push(InPart {
                file: file.to_owned(),
                part: format!("`{name}` under `Resources`"),
                line,
                // `Fn::ForEach::Tasks`, `Fn::Transform`, or a resource an alias stands for.
                why: if name.starts_with("Fn::") || matches!(resource, Yaml::Unread(_)) {
                    "CloudFormation works out what it makes when it deploys".to_owned()
                } else {
                    "it says no `Type`, so cv cannot tell what it makes".to_owned()
                },
            }),
        }
    }
    let part = "the CloudFormation template".to_owned();
    read_past(&mut folder.read_past, file, part, first.unwrap_or(1), kinds);
    true
}

/// The macros the template asks CloudFormation to run over it that are not AWS's own, and `AWS::Include`: each can change
/// any of it.
fn macros(template: &Yaml) -> Vec<Doubt> {
    let mut named = Vec::new();
    if let Some(one) = template.get("Fn::Transform") {
        named.push(("in `Fn::Transform`", one.line().unwrap_or(1)));
    }
    if let Some(transform) = template.get("Transform") {
        transform.scalars_at(&mut named);
        if let Yaml::Unread(line) = transform {
            named.push(("one cv cannot read", *line));
        }
    }
    named
        .into_iter()
        .filter(|(name, _)| !name.starts_with("AWS::") || *name == "AWS::Include")
        .map(|(name, line)| {
            Doubt::Unsure(format!(
                "`Transform` has the macro `{name}` change the template (line {line})"
            ))
        })
        .collect()
}

fn task(
    folder: &mut Folder,
    file: &str,
    name: &str,
    resource: &Yaml,
    macros: &[Doubt],
    text: &Text,
) {
    let line = resource.line().unwrap_or(1);
    let not_read = |part: String, line: usize, written: &str| InPart {
        file: file.to_owned(),
        part,
        line,
        why: format!(
            "it is written as `{written}`, which CloudFormation works out when it deploys"
        ),
    };
    let sets_twice = |part: String, line: usize, twice: &str| InPart {
        file: file.to_owned(),
        part,
        line,
        why: format!("it sets `{twice}` twice, and cv does not say which counts"),
    };
    let own = match resource {
        Yaml::Map(pairs) => members(pairs, line, text),
        _ => Vec::new(),
    };
    if let Some(twice) = written_twice(&own) {
        folder
            .in_part
            .push(sets_twice(format!("`{name}`"), line, twice));
        return;
    }
    let settings = match resource
        .get("Properties")
        .map(|p| (value(p, line, text), p))
    {
        Some((Value::Object(settings), _)) => settings,
        None | Some((Value::Null, _)) => return,
        Some((other, at)) => {
            let line = at.line().unwrap_or(line);
            let part = format!("the settings of `{name}`");
            folder.in_part.push(not_read(part, line, &other.written()));
            return;
        }
    };
    if let Some(twice) = written_twice(&settings) {
        folder
            .in_part
            .push(sets_twice(format!("`{name}`"), line, twice));
        return;
    }
    let mut doubts = macros.to_vec();
    if let Some(condition) = resource.get("Condition") {
        doubts.push(Doubt::Unsure(format!(
            "`Condition` decides whether CloudFormation makes it ({file} line {})",
            condition.line().unwrap_or(line)
        )));
    }
    if let Some(open) = own.iter().chain(&settings).find(|m| m.key.is_none()) {
        doubts.push(Doubt::Open(format!(
            "it has settings that CloudFormation brings in ({file} line {})",
            open.line
        )));
    }
    let of_task = |name: &str| ecs::get(&settings, name);
    let mut whole = ecs::Task::new(Layer::CloudFormation, file, line, name.to_owned(), |name| {
        of_task(name).map(|m| (m.value.clone(), m.line))
    });
    whole.doubts.clone_from(&doubts);
    folder.ecs_tasks.push(whole);

    let (volumes, only_the_host) = volumes(of_task("Volumes").map(|m| &m.value));
    let past = settings
        .iter()
        .filter_map(|m| m.key.clone())
        .filter(|key| {
            !["Family", "ContainerDefinitions", "Tags"].contains(&key.as_str())
                && !ecs::namespaces(Layer::CloudFormation).contains(&key.as_str())
                && !(key == "Volumes" && only_the_host)
        })
        .collect();
    read_past(&mut folder.read_past, file, format!("`{name}`"), line, past);

    let Some(definitions) = of_task("ContainerDefinitions") else {
        return;
    };
    let Value::List(containers) = &definitions.value else {
        let part = format!("the containers of `{name}`");
        let written = definitions.value.written();
        folder
            .in_part
            .push(not_read(part, definitions.line, &written));
        return;
    };
    let around = Around {
        layer: Layer::CloudFormation,
        file,
        address: name,
        volumes: &volumes,
        fargate: of_task("RequiresCompatibilities").is_some_and(|m| ecs::only_fargate(&m.value)),
    };
    for one in containers {
        let part = format!("a container of `{name}`");
        let Value::Object(settings) = &one.value else {
            let written = one.value.written();
            folder.in_part.push(not_read(part, one.line, &written));
            continue;
        };
        if let Some(twice) = written_twice(settings) {
            folder.in_part.push(sets_twice(part, one.line, twice));
            continue;
        }
        let (mut unit, past) = container(&around, one.line, settings);
        unit.doubts.extend(doubts.iter().cloned());
        read_past(
            &mut folder.read_past,
            file,
            unit.name.clone(),
            one.line,
            past,
        );
        folder.units.push(unit);
    }
}

/// The task's volumes that are folders of the host, and whether that is all its volumes say.
fn volumes(written: Option<&Value>) -> (Volumes, bool) {
    let mut out = Volumes::default();
    let mut only_the_host = true;
    let listed = match written {
        None => return (out, true),
        Some(Value::List(listed)) => listed,
        Some(_) => {
            out.open = true;
            return (out, false);
        }
    };
    for volume in listed {
        let Value::Object(settings) = &volume.value else {
            out.open = true;
            continue;
        };
        only_the_host &= settings.iter().all(|m| {
            m.key
                .as_deref()
                .is_none_or(|key| key == "Name" || key == "Host")
        });
        let named = ecs::get(settings, "Name").map(|m| &m.value);
        let path = match ecs::get(settings, "Host").map(|m| &m.value) {
            None if settings.iter().any(|m| m.key.is_none()) => {
                out.open = true;
                continue;
            }
            None => continue,
            Some(Value::Object(host)) => match ecs::get(host, "SourcePath").map(|m| &m.value) {
                Some(path) => path.clone(),
                None if host.iter().any(|m| m.key.is_none()) => {
                    Value::Unread("a folder CloudFormation works out".to_owned())
                }
                // A folder Docker makes for it.
                None => continue,
            },
            Some(other) => other.clone(),
        };
        match named {
            _ if path == Value::Text(String::new()) => {}
            Some(Value::Text(name)) => out.host.push((name.clone(), path)),
            _ => out.open = true,
        }
    }
    (out, only_the_host)
}
