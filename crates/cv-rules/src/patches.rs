//! A Kustomize patch written inside a `kustomization.yaml`, and one that is a list of changes (a JSON patch, RFC 6902),
//! there or in a file of its own (backlog 1037).
//!
//! No patch is applied. Each is read for what it writes out itself, as [`crate::built`] reads one that is a manifest in a
//! file: a list of changes is made into the piece of a manifest it writes, so the same rules read it.

use crate::kubernetes;
use sv_yaml::Value;

/// More steps than this in one change's path is no place in a manifest.
const DEEPEST: usize = 40;

/// What a report calls the kind of object a change is made to, when only the change's path tells it.
pub const WORKLOAD: &str = "workload";

/// The name given to what a patch is laid over when it names none, or many.
const ANY: &str = "*";

/// What a patch says it is laid over.
#[derive(Debug, Default, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Target {
    kind: Option<String>,
    name: Option<String>,
}

impl Target {
    /// The `target` of one entry of `patches` or `patchesJson6902`, when it has one.
    pub fn of(entry: &Value) -> Option<Target> {
        let target = entry.get("target")?;
        let of = |key| target.get(key).and_then(Value::text).map(str::to_owned);
        Some(Target {
            kind: of("kind"),
            name: of("name"),
        })
    }

    fn name(&self) -> &str {
        self.name.as_deref().unwrap_or(ANY)
    }

    /// The kind to read a change under: the one named, or, when that is a pattern or nothing, the one that its path fits.
    fn kind(&self, path: &[String]) -> Option<String> {
        if let Some(kind) = &self.kind
            && kind.chars().all(char::is_alphanumeric)
        {
            return Some(kind.clone());
        }
        let at: Vec<&str> = path.iter().take(2).map(String::as_str).collect();
        Some(
            match at[..] {
                ["spec", "template"] => WORKLOAD,
                ["spec", "jobTemplate"] => "CronJob",
                ["spec", _] => "Pod",
                _ => return None,
            }
            .to_owned(),
        )
    }
}

/// The objects that the patch in `written` writes a part of, each with the line it is on in the `kustomization.yaml`.
pub fn inline(written: &Value, target: Option<&Target>) -> Result<Vec<Value>, String> {
    let Value::Scalar(text, line) = written else {
        return Err("it is not written as text".to_owned());
    };
    let documents = if text.starts_with(['|', '>']) {
        parse(&in_its_place(text, *line))?
    } else {
        // Between quotes: one line of the file, whatever lines it stands for.
        let mut documents = parse(&text.replace("\\n", "\n"))?;
        documents.iter_mut().for_each(|d| all_on(d, *line));
        documents
    };
    if let Some(Value::Seq(changes)) = documents.first() {
        return changed(changes, target);
    }
    Ok(documents
        .into_iter()
        .filter(|d| matches!(d, Value::Map(_)))
        .map(|d| laid_over(d, target))
        .collect())
}

/// The same for a file's text, when it is a list of changes; `None` when it is a manifest, which is read as one.
pub fn in_a_file(text: &str, target: Option<&Target>) -> Option<Result<Vec<Value>, String>> {
    let first = text
        .lines()
        .map(str::trim)
        .find(|line| !line.is_empty() && !line.starts_with('#') && *line != "---")?;
    if !first.starts_with(['-', '[']) {
        return None;
    }
    Some(match parse(text) {
        Ok(documents) => match documents.first() {
            Some(Value::Seq(changes)) => changed(changes, target),
            _ => return None,
        },
        Err(why) => Err(why),
    })
}

fn parse(text: &str) -> Result<Vec<Value>, String> {
    kubernetes::documents(text)
}

/// The text of a block (`|`, `>`), which starts with its mark on `line`, with each line where the file has it and without
/// the block's own indentation.
fn in_its_place(block: &str, line: usize) -> String {
    let lines: Vec<&str> = block.lines().skip(1).collect();
    let indent = lines
        .iter()
        .filter(|l| !l.trim().is_empty())
        .map(|l| l.len() - l.trim_start_matches(' ').len())
        .min()
        .unwrap_or(0);
    let mut out = "\n".repeat(line);
    for one in lines {
        out.push_str(one.get(indent..).unwrap_or(""));
        out.push('\n');
    }
    out
}

fn all_on(value: &mut Value, line: usize) {
    match value {
        Value::Scalar(_, at) | Value::Unread(at) => *at = line,
        Value::Seq(items) => items.iter_mut().for_each(|v| all_on(v, line)),
        Value::Map(pairs) => pairs.iter_mut().for_each(|(_, v)| all_on(v, line)),
        Value::Null => {}
    }
}

