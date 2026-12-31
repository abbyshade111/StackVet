//! Kubernetes manifests, read with `sv`'s YAML reader into one [`Unit`] per container of each workload: a `Pod`, or the
//! pod template of a `Deployment`, `StatefulSet`, `DaemonSet`, `ReplicaSet`, `ReplicationController`, `Job`, or
//! `CronJob`, on its own or in a `List`. Init and ephemeral containers are read with the rest (backlog 0904): they run
//! on the same node, and what one is handed is handed over whether or not the app has started. They are marked as
//! helpers, since a question about how the app itself runs is not one to ask of them.
//!
//! The user a container runs as is its own `securityContext`'s, or else the pod's, as Kubernetes applies them. The rest
//! of a pod's security settings are read in [`crate::pods`].

use crate::hardening::bare;
use crate::unit::{EnvVar, Layer, Unit};
use sv_yaml::{Value, parse_documents};

/// Whether a YAML file's text looks like a Kubernetes manifest, before it is parsed.
pub fn looks_like(text: &str) -> bool {
    text.contains("apiVersion:") && text.contains("kind:")
}

/// The file's objects, each item of a `List` among them on its own, or why the file could not be read.
pub fn documents(text: &str) -> Result<Vec<Value>, String> {
    let mut out = Vec::new();
    for document in parse_documents(text)? {
        match (
            document.get("kind").and_then(Value::text),
            document.get("items"),
        ) {
            (Some("List"), Some(Value::Seq(items))) => out.extend(items.iter().cloned()),
            _ => out.push(document),
        }
    }
    Ok(out)
}

/// The kinds a template leaves for Helm to say, of objects that have settings: such an object may be a workload, and is
/// read as none.
pub(crate) fn kinds_filled_in(documents: &[Value]) -> impl Iterator<Item = (&str, usize)> {
    documents
        .iter()
        .filter(|d| d.get("spec").is_some())
        .filter_map(|d| match d.get("kind")? {
            Value::Scalar(kind, line) if crate::helm::marked(kind) => Some((kind.as_str(), *line)),
            _ => None,
        })
}

/// Whether the file holds a list of objects with something in it: a `List`, as `kubectl get -o yaml` writes, or a list
/// of one kind (`PodList`). `cv` reads what is in a `List`; not every tool does (`cv-cli`'s `tools`, backlog 1035).
pub fn holds_a_list(text: &str) -> bool {
    parse_documents(text).is_ok_and(|documents| {
        documents.iter().any(|document| {
            document
                .get("kind")
                .and_then(Value::text)
                .is_some_and(|kind| kind.ends_with("List"))
                && matches!(document.get("items"), Some(Value::Seq(items)) if !items.is_empty())
        })
    })
}

/// One object of a manifest, by what tells it from another. `None` where the file does not write it as plain text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Object {
    pub kind: Option<String>,
    pub namespace: Option<String>,
    pub name: Option<String>,
}

/// The objects a manifest holds, each item of a `List` on its own, for comparing with what another tool says it read.
/// A document with neither an `apiVersion` nor a `kind` is no object, and is left out.
pub fn objects(text: &str) -> Result<Vec<Object>, String> {
    let of = |value: Option<&Value>| value.and_then(Value::text).map(str::to_owned);
    Ok(documents(text)?
        .iter()
        .filter(|document| document.get("apiVersion").is_some() || document.get("kind").is_some())
        .map(|document| {
            let metadata = document.get("metadata");
            Object {
                kind: of(document.get("kind")),
                namespace: of(metadata.and_then(|m| m.get("namespace"))),
                name: of(metadata.and_then(|m| m.get("name"))),
            }
        })
        .collect())
}

/// The pod a workload runs, with what the file calls the workload.
pub(crate) struct Workload<'a> {
    pub kind: &'a str,
    pub name: &'a str,
    /// The pod's own metadata: a `Pod`'s, or its template's.
    pub metadata: Option<&'a Value>,
    pub pod: &'a Value,
}

/// The lists of containers a pod has, with what a report calls one of each. Only the first list's serve the app.
pub(crate) const CONTAINERS: [(&str, &str); 3] = [
    ("containers", "container"),
    ("initContainers", "init container"),
    ("ephemeralContainers", "ephemeral container"),
];

