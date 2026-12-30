//! Terraform's own files (`.tf`, and OpenTofu's `.tofu`), read for the containers they write out (backlog 1039): the
//! container definitions of each `aws_ecs_task_definition`, as [`crate::terraform`] reads them from a plan.
//!
//! A plan holds the values after Terraform has worked out the variables and modules; a `.tf` file holds what a person
//! wrote. What is written out in full is judged. What comes from a variable, a local value, a function, or a module is
//! not assessed, and the report says what would settle it: the plan.
//!
//! What is written may still not be what is made, and [`Doubt`] holds each reason a file gives for that. One keeps a safe
//! setting from being credited; which of them also keeps a finding from being made is [`doubted`]'s to say.

use crate::hcl::{Attribute, Block, Body, Item, Member, Value, json_in};
use crate::outcome::{Outcome, Rule};
use crate::unit::{EnvVar, Layer, Unit, dir_of};
use crate::{Folder, InPart, ReadPast, rules};
use serde_json::Value as Json;

const TASK: &str = "aws_ecs_task_definition";
const DEFINITIONS: &str = "container_definitions";

/// A file read, kept until every file of the folder is, since one can change what another says.
#[derive(Debug)]
pub struct Source {
    pub file: String,
    pub body: Body,
}

/// Why what a file writes may not be what is made.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Doubt {
    /// Something else takes its place, or nothing is made of it.
    Replaced(String),
    /// Settings may be added that the file does not name.
    Open(String),
    /// Whether it is made, or stays as written, is decided elsewhere.
    Unsure(String),
    /// Environment variables may be added that the file does not name.
    Environment(String),
}

/// Whether a file's name says it is Terraform's or OpenTofu's. Both read names as they are written, so `MAIN.TF` is not.
pub fn is_source(file_name: &str) -> bool {
    file_name.ends_with(".tf") || file_name.ends_with(".tofu")
}

/// Terraform's language written as JSON, which programs write more than people do.
pub fn is_json(file_name: &str) -> bool {
    file_name.ends_with(".tf.json") || file_name.ends_with(".tofu.json")
}

/// A file whose settings take the place of the same ones in the files beside it.
fn overrides(file: &str) -> bool {
    let name = file.rsplit('/').next().unwrap_or(file);
    let stem = name.split('.').next().unwrap_or(name);
    stem == "override" || stem.ends_with("_override")
}

/// One `aws_ecs_task_definition` as its file writes it.
struct Task<'a> {
    file: &'a str,
    name: &'a str,
    block: &'a Block,
}

impl Task<'_> {
    fn address(&self) -> String {
        format!("{TASK}.{}", self.name)
    }

    /// Whether `other` speaks of the same resource: the files of one folder are one module.
    fn same(&self, other: &Task) -> bool {
        self.name == other.name && dir_of(self.file) == dir_of(other.file)
    }
}

/// Turns the files read into units, now that all of them are.
pub fn judge(folder: &mut Folder) {
    let sources = std::mem::take(&mut folder.sources);
    let tasks: Vec<Task> = sources
        .iter()
        .flat_map(|source| {
            source.body.blocks.iter().filter_map(|block| {
                match (block.kind.as_str(), block.labels.as_slice()) {
                    ("resource", [kind, name]) if kind == TASK => Some(Task {
                        file: &source.file,
                        name,
                        block,
                    }),
                    _ => None,
                }
            })
        })
        .collect();
    let planned = planned(&folder.plans);
    let mut units = Vec::new();
    let mut in_part = Vec::new();
    let mut past_by = Vec::new();
    for task in &tasks {
        let Some(definitions) = task.block.body.attribute(DEFINITIONS) else {
            continue;
        };
        let doubts = doubts(task, &tasks, folder);
        let not_read = |in_part: &mut Vec<InPart>, part: String, line: usize, why: String| {
            // The plan beside it says what this comes to, and is read.
            if !planned.iter().any(|name| name == task.name) {
                in_part.push(InPart {
                    file: task.file.to_owned(),
                    part,
                    line,
                    why: format!(
                        "{why}, which Terraform works out when it runs. To have it judged, save a plan as JSON \
                         (`terraform show -json`) in this folder"
                    ),
                });
            }
        };
        let address = task.address();
        let containers = match containers(definitions) {
            Ok(containers) => containers,
            Err(why) => {
                let part = format!("the containers of `{address}`");
                not_read(&mut in_part, part, definitions.line, why);
                continue;
            }
        };
        for container in containers {
            let part = || format!("a container of `{address}`");
            let Value::Object(members) = &container.value else {
                not_read(
                    &mut in_part,
                    part(),
                    container.line,
                    comes_from(&container.value),
                );
                continue;
            };
            if let Some(twice) = written_twice(members) {
                in_part.push(InPart {
                    file: task.file.to_owned(),
                    part: part(),
                    line: container.line,
                    why: format!("it sets `{twice}` twice, and cv does not say which counts"),
                });
                continue;
            }
            let mut unit = unit(task, container.line, members);
            unit.doubts.extend(doubts.iter().cloned());
            let past: Vec<String> = members
                .iter()
                .filter_map(|m| m.key.clone())
                .filter(|key| !READ.iter().any(|read| read.eq_ignore_ascii_case(key)))
                .collect();
            read_past(
                &mut past_by,
                task.file,
                unit.name.clone(),
                container.line,
                past,
            );
            units.push(unit);
        }
    }
    folder.units.extend(units);
    folder.in_part.extend(in_part);
    for source in &sources {
        nothing_asked(source, &mut past_by);
    }
    folder.read_past.extend(past_by);
}