/// A piece of a manifest under the kind and the name of what it is laid over: with a target, its own may be anything.
fn laid_over(mut document: Value, target: Option<&Target>) -> Value {
    let Some(target) = target else {
        return document;
    };
    let line = document.line().unwrap_or(1);
    // The first two steps to what it writes, which tell its kind when the target does not.
    let way = document.get("spec").and_then(|spec| match spec {
        Value::Map(pairs) => pairs.iter().map(|(key, _)| key).find(|key| {
            let known = ["template", "jobTemplate"];
            known.contains(&key.as_str()) || kubernetes::is_of_a_pod(key)
        }),
        _ => None,
    });
    let way: Vec<String> = way.map_or_else(Vec::new, |key| vec!["spec".to_owned(), key.clone()]);
    if let Some(kind) = target.kind(&way) {
        put(&mut document, "kind", Value::Scalar(kind, line));
    }
    let Value::Map(pairs) = &mut document else {
        return document;
    };
    let name = Value::Scalar(target.name().to_owned(), line);
    match pairs.iter_mut().find(|(key, _)| key == "metadata") {
        Some((_, metadata @ Value::Map(_))) => put(metadata, "name", name),
        _ => put(
            &mut document,
            "metadata",
            Value::Map(vec![("name".to_owned(), name)]),
        ),
    }
    document
}

fn put(map: &mut Value, key: &str, value: Value) {
    if let Value::Map(pairs) = map {
        match pairs.iter_mut().find(|(k, _)| k == key) {
            Some((_, old)) => *old = value,
            None => pairs.push((key.to_owned(), value)),
        }
    }
}

/// What a list of changes writes, as a manifest that holds nothing else: one object, or none when it writes nothing in a
/// place `cv` knows. What it takes away, copies, or moves is not followed.
fn changed(changes: &[Value], target: Option<&Target>) -> Result<Vec<Value>, String> {
    let target = target.cloned().unwrap_or_default();
    let mut objects: Vec<(String, Value)> = Vec::new();
    for change in changes {
        let of = |key| change.get(key).and_then(Value::text);
        let (Some(op), Some(path)) = (of("op"), of("path")) else {
            return Err(
                "it is a list, and not every item of it is a change with an `op` and a `path`"
                    .to_owned(),
            );
        };
        let path = steps(path);
        if path.is_empty() || path.len() > DEEPEST {
            continue;
        }
        let Some(kind) = target.kind(&path) else {
            continue;
        };
        if !objects.iter().any(|(k, _)| *k == kind) {
            objects.push((kind.clone(), Value::Map(Vec::new())));
        }
        let Some((_, object)) = objects.iter_mut().find(|(k, _)| *k == kind) else {
            continue;
        };
        match (op, change.get("value")) {
            ("add", Some(value)) => write(object, &path, value.clone(), true),
            ("replace", Some(value)) => write(object, &path, value.clone(), false),
            ("remove", _) => take_away(object, &path),
            _ => {}
        }
    }
    Ok(objects
        .into_iter()
        .filter_map(|(kind, mut object)| {
            lists(&mut object, "");
            let line = object.line()?;
            let name = Value::Scalar(target.name().to_owned(), line);
            put(&mut object, "kind", Value::Scalar(kind, line));
            put(
                &mut object,
                "metadata",
                Value::Map(vec![("name".to_owned(), name)]),
            );
            Some(object)
        })
        .collect())
}

/// A path's steps: `/spec/template` is `spec`, then `template`. `~1` stands for a slash in one, and `~0` for a tilde.
fn steps(path: &str) -> Vec<String> {
    path.split('/')
        .skip(1)
        .map(|step| step.replace("~1", "/").replace("~0", "~"))
        .collect()
}

/// Whether a step is a place in a list: a number, or `-` for its end. Several written at one place are told apart by what
/// follows the `-`.
fn is_place(step: &str) -> bool {
    step.starts_with('-') || (!step.is_empty() && step.bytes().all(|b| b.is_ascii_digit()))
}

/// What `step` leads to in `value`, made when it is not there. The list a manifest has is not known, only the places in
/// it that the patch names, so until the end one is kept as a map from each place to what is there ([`lists`]).
fn within<'a>(value: &'a mut Value, step: &str) -> &'a mut Value {
    if !matches!(value, Value::Map(_) | Value::Seq(_)) {
        *value = Value::Map(Vec::new());
    }
    match value {
        Value::Seq(items) => {
            let known = step.parse::<usize>().ok().filter(|i| *i < items.len());
            let at = known.unwrap_or_else(|| {
                items.push(Value::Null);
                items.len() - 1
            });
            items.get_mut(at).expect("there, or just put there")
        }
        Value::Map(pairs) => {
            let known = pairs.iter().position(|(key, _)| key == step && step != "-");
            let at = known.unwrap_or_else(|| {
                let key = match step {
                    "-" => format!("-{}", pairs.len()),
                    step => step.to_owned(),
                };
                pairs.push((key, Value::Null));
                pairs.len() - 1
            });
            let (_, there) = pairs.get_mut(at).expect("there, or just put there");
            there
        }
        other => other,
    }
}

