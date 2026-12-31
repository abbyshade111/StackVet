//! Traefik started another way than by compose or Kubernetes (backlog 1067): by a systemd service, by an Amazon ECS
//! task, or by a Dockerfile's own `CMD` and `ENTRYPOINT`. Each gives it the same flags and variables, so each is read by
//! [`crate::traefik::of_container`].

use crate::Folder;
use crate::dockerfile;
use crate::systemd::{self, added, sets_of, with_drop_ins};
use crate::systemd_env::{Word, assignments};
use crate::terraform_source::Doubt;
use crate::traefik::{Container, Source, is_image, of_container, of_variable};
use crate::unit::{EnvVar, Layer, Starts, Unit};
use sv_yaml::Value;

/// What starts Traefik in this folder, of these three.
pub fn read(folder: &mut Folder) {
    let mut found = Vec::new();
    for service in &folder.services {
        found.extend(of_service(folder, service));
    }
    found.extend(
        folder
            .units
            .iter()
            .filter(|u| is_ecs(u))
            .filter_map(of_task),
    );
    for file in &folder.dockerfiles {
        found.extend(of_dockerfile(folder, file));
    }
    folder.traefik.extend(found);
}

fn is_ecs(unit: &Unit) -> bool {
    matches!(
        unit.layer,
        Layer::TerraformPlan | Layer::TerraformSource | Layer::CloudFormation
    )
}

/// The words of a command that is kept as one text. A word with a space in it comes apart, and what follows is then no
/// flag, which is said.
fn words(starts: Option<&Starts>) -> Option<Value> {
    let starts = starts?;
    Some(Value::Seq(
        starts
            .text
            .split_whitespace()
            .map(|word| Value::Scalar(dockerfile::unquote(word), starts.line))
            .collect(),
    ))
}

/// Whether Traefik is what is started: its own image, or its program by name. Another program's flags can be spelled as
/// Traefik's are.
fn is_traefik(image: &str, program: &[&Option<Starts>]) -> bool {
    let first = program
        .iter()
        .find_map(|starts| starts.as_ref()?.text.split_whitespace().next());
    is_image(image)
        || first.is_some_and(|word| dockerfile::unquote(word).rsplit('/').next() == Some("traefik"))
}

fn of_task(unit: &Unit) -> Option<Source> {
    let image = unit.image.as_deref().unwrap_or_default();
    if !is_traefik(image, &[&unit.entry, &unit.command]) {
        return None;
    }
    let (program, given) = (words(unit.entry.as_ref()), words(unit.command.as_ref()));
    let mut source = of_container(Container {
        file: &unit.file,
        line: unit.line,
        layer: unit.layer,
        name: format!("Traefik in {}", unit.describe()),
        image: Some(image.to_owned()),
        program: program.as_ref(),
        given: given.as_ref(),
        env: variables(&unit.env),
        env_elsewhere: unit.env_elsewhere.as_deref(),
        mounted: unit.mounted.clone(),
        working: unit.working.as_deref(),
    })?;
    source.doubts.extend(unit.doubts.iter().cloned());
    Some(source)
}

fn variables(env: &[EnvVar]) -> Vec<crate::traefik::Setting> {
    env.iter()
        .filter_map(|v| of_variable(&v.name, v.value.as_deref(), v.line))
        .collect()
}

fn of_dockerfile(folder: &Folder, file: &crate::Dockerfile) -> Option<Source> {
    let ends = dockerfile::effective(&file.stages);
    let (program, given) = (words(ends.entry.as_ref()), words(ends.command.as_ref()));
    let last = file.stages.last()?;
    if !is_traefik(&ends.base, &[&ends.entry, &ends.command]) {
        return None;
    }
    let env: Vec<EnvVar> = ends
        .env
        .iter()
        .map(|(set, _)| EnvVar {
            name: set.name.clone(),
            value: Some(set.value.clone()),
            line: set.line,
        })
        .collect();
    let line = [&ends.entry, &ends.command]
        .into_iter()
        .flatten()
        .map(|s| s.line)
        .max()
        .unwrap_or(last.from_line);
    let mut source = of_container(Container {
        file: &file.file,
        line,
        layer: Layer::Dockerfile,
        name: format!("Traefik in the Dockerfile {}", file.file),
        image: Some(ends.base.clone()),
        program: program.as_ref(),
        given: given.as_ref(),
        env: variables(&env),
        env_elsewhere: None,
        mounted: file.stages.iter().flat_map(copied).collect(),
        // Where what is copied to `.` ends up is the folder it starts in, unless the file moves on from it.
        working: Some("."),
    })?;
    let told = folder.units.iter().find(|u| {
        u.build.as_ref().is_some_and(|b| b.dockerfile == file.file)
            && (u.command.is_some() || u.entry.is_some())
    });
    if let Some(unit) = told {
        source.doubts.push(Doubt::Replaced(format!(
            "{} starts it with a command of its own",
            unit.describe()
        )));
    }
    Some(source)
}

