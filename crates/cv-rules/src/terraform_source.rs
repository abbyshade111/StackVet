//! Terraform's own files (`.tf`, and OpenTofu's `.tofu`), read for the containers they write out (backlog 1039): the
//! container definitions of each `aws_ecs_task_definition`, as [`crate::terraform`] reads them from a plan.
//!
//! A plan holds the values after Terraform has worked out the variables and modules; a `.tf` file holds what a person
//! wrote. What is written out in full is judged, wherever in the folder it is ([`crate::terraform_follow`]). What comes
//! from a variable, a function, or a module is not assessed, and the report says what would settle it: the plan.
//!
//! What is written may still not be what is made, and [`Doubt`] holds each reason a file gives for that. One keeps a safe
//! setting from being credited; which of them also keeps a finding from being made is [`doubted`]'s to say.

use crate::ecs::{self, Around, Volumes, container};
use crate::hcl::{Attribute, Block, Body, Member, Value, json_in};
use crate::outcome::{Outcome, Rule};
use crate::terraform_follow::{Follow, Written};
use crate::unit::{Layer, dir_of};
use crate::{Folder, InPart, ReadPast, rules};
use serde_json::Value as Json;
use sv_scan::files::Listing;

pub const TASK: &str = "aws_ecs_task_definition";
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
pub fn is_override(file: &str) -> bool {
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

/// What the files of one folder set `name` of `task` to, once each override has taken the place of what it overrides:
/// the last of them to set it, or else the file that is no override.
fn effective<'a, T>(
    tasks: &[Task<'a>],
    task: &Task,
    pick: impl Fn(&'a Block) -> Option<T>,
) -> Option<(&'a str, T)> {
    let of = |overriding: bool| {
        tasks
            .iter()
            .filter(move |o| o.same(task) && is_override(o.file) == overriding)
            .filter_map(|o| Some((o.file, pick(o.block)?)))
    };
    of(true).last().or_else(|| of(false).last())
}

/// Turns the files read into tasks and their containers, now that all of them are.
pub fn judge(folder: &mut Folder, listing: &Listing) {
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
    let mut follow = Follow::new(&sources, listing);
    for task in &tasks {
        let made = made(task, &tasks, folder);
        if !is_override(task.file) {
            let mut one = whole(task, &tasks, &follow);
            one.doubts.clone_from(&made);
            folder.ecs_tasks.push(one);
        }
        if let Some(definitions) = task.block.body.attribute(DEFINITIONS) {
            let mut doubts = replaced(task, &tasks);
            doubts.extend(made);
            let planned = planned.iter().any(|name| name == task.name);
            containers_of(
                task,
                &tasks,
                definitions,
                &doubts,
                planned,
                &mut follow,
                folder,
            );
        }
    }
    for source in &sources {
        nothing_asked(source, &mut folder.read_past);
    }
}

/// What the task sets for all its containers. What an override sets is said with its place, on the task's own line.
fn whole(task: &Task, tasks: &[Task], follow: &Follow) -> ecs::Task {
    ecs::Task::new(
        Layer::TerraformSource,
        task.file,
        task.block.line,
        task.address(),
        |name| {
            let (file, set) = effective(tasks, task, |b| b.body.attribute(name))?;
            let value = follow
                .local(Written {
                    value: &set.value,
                    file,
                    line: set.line,
                })
                .value
                .clone();
            let line = if file == task.file {
                set.line
            } else {
                task.block.line
            };
            Some((value, line))
        },
    )
}

/// The task's volumes that are folders of the host.
fn volumes(task: &Task, tasks: &[Task], follow: &Follow) -> Volumes {
    let is_volume =
        |b: &Block| b.kind == "volume" || (b.kind == "dynamic" && b.labels == ["volume"]);
    let mut out = Volumes::default();
    let written = effective(tasks, task, |b| {
        b.body.blocks.iter().any(is_volume).then_some(b)
    });
    let Some((file, block)) = written else {
        return out;
    };
    for volume in block.body.blocks.iter().filter(|b| is_volume(b)) {
        let value = |name: &str| {
            let set = volume.body.attribute(name)?;
            let from = Written {
                value: &set.value,
                file,
                line: set.line,
            };
            Some(follow.local(from).value.clone()).filter(|v| *v != Value::Null)
        };
        let host = value("host_path").filter(|path| *path != Value::Text(String::new()));
        match (value("name"), host) {
            // How many it makes, and of what, is worked out by Terraform.
            _ if volume.kind == "dynamic" => out.open = true,
            (Some(Value::Text(name)), Some(path)) => out.host.push((name, path)),
            (_, Some(_)) => out.open = true,
            (_, None) => {}
        }
    }
    out
}

fn containers_of(
    task: &Task,
    tasks: &[Task],
    definitions: &Attribute,
    doubts: &[Doubt],
    planned: bool,
    follow: &mut Follow,
    folder: &mut Folder,
) {
    let address = task.address();
    let not_read = |folder: &mut Folder, file: &str, part: String, line: usize, why: String| {
        // The plan beside it says what this comes to, and is read.
        if !planned {
            folder.in_part.push(InPart {
                file: file.to_owned(),
                part,
                line,
                why: format!(
                    "{why}. To have it judged, save a plan as JSON (`terraform show -json`) in this folder"
                ),
            });
        }
    };
    let List { file, items } = match written_out(task.file, definitions, follow) {
        Ok(list) => list,
        Err(why) => {
            let part = format!("the containers of `{address}`");
            not_read(folder, task.file, part, definitions.line, why);
            return;
        }
    };
    // A file that `file("web.json")` names is one of those read.
    if !folder.read.iter().any(|(_, read)| *read == file) {
        folder.read.push((Layer::TerraformSource, file));
    }
    let volumes = volumes(task, tasks, follow);
    let fargate = effective(tasks, task, |b| {
        b.body.attribute("requires_compatibilities")
    })
    .is_some_and(|(_, on)| ecs::only_fargate(&on.value));
    for Container { file, line, value } in items {
        let part = format!("a container of `{address}`");
        let Value::Object(members) = &value else {
            not_read(folder, &file, part, line, comes_from(&value));
            continue;
        };
        if let Some(twice) = written_twice(members) {
            folder.in_part.push(InPart {
                part,
                line,
                why: format!("it sets `{twice}` twice, and cv does not say which counts"),
                file,
            });
            continue;
        }
        let around = Around {
            layer: Layer::TerraformSource,
            file: &file,
            address: &address,
            volumes: &volumes,
            fargate,
        };
        let (mut unit, past) = container(&around, line, members);
        unit.doubts.extend(doubts.iter().cloned());
        read_past(&mut folder.read_past, &file, unit.name.clone(), line, past);
        folder.units.push(unit);
    }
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

/// The overrides that write the containers again, so that the ones `task` writes are not made.
fn replaced(task: &Task, tasks: &[Task]) -> Vec<Doubt> {
    if is_override(task.file) {
        return Vec::new();
    }
    tasks
        .iter()
        .filter(|o| o.same(task) && is_override(o.file))
        .filter_map(|other| {
            let theirs = other.block.body.attribute(DEFINITIONS)?;
            Some(Doubt::Replaced(format!(
                "{} line {} takes its place",
                other.file, theirs.line
            )))
        })
        .collect()
}

/// What the files say that puts in doubt whether `task` is made as written.
fn made(task: &Task, tasks: &[Task], folder: &Folder) -> Vec<Doubt> {
    let mut out = Vec::new();
    let here = |file: &str| dir_of(file) == dir_of(task.file) && is_override(file);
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

/// One container, where it is written.
struct Container {
    file: String,
    line: usize,
    value: Value,
}

struct List {
    /// The file the list is in: the task's own, another of the folder that sets it, or one that `file` names.
    file: String,
    items: Vec<Container>,
}

/// The containers a setting writes out, or where they come from instead.
fn written_out(file: &str, definitions: &Attribute, follow: &mut Follow) -> Result<List, String> {
    let set = follow.local(Written {
        value: &definitions.value,
        file,
        line: definitions.line,
    });
    // JSON in a text holds no local value that could be followed: what fills it in goes in as text.
    let in_text = |text: &Value, file: String, line: usize| {
        let json = json_in(text, line)
            .ok_or("they are written as JSON with parts that Terraform fills in when it runs")?;
        let Value::List(items) = json else {
            return Err(comes_from(&json));
        };
        let items = items.into_iter().map(|item| Container {
            file: file.clone(),
            line: item.line,
            value: item.value,
        });
        Ok(List {
            items: items.collect(),
            file,
        })
    };
    let list = match set.value {
        Value::Heredoc { .. } | Value::Text(_) => {
            return in_text(set.value, set.file.to_owned(), set.line);
        }
        Value::Call { name, args } => match (name.as_str(), args.as_slice()) {
            ("jsonencode", [one]) => follow.local(Written {
                value: &one.value,
                file: set.file,
                line: one.line,
            }),
            ("file", [named]) | ("templatefile", [named, _]) => {
                let (file, text) = follow.file(&named.value, set.file)?;
                return in_text(&Value::Heredoc { text, line: 1 }, file, 1);
            }
            _ => return Err(comes_from(set.value)),
        },
        _ => set,
    };
    let Value::List(items) = list.value else {
        return Err(comes_from(list.value));
    };
    let items = items.iter().map(|item| {
        let one = follow.local(Written {
            value: &item.value,
            file: list.file,
            line: item.line,
        });
        // One that is not found stays where it is named.
        let one = if matches!(one.value, Value::Object(_)) {
            one
        } else {
            Written {
                file: list.file,
                line: item.line,
                ..one
            }
        };
        Container {
            file: one.file.to_owned(),
            line: one.line,
            value: follow.filled(one),
        }
    });
    Ok(List {
        items: items.collect(),
        file: list.file.to_owned(),
    })
}

fn comes_from(value: &Value) -> String {
    let from = match value {
        Value::Call { name, .. } => format!("it comes from the function `{name}`"),
        Value::Unread(written) => format!("it is written as `{written}`"),
        _ => return "it is not written out as a list of containers".to_owned(),
    };
    format!("{from}, which Terraform works out when it runs")
}

/// A setting a container names more than once, whatever its letters' case: AWS's provider reads the names so.
pub fn written_twice(members: &[Member]) -> Option<&str> {
    members.iter().enumerate().find_map(|(at, member)| {
        let key = member.key.as_deref()?;
        members
            .iter()
            .take(at)
            .any(|m| {
                m.key
                    .as_deref()
                    .is_some_and(|k| k.eq_ignore_ascii_case(key))
            })
            .then_some(key)
    })
}

/// What can be said of a setting of a task or a container, given what puts it in doubt.
pub fn doubted(doubts: &[Doubt], rule: &Rule, outcome: Outcome) -> Outcome {
    let because = |why: &String| Outcome::Unknown {
        why: format!("what the file writes may not be what runs: {why}"),
    };
    for doubt in doubts {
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

pub fn read_past(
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

/// The settings of a task that say nothing of how it runs: its name, its containers, when Terraform makes it, and what
/// AWS calls it once made.
pub const SAYS_NOTHING: [&str; 15] = [
    "family",
    DEFINITIONS,
    "count",
    "for_each",
    "lifecycle",
    "depends_on",
    "provider",
    "tags",
    "tags_all",
    "region",
    "skip_destroy",
    "track_latest",
    "arn",
    "id",
    "revision",
];

/// Names what the file makes that no rule here speaks of: each kind of resource, once, each module that is not in this
/// folder, and the settings of a task beside its containers.
fn nothing_asked(source: &Source, out: &mut Vec<ReadPast>) {
    let mut kinds = Vec::new();
    let mut first = None;
    for block in &source.body.blocks {
        let what = match (block.kind.as_str(), block.labels.as_slice()) {
            ("resource", [kind, name]) if kind == TASK => {
                let body = &block.body;
                // A volume that is only a folder of the host is each container's that mounts it to answer for.
                let of_the_host = |b: &Block| {
                    let set = &b.body.attributes;
                    b.kind == "volume"
                        && b.body.blocks.is_empty()
                        && set
                            .iter()
                            .all(|a| ["name", "host_path"].contains(&a.name.as_str()))
                };
                let settings = body
                    .attributes
                    .iter()
                    .map(|a| &a.name)
                    .chain(
                        body.blocks
                            .iter()
                            .filter(|b| !of_the_host(b))
                            .map(|b| &b.kind),
                    )
                    .map(String::as_str)
                    .filter(|name| {
                        !SAYS_NOTHING.contains(name)
                            && !ecs::namespaces(Layer::TerraformPlan).contains(name)
                    })
                    .map(str::to_owned)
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
