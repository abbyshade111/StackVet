//! An Amazon ECS task and its containers, read the same way whether a Terraform plan or a `.tf` file holds them (backlog
//! 1045): each hands its values over as [`Value`], so that no setting is read in one and passed over in the other.
//!
//! What each setting does is from AWS's own words for it (the API reference, as `aws-sdk-go-v2/service/ecs` 1.109.4
//! carries it, read on 30 December 2026):
//!
//! | Where | Setting | What AWS says of it |
//! |---|---|---|
//! | Container | `privileged` | "elevated privileges on the host container instance (similar to the root user)" |
//! | Container | `linuxParameters.capabilities.add` | added "to the default configuration provided by Docker" |
//! | Task | `pidMode`, `ipcMode` as `host` | the host's own processes, or shared memory: "a heightened risk" |
//! | Task | `networkMode` as `host` | ports are "mapped directly to the corresponding host port" |
//! | Volume | `host.sourcePath` | "the path on the host container instance that's presented to the container" |
//!
//! On Fargate, where no container shares a computer with another's, AWS takes none of them but one: `SYS_PTRACE`.

use crate::hcl::{Item, Member, Value};
use crate::outcome::{Assessed, Outcome, Place, Rule};
use crate::pods::takes_the_node;
use crate::terraform_source::{Doubt, doubted};
use crate::unit::{EnvVar, Layer, Starts, Unit};
use crate::{Folder, rules};

/// Settings or mounts, each as the report says it, with its line.
type Lines = Vec<(String, usize)>;

/// What a task sets for all its containers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Task {
    pub layer: Layer,
    pub file: String,
    pub line: usize,
    /// As its file names it: `aws_ecs_task_definition.web` in Terraform, `Web` in a CloudFormation template.
    pub address: String,
    /// Each of the host's namespaces the task shares.
    pub escalated: Lines,
    /// Each that `cv` cannot tell.
    pub unclear: Lines,
    pub doubts: Vec<Doubt>,
}

/// The settings of a task that share one of the host's namespaces when they are `host`, as a file of `layer` names them.
pub fn namespaces(layer: Layer) -> [&'static str; 3] {
    match layer {
        Layer::CloudFormation => ["PidMode", "IpcMode", "NetworkMode"],
        _ => ["pid_mode", "ipc_mode", "network_mode"],
    }
}

impl Task {
    /// `setting` gives the value of a task's setting, and its line in the task's own file.
    pub fn new(
        layer: Layer,
        file: &str,
        line: usize,
        address: String,
        setting: impl Fn(&str) -> Option<(Value, usize)>,
    ) -> Task {
        let mut task = Task {
            layer,
            file: file.to_owned(),
            line,
            address,
            escalated: Lines::new(),
            unclear: Lines::new(),
            doubts: Vec::new(),
        };
        for name in namespaces(layer) {
            let Some((value, line)) = setting(name).filter(|(v, _)| *v != Value::Null) else {
                continue;
            };
            let written = value.written();
            if written == "host" {
                task.escalated.push((format!("{name}: host"), line));
            } else if written.contains('$') {
                task.unclear.push((format!("{name}: {written}"), line));
            }
        }
        task
    }
}

/// The volumes of a task that are folders of the computer it runs on, by name.
#[derive(Debug, Default)]
pub struct Volumes {
    pub host: Vec<(String, Value)>,
    /// There may be others: the file leaves it to Terraform to work out which there are, or what one is called.
    pub open: bool,
}

/// What a container is told of the task it is in.
pub struct Around<'a> {
    pub layer: Layer,
    pub file: &'a str,
    pub address: &'a str,
    pub volumes: &'a Volumes,
    /// The task says it runs on Fargate and nowhere else.
    pub fargate: bool,
}

/// Whether `requires_compatibilities` names Fargate and nothing else.
pub fn only_fargate(value: &Value) -> bool {
    matches!(value, Value::List(on) if !on.is_empty()
        && on.iter().all(|one| one.value == Value::Text("FARGATE".to_owned())))
}

/// A setting of an object, unless it is not there or `null`, which is the same to AWS. AWS's provider reads the names
/// whatever their letters' case.
pub fn get<'a>(members: &'a [Member], name: &str) -> Option<&'a Member> {
    members
        .iter()
        .find(|m| {
            m.key
                .as_deref()
                .is_some_and(|k| k.eq_ignore_ascii_case(name))
        })
        .filter(|m| m.value != Value::Null)
}