/// One container of a pod, as the file writes it.
pub(crate) struct Written<'a> {
    pub value: &'a Value,
    /// How a report names it: "init container `migrate` of Deployment `web`".
    pub name: String,
    /// An init or an ephemeral container, which does not serve the app.
    pub helper: bool,
}

impl<'a> Workload<'a> {
    pub fn containers(&self) -> Vec<Written<'a>> {
        let mut out = Vec::new();
        for (list, called) in CONTAINERS {
            let Some(Value::Seq(containers)) = self.pod.get(list) else {
                continue;
            };
            out.extend(containers.iter().map(|value| {
                let name = value.get("name").and_then(Value::text).unwrap_or("unnamed");
                Written {
                    value,
                    name: format!("{called} `{name}` of {} `{}`", self.kind, self.name),
                    helper: list != "containers",
                }
            }));
        }
        out
    }

    /// How a report names the pod itself.
    pub fn describe(&self) -> String {
        format!("the pod of {} `{}`", self.kind, self.name)
    }
}

/// The file's workloads. An object of another kind (a `Service`, a `ConfigMap`) is none.
pub(crate) fn workloads(documents: &[Value]) -> Vec<Workload<'_>> {
    documents
        .iter()
        .filter_map(|document| {
            let kind = document.get("kind").and_then(Value::text)?;
            let holder = holder_of(document, kind)?;
            Some(Workload {
                kind,
                name: document
                    .get("metadata")
                    .and_then(|m| m.get("name"))
                    .and_then(Value::text)
                    .unwrap_or("unnamed"),
                metadata: holder.get("metadata"),
                pod: holder.get("spec")?,
            })
        })
        .collect()
}

/// The way in an object of `kind` to what holds the metadata and the spec of the pod it runs, if it is a workload `cv`
/// reads.
pub(crate) fn way_to_pod(kind: &str) -> Option<&'static [&'static str]> {
    match kind {
        "Pod" => Some(&[]),
        "Deployment"
        | "StatefulSet"
        | "DaemonSet"
        | "ReplicaSet"
        | "ReplicationController"
        | "Job"
        | crate::patches::WORKLOAD => Some(&["spec", "template"]),
        "CronJob" => Some(&["spec", "jobTemplate", "spec", "template"]),
        _ => None,
    }
}

fn holder_of<'a>(document: &'a Value, kind: &str) -> Option<&'a Value> {
    way_to_pod(kind)?
        .iter()
        .try_fold(document, |at, step| at.get(step))
}

/// The containers of the file's workloads.
pub fn units(relative: &str, documents: &[Value]) -> Vec<Unit> {
    let mut out = Vec::new();
    for workload in workloads(documents) {
        let pod_context = workload.pod.get("securityContext");
        for written in workload.containers() {
            let container = written.value;
            let mut unit = Unit::new(
                Layer::Kubernetes,
                relative,
                container.line().unwrap_or(1),
                written.name,
            );
            unit.helper = written.helper;
            unit.image = container
                .get("image")
                .and_then(Value::text)
                .map(str::to_owned);
            unit.env = env(container.get("env"));
            unit.env_elsewhere = container.get("envFrom").map(|_| "envFrom".to_owned());
            if let Some(Value::Seq(mounts)) = container.get("volumeMounts") {
                let targets = mounts.iter().filter_map(|m| m.get("mountPath"));
                unit.mounted = targets.filter_map(Value::text).map(str::to_owned).collect();
            }
            unit.working = container
                .get("workingDir")
                .and_then(Value::text)
                .map(str::to_owned);
            unit.entry = crate::compose::starts_of(container, "command");
            unit.command = crate::compose::starts_of(container, "args");
            let own = container.get("securityContext");
            unit.user = field(own, "runAsUser").or_else(|| field(pod_context, "runAsUser"));
            unit.run_as_non_root =
                field(own, "runAsNonRoot").or_else(|| field(pod_context, "runAsNonRoot"));
            // What hands the container more of the host (backlog 0849): the container's own `privileged` and added
            // capabilities, and the host namespaces its pod shares with every container in it; and (backlog 0904) the
            // host's resource groups, and a Windows container that runs as a process of the host.
            let windows = |context: Option<&Value>| {
                field(context.and_then(|c| c.get("windowsOptions")), "hostProcess")
            };
            if on(&mut unit, "privileged", field(own, "privileged")) {
                unit.privileged = unit.escalated.last().map(|(_, line)| *line);
            }
            for namespace in HOST_NAMESPACES {
                on(&mut unit, namespace, field(Some(workload.pod), namespace));
            }
            on(
                &mut unit,
                "hostCgroupNamespace",
                field(Some(container), "hostCgroupNamespace"),
            );
            on(
                &mut unit,
                "windowsOptions.hostProcess",
                windows(own).or_else(|| windows(pod_context)),
            );
            let (added, unclear) = capabilities(own, "add");
            unit.escalated.extend(
                added
                    .iter()
                    .filter(|(name, _)| !baseline_allows(name))
                    .map(|(name, line)| (format!("capabilities.add: {name}"), *line)),
            );
            unit.unclear.extend(unclear);
            out.push(unit);
        }
    }
    out
}

