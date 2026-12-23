//! Kubernetes manifests, read with `sv`'s YAML reader into one [`Unit`] per container of each workload: a `Pod`, or the
//! pod template of a `Deployment`, `StatefulSet`, `DaemonSet`, `ReplicaSet`, `Job`, or `CronJob`. Init containers are
//! left out, since they finish before the app starts.
//!
//! The user a container runs as is its own `securityContext`'s, or else the pod's, as Kubernetes applies them.

use crate::unit::{EnvVar, Layer, Unit};
use sv_yaml::{Value, parse_documents};

/// Whether a YAML file's text looks like a Kubernetes manifest, before it is parsed.
pub fn looks_like(text: &str) -> bool {
    text.contains("apiVersion:") && text.contains("kind:")
}

/// The containers of the file's workloads, or why it could not be read. A document of another kind (a `Service`, a
/// `ConfigMap`) holds none.
pub fn read(relative: &str, text: &str) -> Result<Vec<Unit>, String> {
    let mut out = Vec::new();
    for document in parse_documents(text)? {
        let Some(kind) = document.get("kind").and_then(Value::text) else {
            continue;
        };
        let Some(pod) = pod_of(&document, kind) else {
            continue;
        };
        let workload = document
            .get("metadata")
            .and_then(|m| m.get("name"))
            .and_then(Value::text)
            .unwrap_or("unnamed");
        let pod_context = pod.get("securityContext");
        let Some(Value::Seq(containers)) = pod.get("containers") else {
            continue;
        };
        for container in containers {
            let name = container
                .get("name")
                .and_then(Value::text)
                .unwrap_or("unnamed");
            let mut unit = Unit::new(
                Layer::Kubernetes,
                relative,
                container.line().unwrap_or(1),
                format!("container `{name}` of {kind} `{workload}`"),
            );
            unit.image = container
                .get("image")
                .and_then(Value::text)
                .map(str::to_owned);
            unit.env = env(container.get("env"));
            unit.env_elsewhere = container.get("envFrom").map(|_| "envFrom".to_owned());
            let own = container.get("securityContext");
            unit.user = field(own, "runAsUser").or_else(|| field(pod_context, "runAsUser"));
            unit.run_as_non_root =
                field(own, "runAsNonRoot").or_else(|| field(pod_context, "runAsNonRoot"));
            // What hands the container more of the host (backlog 0849): the container's own `privileged` and added
            // capabilities, and the pod's host namespaces, which every container in it shares.
            if let Some((value, line)) = field(own, "privileged") {
                match boolean(&value) {
                    Some(true) => {
                        unit.privileged = Some(line);
                        unit.escalated.push((format!("privileged: {value}"), line));
                    }
                    Some(false) => {}
                    None => unit.unclear.push((format!("privileged: {value}"), line)),
                }
            }
            for namespace in HOST_NAMESPACES {
                if let Some((value, line)) = field(Some(pod), namespace) {
                    match boolean(&value) {
                        Some(true) => unit.escalated.push((format!("{namespace}: {value}"), line)),
                        Some(false) => {}
                        None => unit.unclear.push((format!("{namespace}: {value}"), line)),
                    }
                }
            }
            if let Some(Value::Seq(added)) = own
                .and_then(|c| c.get("capabilities"))
                .and_then(|c| c.get("add"))
            {
                for capability in added {
                    let Value::Scalar(name, line) = capability else {
                        continue;
                    };
                    let bare = name.trim_start_matches("CAP_");
                    if !bare.eq_ignore_ascii_case("NET_BIND_SERVICE") {
                        unit.escalated
                            .push((format!("capabilities.add: {name}"), *line));
                    }
                }
            }
            out.push(unit);
        }
    }
    Ok(out)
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

/// The pod settings that share one of the host's namespaces with every container in the pod.
const HOST_NAMESPACES: [&str; 3] = ["hostNetwork", "hostPID", "hostIPC"];

/// A container's settings `cv` reads; the rest are read past.
const READ: &[&str] = &["name", "image", "env", "envFrom", "securityContext"];

/// The `securityContext` settings `cv` reads, a container's or a pod's; the rest are read past.
const READ_SECURITY: &[&str] = &["runAsUser", "runAsNonRoot", "privileged", "capabilities"];

/// Each container read, and each pod whose `securityContext` sets something more, with its line and the settings it
/// sets that `cv` reads past and so does not assess, in the file's order (backlog 0849; compose's and the
/// Dockerfile's are backlog 0820). A container's own `securityContext` settings are named `securityContext.<name>`.
pub fn read_past(text: &str) -> Vec<(String, usize, Vec<String>)> {
    let Ok(documents) = parse_documents(text) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for document in &documents {
        let Some(kind) = document.get("kind").and_then(Value::text) else {
            continue;
        };
        let Some(pod) = pod_of(document, kind) else {
            continue;
        };
        let workload = document
            .get("metadata")
            .and_then(|m| m.get("name"))
            .and_then(Value::text)
            .unwrap_or("unnamed");
        if let Some(context @ Value::Map(settings)) = pod.get("securityContext") {
            let past = unread_security(settings);
            if !past.is_empty() {
                out.push((
                    format!("the pod of {kind} `{workload}`"),
                    context.line().unwrap_or(1),
                    past,
                ));
            }
        }
        let Some(Value::Seq(containers)) = pod.get("containers") else {
            continue;
        };
        for container in containers {
            let Value::Map(settings) = container else {
                continue;
            };
            let name = container
                .get("name")
                .and_then(Value::text)
                .unwrap_or("unnamed");
            let mut past: Vec<String> = settings
                .iter()
                .map(|(key, _)| key.clone())
                .filter(|key| !READ.contains(&key.as_str()))
                .collect();
            if let Some(Value::Map(security)) = container.get("securityContext") {
                past.extend(unread_security(security));
            }
            if !past.is_empty() {
                out.push((
                    format!("container `{name}` of {kind} `{workload}`"),
                    container.line().unwrap_or(1),
                    past,
                ));
            }
        }
    }
    out
}

fn unread_security(settings: &[(String, Value)]) -> Vec<String> {
    settings
        .iter()
        .map(|(key, _)| key)
        .filter(|key| !READ_SECURITY.contains(&key.as_str()))
        .map(|key| format!("securityContext.{key}"))
        .collect()
}

/// The pod spec a workload of `kind` runs, if it is one `cv` reads.
fn pod_of<'a>(document: &'a Value, kind: &str) -> Option<&'a Value> {
    let spec = document.get("spec");
    match kind {
        "Pod" => spec,
        "Deployment" | "StatefulSet" | "DaemonSet" | "ReplicaSet" | "Job" => spec
            .and_then(|s| s.get("template"))
            .and_then(|t| t.get("spec")),
        "CronJob" => spec
            .and_then(|s| s.get("jobTemplate"))
            .and_then(|j| j.get("spec"))
            .and_then(|s| s.get("template"))
            .and_then(|t| t.get("spec")),
        _ => None,
    }
}

fn field(context: Option<&Value>, name: &str) -> Option<(String, usize)> {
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