/// Where a stage's files are put: each by its own name, where it has one.
fn copied(stage: &dockerfile::Stage) -> Vec<String> {
    let mut out = Vec::new();
    for step in stage
        .steps
        .iter()
        .filter(|s| matches!(s.word.as_str(), "COPY" | "ADD"))
    {
        let words: Vec<String> = serde_json::from_str(&step.rest).unwrap_or_else(|_| {
            step.rest
                .split_whitespace()
                .filter(|word| !word.starts_with("--"))
                .map(dockerfile::unquote)
                .collect()
        });
        let Some((to, from)) = words.split_last() else {
            continue;
        };
        for one in from {
            let name = one.trim_end_matches('/').rsplit('/').next().unwrap_or(one);
            let as_a_file = to
                .rsplit('/')
                .next()
                .is_some_and(|last| last.contains('.') && last != ".");
            let unpacked = step.word == "ADD" && name.contains(".tar");
            out.push(
                if name.contains('.') && name != "." && !as_a_file && !unpacked {
                    format!("{}/{name}", to.trim_end_matches('/'))
                } else {
                    to.clone()
                },
            );
        }
    }
    out
}

/// Whether a drop-in changes what a service starts, or the variables it starts with.
fn speaks(unit: &systemd::Unit) -> bool {
    unit.of_service()
        .any(|s| s.name == "ExecStart" || s.name.starts_with("Environment"))
}

fn of_service(folder: &Folder, service: &systemd::Unit) -> Option<Source> {
    let (units, doubts) = with_drop_ins(folder, service, speaks);
    let sets = sets_of(&units);
    let (command, file) = added(&sets, "ExecStart").pop()?;
    let line = command.line;
    let mut unsure = false;
    let mut words: Vec<Value> = Vec::new();
    for word in assignments(
        command
            .value
            .trim_start_matches(['@', '-', ':', '+', '!', '|']),
    ) {
        match word {
            // systemd fills in `%i` and its like.
            Word::Read(word) if !word.replace("%%", "").contains('%') => {
                words.push(Value::Scalar(word, line));
            }
            _ => unsure = true,
        }
    }
    let starts = words.first().and_then(Value::text)?;
    if starts.rsplit('/').next() != Some("traefik") {
        return None;
    }
    let mut env = Vec::new();
    for (set, _) in added(&sets, "Environment") {
        for word in assignments(&set.value) {
            let Word::Read(word) = word else { continue };
            if let Some((name, value)) = word.split_once('=') {
                env.extend(of_variable(name, Some(value), set.line));
            }
        }
    }
    let from_file = added(&sets, "EnvironmentFile")
        .pop()
        .map(|_| "EnvironmentFile");
    let given = Value::Seq(words);
    let mut source = of_container(Container {
        file,
        line,
        layer: Layer::Systemd,
        name: format!("Traefik in the systemd service {}", service.file()),
        image: Some(String::new()),
        program: None,
        given: Some(&given),
        env,
        env_elsewhere: from_file,
        mounted: Vec::new(),
        working: None,
    })?;
    source.doubts.extend(doubts);
    if unsure {
        source.doubts.push(Doubt::Open(format!(
            "systemd fills in a part of what starts it ({file} line {line})"
        )));
    }
    // The computer's own files are not in the folder, as a container's are.
    source.doubts.push(Doubt::Open(
        "a settings file on that computer, such as one in `/etc/traefik`, would be read in place of its flags"
            .to_owned(),
    ));
    Some(source)
}