/// The task definitions the folder's plans hold the containers of, by name.
fn planned(plans: &[(String, String)]) -> Vec<String> {
    let mut out = Vec::new();
    for (_, text) in plans {
        let Ok(plan) = serde_json::from_str::<Json>(text) else {
            continue;
        };
        let mut resources = Vec::new();
        if let Some(root) = plan.pointer("/planned_values/root_module") {
            crate::terraform::collect(root, &mut resources);
        }
        out.extend(
            resources
                .into_iter()
                .filter(|r| r.get("type").and_then(Json::as_str) == Some(TASK))
                .filter(|r| {
                    r.pointer("/values/container_definitions")
                        .is_some_and(Json::is_string)
                })
                .filter_map(|r| r.get("name").and_then(Json::as_str).map(str::to_owned)),
        );
    }
    out
}

/// What the files say that puts in doubt whether `task`'s containers are made as written.
fn doubts(task: &Task, tasks: &[Task], folder: &Folder) -> Vec<Doubt> {
    let mut out = Vec::new();
    let here = |file: &str| dir_of(file) == dir_of(task.file) && overrides(file);
    if !overrides(task.file) {
        for other in tasks.iter().filter(|o| o.same(task) && overrides(o.file)) {
            if let Some(theirs) = other.block.body.attribute(DEFINITIONS) {
                out.push(Doubt::Replaced(format!(
                    "{} line {} takes its place",
                    other.file, theirs.line
                )));
            }
        }
    }
    for unread in folder.unread.iter().filter(|u| here(&u.file)) {
        out.push(Doubt::Open(format!(
            "{} can take its place, and cv could not read it",
            unread.file
        )));
    }
    for same in tasks.iter().filter(|o| o.same(task)) {
        let body = &same.block.body;
        let at = |line: usize| format!("{} line {line}", same.file);
        for name in ["count", "for_each"] {
            match body.attribute(name) {
                Some(Attribute {
                    value: Value::Number(count),
                    line,
                    ..
                }) if name == "count" => {
                    if count.bytes().all(|b| b == b'0') {
                        out.push(Doubt::Replaced(format!(
                            "`count` is 0 ({}), so Terraform makes none",
                            at(*line)
                        )));
                    }
                }
                Some(set) => out.push(Doubt::Unsure(format!(
                    "`{name}` decides whether Terraform makes any ({})",
                    at(set.line)
                ))),
                None => {}
            }
        }
        for lifecycle in body.blocks.iter().filter(|b| b.kind == "lifecycle") {
            if let Some(enabled) = lifecycle.body.attribute("enabled")
                && enabled.value != Value::Bool(true)
            {
                out.push(Doubt::Unsure(format!(
                    "`enabled` decides whether Terraform makes any ({})",
                    at(enabled.line)
                )));
            }
            if let Some(ignored) = lifecycle.body.attribute("ignore_changes")
                && leaves_alone(&ignored.value)
            {
                out.push(Doubt::Unsure(format!(
                    "`ignore_changes` has Terraform leave its containers as something else set them ({})",
                    at(ignored.line)
                )));
            }
        }
    }
    out
}