/// Keeps a setting that hands the container more of the host in `escalated` when it is on, and in `unclear` when it
/// reads as neither on nor off. Whether it is on.
fn on(unit: &mut Unit, name: &str, set: Option<(String, usize)>) -> bool {
    let Some((value, line)) = set else {
        return false;
    };
    let kept = match boolean(&value) {
        Some(true) => &mut unit.escalated,
        Some(false) => return false,
        None => &mut unit.unclear,
    };
    kept.push((format!("{name}: {value}"), line));
    boolean(&value) == Some(true)
}

/// What a `securityContext` writes, each with its line.
pub(crate) type Lines = Vec<(String, usize)>;

/// The capabilities a container's `securityContext` adds or drops (`list`), and what is written there in a form that
/// holds no name.
pub(crate) fn capabilities(own: Option<&Value>, list: &str) -> (Lines, Lines) {
    let (mut named, mut unclear) = (Vec::new(), Vec::new());
    match own
        .and_then(|c| c.get("capabilities"))
        .and_then(|c| c.get(list))
    {
        None | Some(Value::Null) => {}
        Some(Value::Seq(items)) => {
            for item in items {
                match item {
                    Value::Scalar(name, line) => named.push((name.clone(), *line)),
                    other => unclear.push((
                        format!("capabilities.{list}: an entry that is not a name"),
                        other.line().unwrap_or(1),
                    )),
                }
            }
        }
        Some(other) => unclear.push((
            format!(
                "capabilities.{list}: {}",
                other.text().unwrap_or("something that is not a list")
            ),
            other.line().unwrap_or(1),
        )),
    }
    (named, unclear)
}

/// Whether a capability is the one that only lets a program listen on a low port.
pub(crate) fn only_binds_ports(name: &str) -> bool {
    name.trim_start_matches("CAP_")
        .eq_ignore_ascii_case("NET_BIND_SERVICE")
}

/// Whether the baseline level of the Pod Security Standards allows a container to add this capability: those Docker gives
/// every container, but for `NET_RAW` (its "Capabilities" control, and the code that checks it, as they stood on 31
/// December 2026). Which of them a node's own container engine gives anyway is not in the manifest: containerd gives all
/// 14, and CRI-O nine. The standard takes each only in capitals and with no `CAP_`; written otherwise, an engine reads it
/// as the same capability or as none.
pub(crate) fn baseline_allows(name: &str) -> bool {
    crate::hardening::given_anyway(name) && bare(name) != "NET_RAW"
}

/// A setting that is on or off, as Kubernetes reads it. Its reader takes every spelling YAML 1.1 has for the two:
/// `True`, `yes`, and `on` are on as `true` is. Until 23 December 2026 only `true` was read as on, so
/// `privileged: True` was reported as "sets none of `privileged`…", and the container was credited as not running as
/// root. `None` for anything else, a template's placeholder among them, which is neither.
pub(crate) fn boolean(value: &str) -> Option<bool> {
    match value {
        "true" | "True" | "TRUE" | "y" | "Y" | "yes" | "Yes" | "YES" | "on" | "On" | "ON" => {
            Some(true)
        }
        "false" | "False" | "FALSE" | "n" | "N" | "no" | "No" | "NO" | "off" | "Off" | "OFF" => {
            Some(false)
        }
        _ => None,
    }
}

/// Whether a setting of an object's `spec` is a pod's, among those `cv` reads.
pub(crate) fn is_of_a_pod(key: &str) -> bool {
    key == "securityContext"
        || HOST_NAMESPACES.contains(&key)
        || CONTAINERS.iter().any(|(list, _)| *list == key)
}