/// The settings of a container a rule here asks about, and so are not named as read past.
const READ: [&str; 7] = [
    "name",
    "image",
    "environment",
    "secrets",
    "environmentFiles",
    "user",
    "privileged",
];

/// One container, and its settings that no rule speaks of.
pub fn container(around: &Around, line: usize, members: &[Member]) -> (Unit, Vec<String>) {
    let file = around.file;
    let name = get(members, "name").map_or_else(|| "unnamed".to_owned(), |m| m.value.written());
    let mut unit = Unit::new(
        around.layer,
        file,
        line,
        format!("ECS container `{name}` of `{}`", around.address),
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
    unit.working = get(members, "workingDirectory").map(|m| m.value.written());
    let starts = |name: &str| {
        let member = get(members, name)?;
        let words = match &member.value {
            Value::List(words) => words.iter().map(|word| word.value.written()).collect(),
            other => vec![other.written()],
        };
        Some(Starts {
            text: words.join(" "),
            shell: false,
            line: member.line,
        })
    };
    unit.entry = starts("entryPoint");
    unit.command = starts("command");
    if let Some(Value::List(points)) = get(members, "mountPoints").map(|m| &m.value) {
        unit.mounted = points
            .iter()
            .filter_map(|point| match &point.value {
                Value::Object(settings) => get(settings, "containerPath"),
                _ => None,
            })
            .map(|path| path.value.written())
            .collect();
    }
    if let Some(open) = members.iter().find(|m| m.key.is_none()) {
        unit.doubts.push(Doubt::Open(format!(
            "it has a setting whose name {} works out ({file} line {})",
            around.layer.works_out(),
            open.line
        )));
    }
    if let Some(privileged) = get(members, "privileged") {
        match &privileged.value {
            Value::Bool(false) => {}
            Value::Bool(true) => {
                unit.privileged = Some(privileged.line);
                unit.escalated
                    .push(("privileged: true".to_owned(), privileged.line));
            }
            other => unit
                .unclear
                .push((format!("privileged: {}", other.written()), privileged.line)),
        }
    }
    let mut past: Vec<String> = members
        .iter()
        .filter_map(|m| m.key.clone())
        .filter(|key| {
            !READ
                .iter()
                .chain(&["linuxParameters", "mountPoints"])
                .any(|read| read.eq_ignore_ascii_case(key))
        })
        .collect();
    linux_parameters(&mut unit, &mut past, around, members);
    mounts(&mut unit, &mut past, around, members);
    environment(&mut unit, around, members);
    (unit, past)
}

fn linux_parameters(unit: &mut Unit, past: &mut Vec<String>, around: &Around, members: &[Member]) {
    const ADD: &str = "linuxParameters.capabilities.add";
    let Some(linux) = get(members, "linuxParameters") else {
        return;
    };
    let unclear = |unit: &mut Unit, what: &str, value: &Value, line: usize| {
        unit.unclear
            .push((format!("{what}: {}", value.written()), line));
    };
    let Value::Object(settings) = &linux.value else {
        unclear(unit, "linuxParameters", &linux.value, linux.line);
        return;
    };
    let named = |settings: &[Member], but: &str, within: &str| -> Vec<String> {
        settings
            .iter()
            .filter_map(|m| m.key.as_deref())
            .filter(|key| !key.eq_ignore_ascii_case(but))
            .map(|key| format!("{within}.{key}"))
            .collect()
    };
    past.extend(named(settings, "capabilities", "linuxParameters"));
    // A name Terraform works out may be the one that adds a capability.
    for open in settings.iter().filter(|m| m.key.is_none()) {
        unclear(unit, "linuxParameters", &open.value, open.line);
    }
    let Some(capabilities) = get(settings, "capabilities") else {
        return;
    };
    let Value::Object(kinds) = &capabilities.value else {
        let line = capabilities.line;
        unclear(
            unit,
            "linuxParameters.capabilities",
            &capabilities.value,
            line,
        );
        return;
    };
    past.extend(named(kinds, "add", "linuxParameters.capabilities"));
    for open in kinds.iter().filter(|m| m.key.is_none()) {
        unclear(unit, "linuxParameters.capabilities", &open.value, open.line);
    }
    let Some(add) = get(kinds, "add") else {
        return;
    };
    let Value::List(added) = &add.value else {
        unclear(unit, ADD, &add.value, add.line);
        return;
    };
    for one in added {
        let Value::Text(name) = &one.value else {
            unclear(unit, ADD, &one.value, one.line);
            continue;
        };
        match crate::hardening::bare(name).as_str() {
            // Docker's containers hold it already, and AWS adds to what Docker gives.
            given if crate::hardening::given_anyway(given) => {}
            _ if name.contains('$') => unclear(unit, ADD, &one.value, one.line),
            // The one AWS lets a task on Fargate add, where there is no host of the owner's to reach.
            "SYS_PTRACE" if around.fargate => past.push(format!("{ADD}: {name}")),
            _ => unit.escalated.push((format!("{ADD}: {name}"), one.line)),
        }
    }
}

/// The folders of the computer it runs on that the container mounts.
fn mounts(unit: &mut Unit, past: &mut Vec<String>, around: &Around, members: &[Member]) {
    let Some(points) = get(members, "mountPoints") else {
        return;
    };
    let volumes = around.volumes;
    // Where the task has no folder of the host for a volume, no mount can be of one.
    let any = volumes.open || !volumes.host.is_empty();
    let Value::List(points_at) = &points.value else {
        if any {
            let said = format!("mountPoints: {}", points.value.written());
            unit.host_paths_unclear.push((said, points.line));
        } else {
            past.push("mountPoints".to_owned());
        }
        return;
    };
    let mut others = false;
    for point in points_at {
        let settings = match &point.value {
            Value::Object(settings) => settings.as_slice(),
            _ => &[],
        };
        let source = match get(settings, "sourceVolume").map(|m| &m.value) {
            Some(Value::Text(name)) => name,
            _ if any => {
                unit.host_paths_unclear.push((
                    "a mount whose `sourceVolume` cv cannot read".to_owned(),
                    point.line,
                ));
                continue;
            }
            _ => {
                others = true;
                continue;
            }
        };
        let Some((_, path)) = volumes.host.iter().find(|(name, _)| name == source) else {
            if volumes.open {
                let said = format!("volume `{source}`, which cv cannot find");
                unit.host_paths_unclear.push((said, point.line));
            } else {
                others = true;
            }
            continue;
        };
        let path = path.written();
        let mode = get(settings, "readOnly").map(|m| &m.value);
        let open = settings.iter().any(|m| m.key.is_none());
        let (read_only, known) = match mode {
            Some(Value::Bool(read_only)) => (*read_only, true),
            None => (false, !open),
            Some(_) => (false, false),
        };
        let said = |what: &str| {
            let mode = if read_only { ", read-only" } else { "" };
            format!("{path}{mode} as volume `{source}` ({what})")
        };
        // One whose mode is not known is a finding only when it would be one read-only too.
        match takes_the_node(&path, read_only || !known) {
            Some(what) => unit.host_paths.push((said(what), point.line)),
            None if path.contains('$') => unit
                .host_paths_unclear
                .push((format!("{path} as volume `{source}`"), point.line)),
            None if !known && takes_the_node(&path, false).is_some() => {
                let said = format!("{path} as volume `{source}`, read-only or not");
                unit.host_paths_unclear.push((said, point.line));
            }
            None => past.push(format!("mountPoints: {path}")),
        }
    }
    if others {
        past.push("mountPoints".to_owned());
    }
}

fn environment(unit: &mut Unit, around: &Around, members: &[Member]) {
    let file = around.file;
    let elsewhere = |unit: &mut Unit, setting: &str, line: usize| {
        unit.env_elsewhere.get_or_insert(setting.to_owned());
        unit.doubts.push(Doubt::Environment(format!(
            "`{setting}` holds variables whose names {} works out ({file} line {line})",
            around.layer.works_out()
        )));
    };
    for setting in ["environment", "secrets"] {
        let Some(set) = get(members, setting) else {
            continue;
        };
        let Value::List(variables) = &set.value else {
            elsewhere(unit, setting, set.line);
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
                elsewhere(unit, setting, variable.line);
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
}

/// The line a variable's value is on, or its name's when it has none.
fn name_line(one: &[Member], variable: &Item) -> usize {
    get(one, "value")
        .or_else(|| get(one, "name"))
        .map_or(variable.line, |m| m.line)
}

/// JSON that Terraform has worked out, as the values the readers here take: every line is `line`.
pub fn from_json(json: &serde_json::Value, line: usize) -> Value {
    use serde_json::Value as Json;
    match json {
        Json::Null => Value::Null,
        Json::Bool(on) => Value::Bool(*on),
        Json::Number(number) => Value::Number(number.to_string()),
        Json::String(text) => Value::Text(text.clone()),
        Json::Array(items) => Value::List(
            items
                .iter()
                .map(|item| Item {
                    line,
                    value: from_json(item, line),
                })
                .collect(),
        ),
        Json::Object(members) => Value::Object(
            members
                .iter()
                .map(|(key, value)| Member {
                    key: Some(key.clone()),
                    line,
                    value: from_json(value, line),
                })
                .collect(),
        ),
    }
}

// ---- The rules ----------------------------------------------------------------------------------------------------

fn is_ecs(unit: &Unit) -> bool {
    matches!(
        unit.layer,
        Layer::TerraformPlan | Layer::TerraformSource | Layer::CloudFormation
    )
}

fn found(lines: &Lines, file: &str, layer: Layer) -> Option<Outcome> {
    let (_, line) = lines.first()?;
    let value: Vec<&str> = lines.iter().map(|(said, _)| said.as_str()).collect();
    Some(Outcome::SetUnsafe {
        value: value.join(", "),
        at: Place {
            file: file.to_owned(),
            line: *line,
            layer,
        },
    })
}

fn unknown(why: impl Into<String>) -> Outcome {
    Outcome::Unknown { why: why.into() }
}

/// [`rules::ECS_PRIVILEGED`], of each task and of each container: a finding for what the file writes that hands it more
/// of the host, and otherwise not assessed, as for a compose service. The table of defaults holds no entry for these, so
/// one that writes none is not credited.
pub fn privileged(folder: &Folder) -> Vec<Assessed> {
    let rule = &rules::ECS_PRIVILEGED;
    let settle = |escalated: &Lines, unclear: &Lines, file: &str, layer: Layer, none: &str| {
        found(escalated, file, layer).unwrap_or_else(|| match unclear.first() {
            Some((said, line)) => {
                let why = if said.contains('$') {
                    format!("{} works out when it runs", layer.works_out())
                } else {
                    "cv cannot read".to_owned()
                };
                unknown(format!(
                    "the file writes `{said}` ({file} line {line}), which {why}"
                ))
            }
            None => unknown(none),
        })
    };
    let tasks = folder.ecs_tasks.iter().map(|task| {
        let [pid, ipc, network] = namespaces(task.layer);
        let none = format!("the task sets none of `{pid}`, `{ipc}`, or `{network}` to `host`; what a task that leaves them out shares with the host is not in cv's table of defaults, so that is not credited");
        let outcome = settle(&task.escalated, &task.unclear, &task.file, task.layer, &none);
        Assessed {
            rule_id: rule.id,
            setting: rule.setting,
            unit: format!("ECS task `{}` in {}", task.address, task.file),
            unit_at: Place {
                file: task.file.clone(),
                line: task.line,
                layer: task.layer,
            },
            outcome: doubted(&task.doubts, rule, outcome),
            reported_by: None,
        }
    });
    let containers = folder.units.iter().filter(|u| is_ecs(u)).map(|u| {
        let none = "the container sets neither `privileged` nor a capability beyond those Docker gives every container; AWS leaves \
                    them off unless asked, but cv's table of defaults holds no entry to credit that with";
        let outcome = settle(&u.escalated, &u.unclear, &u.file, u.layer, none);
        of_a_container(rule, u, outcome)
    });
    tasks.chain(containers).collect()
}

/// [`rules::ECS_HOST_PATH`], of each container that mounts a part of the host that is as good as the whole of it. One
/// with no such mount is not spoken of: its other mounts are named as read past.
pub fn host_path(folder: &Folder) -> Vec<Assessed> {
    let rule = &rules::ECS_HOST_PATH;
    folder
        .units
        .iter()
        .filter(|u| is_ecs(u))
        .filter_map(|u| {
            let outcome = found(&u.host_paths, &u.file, u.layer).or_else(|| {
                let (said, line) = u.host_paths_unclear.first()?;
                Some(unknown(format!(
                    "the container mounts {said} ({} line {line}), and cv cannot say that it is no part of the host \
                     that gives it the host",
                    u.file
                )))
            })?;
            Some(of_a_container(rule, u, outcome))
        })
        .collect()
}

fn of_a_container(rule: &'static Rule, u: &Unit, outcome: Outcome) -> Assessed {
    Assessed {
        rule_id: rule.id,
        setting: rule.setting,
        unit: u.describe(),
        unit_at: Place {
            file: u.file.clone(),
            line: u.line,
            layer: u.layer,
        },
        outcome: doubted(&u.doubts, rule, outcome),
        reported_by: None,
    }
}