/// Whether `ignore_changes` names the containers, or everything.
fn leaves_alone(value: &Value) -> bool {
    match value {
        Value::List(items) => items.iter().any(|item| leaves_alone(&item.value)),
        Value::Text(name) | Value::Unread(name) => {
            name == "all" || name.starts_with(DEFINITIONS) || name.contains('*')
        }
        _ => true,
    }
}

/// The containers a setting writes out, or where they come from instead.
fn containers(definitions: &Attribute) -> Result<Vec<Item>, String> {
    let value = match &definitions.value {
        Value::Call { name, args } if name == "jsonencode" => match args.as_slice() {
            [one] => one.value.clone(),
            _ => return Err(comes_from(&definitions.value)),
        },
        text @ (Value::Heredoc { .. } | Value::Text(_)) => json_in(text, definitions.line)
            .ok_or("they are written as JSON with parts to fill in")?,
        other => other.clone(),
    };
    match value {
        Value::List(items) => Ok(items),
        other => Err(comes_from(&other)),
    }
}

fn comes_from(value: &Value) -> String {
    match value {
        Value::Call { name, .. } => format!("it comes from the function `{name}`"),
        Value::Unread(written) => format!("it is written as `{written}`"),
        _ => "it is not written out as a list of containers".to_owned(),
    }
}

/// A setting a container names more than once, whatever its letters' case: AWS's provider reads the names so.
fn written_twice(members: &[Member]) -> Option<&str> {
    members.iter().enumerate().find_map(|(at, member)| {
        let key = member.key.as_deref()?;
        members[..at]
            .iter()
            .any(|m| {
                m.key
                    .as_deref()
                    .is_some_and(|k| k.eq_ignore_ascii_case(key))
            })
            .then_some(key)
    })
}

/// A setting of an object, unless it is not there or `null`, which is the same to AWS.
fn get<'a>(members: &'a [Member], name: &str) -> Option<&'a Member> {
    members
        .iter()
        .find(|m| {
            m.key
                .as_deref()
                .is_some_and(|k| k.eq_ignore_ascii_case(name))
        })
        .filter(|m| m.value != Value::Null)
}

/// The settings of a container a rule here asks about.
const READ: [&str; 6] = [
    "name",
    "image",
    "environment",
    "secrets",
    "environmentFiles",
    "user",
];

fn unit(task: &Task, line: usize, members: &[Member]) -> Unit {
    let name = get(members, "name").map_or_else(|| "unnamed".to_owned(), |m| m.value.written());
    let mut unit = Unit::new(
        Layer::TerraformSource,
        task.file,
        line,
        format!("ECS container `{name}` of `{}`", task.address()),
    );
    unit.image = get(members, "image").map(|m| m.value.written());
    unit.user = get(members, "user").map(|m| {
        let user = match &m.value {
            // Neither names a user.
            Value::Bool(_) => format!("${{{}}}", m.value.written()),
            value => value.written(),
        };
        (user, m.line)
    });
    if let Some(open) = members.iter().find(|m| m.key.is_none()) {
        unit.doubts.push(Doubt::Open(format!(
            "it has a setting whose name Terraform works out ({} line {})",
            task.file, open.line
        )));
    }
    if let Some(privileged) = get(members, "privileged") {
        match &privileged.value {
            Value::Bool(false) => {}
            Value::Bool(true) => unit.privileged = Some(privileged.line),
            other => unit
                .unclear
                .push((format!("privileged = {}", other.written()), privileged.line)),
        }
    }
    let elsewhere = |unit: &mut Unit, setting: &str, line: usize| {
        unit.env_elsewhere.get_or_insert(setting.to_owned());
        unit.doubts.push(Doubt::Environment(format!(
            "`{setting}` holds variables whose names Terraform works out ({} line {line})",
            task.file
        )));
    };
    for setting in ["environment", "secrets"] {
        let Some(set) = get(members, setting) else {
            continue;
        };
        let Value::List(variables) = &set.value else {
            elsewhere(&mut unit, setting, set.line);
            continue;
        };
        for variable in variables {
            let named = match &variable.value {
                Value::Object(one) if one.iter().all(|m| m.key.is_some()) => get(one, "name")
                    .and_then(|name| match &name.value {
                        Value::Text(name) => Some((name.clone(), name_line(one, variable), one)),
                        _ => None,
                    }),
                _ => None,
            };
            let Some((name, line, one)) = named else {
                elsewhere(&mut unit, setting, variable.line);
                continue;
            };
            unit.env.push(EnvVar {
                name,
                // A secret's value is held by Secrets Manager or Parameter Store, never in the file.
                value: (setting == "environment")
                    .then(|| get(one, "value").map(|m| m.value.written()))
                    .flatten(),
                line,
            });
        }
    }
    if let Some(files) = get(members, "environmentFiles")
        && files.value != Value::List(Vec::new())
    {
        unit.env_elsewhere
            .get_or_insert("environmentFiles".to_owned());
    }
    unit
}