/// The pod settings that share one of the host's namespaces with every container in the pod.
pub(crate) const HOST_NAMESPACES: [&str; 3] = ["hostNetwork", "hostPID", "hostIPC"];

/// A container's settings `cv` reads; the rest are read past.
const READ: &[&str] = &[
    "name",
    "image",
    "env",
    "envFrom",
    "securityContext",
    "ports",
    "volumeMounts",
    "livenessProbe",
    "readinessProbe",
    "startupProbe",
    "lifecycle",
    "hostCgroupNamespace",
];

/// The `securityContext` settings `cv` reads, a container's or a pod's; the rest are read past.
const READ_SECURITY: &[&str] = &[
    "runAsUser",
    "runAsNonRoot",
    "privileged",
    "capabilities",
    "allowPrivilegeEscalation",
    "seccompProfile",
    "appArmorProfile",
    "seLinuxOptions",
    "procMount",
    "sysctls",
    "windowsOptions",
    "cgroupOptions",
];

/// Each container read, and each pod that sets something more, with its line and the settings it
/// sets that `cv` reads past and so does not assess, in the file's order (backlog 0849; compose's and the
/// Dockerfile's are backlog 0820). A container's own `securityContext` settings are named `securityContext.<name>`.
pub fn read_past(documents: &[Value]) -> Vec<(String, usize, Vec<String>)> {
    let mut out = Vec::new();
    for workload in workloads(documents) {
        let context = workload.pod.get("securityContext");
        let mut line = context.and_then(Value::line);
        let mut past = Vec::new();
        if let Value::Map(settings) = workload.pod {
            past = unread_of_the_pod(settings);
            if !past.is_empty() {
                line = workload.pod.line();
            }
        }
        if let Some(Value::Map(settings)) = context {
            past.extend(unread_security(settings));
        }
        if !past.is_empty() {
            out.push((workload.describe(), line.unwrap_or(1), past));
        }
        for written in workload.containers() {
            let Value::Map(settings) = written.value else {
                continue;
            };
            let mut past: Vec<String> = settings
                .iter()
                .map(|(key, _)| key.clone())
                .filter(|key| !READ.contains(&key.as_str()))
                .collect();
            // A hook is read for the address it calls; a command one runs in the container is not.
            if let Some(Value::Map(hooks)) = written.value.get("lifecycle") {
                past.extend(
                    hooks
                        .iter()
                        .filter(|(_, hook)| hook.get("exec").is_some())
                        .map(|(name, _)| format!("lifecycle.{name}.exec")),
                );
            }
            if let Some(Value::Map(security)) = written.value.get("securityContext") {
                past.extend(unread_security(security));
            }
            if !past.is_empty() {
                out.push((written.name, written.value.line().unwrap_or(1), past));
            }
        }
    }
    out
}

/// The pod's own settings beside its containers (backlog 1082). `volumes` is read for what each container mounts, and a
/// name such as `$patch` is Kustomize's.
fn unread_of_the_pod(settings: &[(String, Value)]) -> Vec<String> {
    settings
        .iter()
        .map(|(key, _)| key)
        .filter(|key| !is_of_a_pod(key) && *key != "volumes" && !key.starts_with('$'))
        .cloned()
        .collect()
}

fn unread_security(settings: &[(String, Value)]) -> Vec<String> {
    settings
        .iter()
        .map(|(key, _)| key)
        .filter(|key| !READ_SECURITY.contains(&key.as_str()))
        .map(|key| format!("securityContext.{key}"))
        .collect()
}

pub(crate) fn field(context: Option<&Value>, name: &str) -> Option<(String, usize)> {
    match context?.get(name)? {
        Value::Scalar(s, line) => Some((s.clone(), *line)),
        _ => None,
    }
}

/// `env: [{name, value}]`; an entry with `valueFrom` has a value the file does not hold.
fn env(value: Option<&Value>) -> Vec<EnvVar> {
    let Some(Value::Seq(items)) = value else {
        return Vec::new();
    };
    items
        .iter()
        .filter_map(|item| {
            let name = item.get("name").and_then(Value::text)?;
            Some(EnvVar {
                name: name.to_owned(),
                value: item.get("value").and_then(Value::text).map(str::to_owned),
                line: item.line().unwrap_or(1),
            })
        })
        .collect()
}
