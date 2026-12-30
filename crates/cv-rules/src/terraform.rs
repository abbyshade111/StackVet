//! A Terraform plan as JSON (`terraform show -json plan.out`), read for the containers it will run: today, the
//! container definitions of each `aws_ecs_task_definition` in `planned_values`, child modules included.
//!
//! A plan says more than the `.tf` files (`terraform_source`) because it holds the values after Terraform has worked out the variables
//! and modules, which reading `.tf` text cannot. A container definitions value that is still unknown at plan time
//! (shown in `after_unknown`, absent from `planned_values`) is simply not there, and nothing is said about it.

use crate::ReadPast;
use crate::ecs::{self, Around, Volumes, container, from_json};
use crate::terraform_source::{SAYS_NOTHING, TASK, read_past};
use crate::unit::{Layer, Unit};
use serde_json::Value;

/// Whether a JSON file's text looks like a plan, before it is parsed.
pub fn looks_like(text: &str) -> bool {
    text.contains("\"planned_values\"") && text.contains("\"format_version\"")
}

/// What a plan holds that the rules ask about, and what it holds that none does.
#[derive(Debug, Default)]
pub struct Plan {
    pub units: Vec<Unit>,
    pub tasks: Vec<ecs::Task>,
    pub read_past: Vec<ReadPast>,
}

/// The ECS tasks and containers the plan will run, or why it could not be read.
pub fn read(relative: &str, text: &str) -> Result<Plan, String> {
    let plan: Value = serde_json::from_str(text).map_err(|e| format!("it is not JSON: {e}"))?;
    let Some(root) = plan
        .get("planned_values")
        .and_then(|p| p.get("root_module"))
    else {
        return Err("it has no `planned_values.root_module`".to_owned());
    };
    let mut resources = Vec::new();
    collect(root, &mut resources);
    let mut out = Plan::default();
    let mut kinds = Vec::new();
    for resource in resources {
        let written = |name: &str| resource.get(name).and_then(Value::as_str);
        if written("type") != Some(TASK) {
            // What Terraform only looks up (`data`), it does not make.
            if written("mode") != Some("data") {
                kinds.extend(written("type").map(str::to_owned));
            }
            continue;
        }
        let address = written("address").unwrap_or(TASK);
        let line = line_of(text, address);
        let values = resource.get("values");
        let of_task = |name: &str| values.and_then(|v| v.get(name));
        out.tasks.push(ecs::Task::new(
            Layer::TerraformPlan,
            relative,
            line,
            address.to_owned(),
            |name| of_task(name).map(|value| (from_json(value, line), line)),
        ));
        let volumes = volumes(of_task("volume"));
        let past = values
            .and_then(Value::as_object)
            .into_iter()
            .flatten()
            .filter(|(name, value)| !says_nothing(name, value))
            .map(|(name, _)| name.clone())
            .collect();
        read_past(
            &mut out.read_past,
            relative,
            format!("`{address}`"),
            line,
            past,
        );
        let Some(definitions) = of_task("container_definitions").and_then(Value::as_str) else {
            continue;
        };
        let containers: Value = serde_json::from_str(definitions)
            .map_err(|e| format!("the container definitions of `{address}` are not JSON: {e}"))?;
        let around = Around {
            layer: Layer::TerraformPlan,
            file: relative,
            address,
            volumes: &volumes,
            fargate: of_task("requires_compatibilities")
                .is_some_and(|on| ecs::only_fargate(&from_json(on, line))),
        };
        for written in containers.as_array().into_iter().flatten() {
            let members = match from_json(written, line) {
                crate::hcl::Value::Object(members) => members,
                _ => Vec::new(),
            };
            let (unit, past) = container(&around, line, &members);
            read_past(&mut out.read_past, relative, unit.name.clone(), line, past);
            out.units.push(unit);
        }
    }
    let part = "the Terraform plan".to_owned();
    read_past(&mut out.read_past, relative, part, 1, kinds);
    Ok(out)
}

/// Whether a task's setting is one a rule asks about, or says nothing of how the task runs: a plan names every setting
/// a task can have, those nobody set as `null`, `false`, or empty.
fn says_nothing(name: &str, value: &Value) -> bool {
    let unset = match value {
        Value::Null | Value::Bool(false) => true,
        Value::String(text) => text.is_empty(),
        Value::Array(items) => items.is_empty(),
        _ => false,
    };
    let only_the_host = || {
        value.as_array().into_iter().flatten().all(|volume| {
            volume.as_object().into_iter().flatten().all(|(name, set)| {
                ["name", "host_path"].contains(&name.as_str()) || says_nothing(name, set)
            })
        })
    };
    unset
        || SAYS_NOTHING.contains(&name)
        || ecs::namespaces(Layer::TerraformPlan).contains(&name)
        || (name == "volume" && only_the_host())
}

/// The task's volumes that are folders of the host. AWS's provider writes a volume with none as an empty `host_path`.
fn volumes(written: Option<&Value>) -> Volumes {
    let host = written
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|volume| {
            let text = |name: &str| volume.get(name).and_then(Value::as_str);
            let path = text("host_path").filter(|path| !path.is_empty())?;
            let path = crate::hcl::Value::Text(path.to_owned());
            Some((text("name")?.to_owned(), path))
        })
        .collect();
    Volumes { host, open: false }
}

/// Every resource in a module of `planned_values`, child modules included.
pub fn collect<'a>(module: &'a Value, out: &mut Vec<&'a Value>) {
    out.extend(
        module
            .get("resources")
            .and_then(Value::as_array)
            .into_iter()
            .flatten(),
    );
    for child in module
        .get("child_modules")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
    {
        collect(child, out);
    }
}

/// The line the resource's address is first written on, for a finding to point at; the first line when it is not
/// found as written.
pub fn line_of(text: &str, address: &str) -> usize {
    let needle = format!("\"address\": \"{address}\"");
    let compact = format!("\"address\":\"{address}\"");
    text.lines()
        .position(|l| l.contains(&needle) || l.contains(&compact))
        .map_or(1, |i| i + 1)
}