/// The line a variable's value is on, or its name's when it has none.
fn name_line(one: &[Member], variable: &Item) -> usize {
    get(one, "value")
        .or_else(|| get(one, "name"))
        .map_or(variable.line, |m| m.line)
}

/// What can be said of a container's setting, given what puts the container in doubt.
pub fn doubted(unit: &Unit, rule: &Rule, outcome: Outcome) -> Outcome {
    let because = |why: &String| Outcome::Unknown {
        why: format!("what the file writes may not be what runs: {why}"),
    };
    for doubt in &unit.doubts {
        let kept = match (doubt, &outcome) {
            (_, Outcome::Unknown { .. }) => true,
            (Doubt::Replaced(_), _) => false,
            (Doubt::Open(_), outcome) => matches!(outcome, Outcome::SetUnsafe { .. }),
            (Doubt::Unsure(_), outcome) => matches!(
                outcome,
                Outcome::SetUnsafe { .. } | Outcome::MissingDefaultUnsafe { .. }
            ),
            // The last of two with one name counts, and which that is cannot be told.
            (Doubt::Environment(_), _) => rule.id != rules::NODE_ENV.id,
        };
        if !kept {
            let (Doubt::Replaced(why)
            | Doubt::Open(why)
            | Doubt::Unsure(why)
            | Doubt::Environment(why)) = doubt;
            return because(why);
        }
    }
    outcome
}

fn read_past(
    out: &mut Vec<ReadPast>,
    file: &str,
    part: String,
    line: usize,
    mut settings: Vec<String>,
) {
    let mut seen = std::collections::BTreeSet::new();
    settings.retain(|s| seen.insert(s.clone()));
    if !settings.is_empty() {
        out.push(ReadPast {
            file: file.to_owned(),
            part,
            line,
            settings,
        });
    }
}

/// Names what the file makes that no rule here speaks of: each kind of resource, once, each module that is not in this
/// folder, and the settings of a task beside its containers.
fn nothing_asked(source: &Source, out: &mut Vec<ReadPast>) {
    // Neither says how the task runs: its name, its containers, and when Terraform makes it.
    const SAYS_NOTHING: [&str; 9] = [
        "family",
        DEFINITIONS,
        "count",
        "for_each",
        "lifecycle",
        "depends_on",
        "provider",
        "tags",
        "tags_all",
    ];
    let mut kinds = Vec::new();
    let mut first = None;
    for block in &source.body.blocks {
        let what = match (block.kind.as_str(), block.labels.as_slice()) {
            ("resource", [kind, name]) if kind == TASK => {
                let body = &block.body;
                let settings = body
                    .attributes
                    .iter()
                    .map(|a| &a.name)
                    .chain(body.blocks.iter().map(|b| &b.kind))
                    .filter(|name| !SAYS_NOTHING.contains(&name.as_str()))
                    .cloned()
                    .collect();
                let part = format!("`{TASK}.{name}`");
                read_past(out, &source.file, part, block.line, settings);
                continue;
            }
            ("resource", [kind, _]) => kind.clone(),
            ("module", [name]) if !in_this_folder(&block.body) => format!("module.{name}"),
            _ => continue,
        };
        first.get_or_insert(block.line);
        kinds.push(what);
    }
    if let Some(line) = first {
        let part = "the Terraform file".to_owned();
        read_past(out, &source.file, part, line, kinds);
    }
}

/// Whether a module's files are named by a path, and so are read with the folder's others when they are in it.
fn in_this_folder(body: &Body) -> bool {
    matches!(
        body.attribute("source").map(|a| &a.value),
        Some(Value::Text(source)) if source.starts_with("./") || source.starts_with("../")
    )
}