fn write(object: &mut Value, path: &[String], value: Value, adds: bool) {
    let Some((last, before)) = path.split_last() else {
        return;
    };
    let mut at = object;
    for step in before {
        at = within(at, step);
    }
    // Added at a place in a list, it goes in before what is there, which stays.
    if adds && is_place(last) {
        match at {
            Value::Seq(items) => {
                let place = last.parse().unwrap_or(items.len()).min(items.len());
                items.insert(place, value);
                return;
            }
            Value::Map(pairs) => {
                let count = pairs.len();
                if let Some((key, _)) = pairs.iter_mut().find(|(key, _)| key == last) {
                    *key = format!("-{count}");
                }
            }
            _ => {}
        }
    }
    *within(at, last) = value;
}

fn take_away(object: &mut Value, path: &[String]) {
    let Some((last, before)) = path.split_last() else {
        return;
    };
    let mut at = object;
    for step in before {
        let next = match at {
            Value::Map(pairs) => pairs.iter_mut().find(|(k, _)| k == step).map(|(_, v)| v),
            Value::Seq(items) => step.parse::<usize>().ok().and_then(|i| items.get_mut(i)),
            _ => None,
        };
        match next {
            Some(next) => at = next,
            None => return,
        }
    }
    match at {
        Value::Map(pairs) => pairs.retain(|(key, _)| key != last),
        Value::Seq(items) => {
            if let Some(i) = last.parse::<usize>().ok().filter(|i| *i < items.len()) {
                items.remove(i);
            }
        }
        _ => {}
    }
}

/// Makes each map of places in a list into the list, a container among them named by its place where the patch does not
/// give its name. `key` is what `value` is under.
fn lists(value: &mut Value, key: &str) {
    match value {
        Value::Seq(items) => items.iter_mut().for_each(|v| lists(v, "")),
        Value::Map(pairs) => {
            pairs.iter_mut().for_each(|(key, v)| lists(v, key));
            if pairs.is_empty() || !pairs.iter().all(|(key, _)| is_place(key)) {
                return;
            }
            let places = std::mem::take(pairs).into_iter().map(|(place, mut item)| {
                let line = item.line().unwrap_or(1);
                if key.ends_with("ontainers") && item.get("name").is_none() {
                    let place = if place.starts_with('-') { "-" } else { &place };
                    let name = Value::Scalar(format!("{key}/{place}"), line);
                    put(&mut item, "name", name);
                }
                item
            });
            *value = Value::Seq(places.collect());
        }
        _ => {}
    }
}

/// A patch's objects as the rules read them. What it marks to be taken out of the manifest (`$patch: delete`) is left out,
/// since what is written beside the mark says only which one. And a pod whose own settings it writes, naming no container,
/// is given one to stand for all it has: such a setting holds for each, and the rules judge containers.
pub fn as_read(documents: Vec<Value>) -> Vec<Value> {
    let mut documents = without_deleted(documents);
    documents.iter_mut().for_each(give_a_container);
    documents
}

fn give_a_container(document: &mut Value) {
    let way = document.get("kind").and_then(Value::text);
    let Some(way) = way.and_then(kubernetes::way_to_pod) else {
        return;
    };
    let pod = way.iter().chain(&["spec"]).try_fold(document, |at, step| {
        let Value::Map(pairs) = at else { return None };
        pairs.iter_mut().find(|(k, _)| k == step).map(|(_, v)| v)
    });
    let Some(pod) = pod else { return };
    let named = kubernetes::CONTAINERS
        .iter()
        .any(|(list, _)| matches!(pod.get(list), Some(Value::Seq(items)) if !items.is_empty()));
    let own = kubernetes::HOST_NAMESPACES
        .iter()
        .chain(&["securityContext"]);
    let line = own.filter_map(|key| pod.get(key)?.line()).min();
    if let (false, Some(line)) = (named, line) {
        let any = ("name".to_owned(), Value::Scalar(ANY.to_owned(), line));
        put(pod, "containers", Value::Seq(vec![Value::Map(vec![any])]));
    }
}

fn without_deleted(documents: Vec<Value>) -> Vec<Value> {
    fn deleted(value: &Value) -> bool {
        value.get("$patch").and_then(Value::text) == Some("delete")
    }
    fn prune(value: Value) -> Value {
        match value {
            Value::Seq(items) => Value::Seq(without_deleted(items)),
            Value::Map(pairs) => Value::Map(
                pairs
                    .into_iter()
                    .filter(|(_, v)| !deleted(v))
                    .map(|(k, v)| (k, prune(v)))
                    .collect(),
            ),
            other => other,
        }
    }
    documents
        .into_iter()
        .filter(|d| !deleted(d))
        .map(prune)
        .collect()
}
