//! The rest of what a Kubernetes pod is handed or keeps, held to Kubernetes' own Pod Security Standards (backlog 0904):
//! the page that says, setting by setting, what a pod may ask for at the `baseline` level, which stops the known ways
//! out of a container, and at the `restricted` level, which adds today's hardening. It was read on 29 December 2026, from
//! <https://kubernetes.io/docs/concepts/security/pod-security-standards/>, and each list here is that page's.
//!
//! | The standard's control | `cv`'s rule |
//! |---|---|
//! | Host namespaces, privileged containers, HostProcess, capabilities added (baseline) | [`rules::KUBERNETES_PRIVILEGED`] |
//! | HostPath volumes | [`rules::KUBERNETES_HOST_PATH`], [`rules::KUBERNETES_NODE_FOLDER`] |
//! | Host ports | [`rules::KUBERNETES_HOST_PORT`] |
//! | Host in probes and lifecycle hooks | [`rules::KUBERNETES_PROBE_HOST`] |
//! | AppArmor, SELinux, `/proc` mount type, seccomp set to `Unconfined` | [`rules::KUBERNETES_UNCONFINED`] |
//! | Sysctls | [`rules::KUBERNETES_SYSCTLS`] |
//! | Privilege escalation (restricted) | [`rules::KUBERNETES_ESCALATION`] |
//! | Seccomp left out (restricted) | [`rules::KUBERNETES_NO_SECCOMP`] |
//! | Capabilities not dropped, or added back (restricted) | [`rules::KUBERNETES_CAPABILITIES_KEPT`] |
//! | Volume types, cgroup options (restricted) | [`rules::KUBERNETES_NOT_RESTRICTED`] |
//! | Running as root (restricted) | [`rules::CONTAINER_ROOT`] |
//!
//! A setting that takes effect for a whole container is judged as it takes effect: a container's own profile wins over
//! its pod's, and a privileged container has no profile and can always gain privileges, whatever else is written, so
//! nothing is credited to one.

use crate::compose::{Mount, node_mount};
use crate::defaults::{Table, Version};
use crate::kubernetes::{
    Lines, Workload, baseline_allows, boolean, capabilities, field, only_binds_ports, workloads,
};
use crate::outcome::{Assessed, Outcome, Place, Rule};
use crate::unit::Layer;
use crate::{Folder, rules};
use sv_yaml::Value;

/// One pod, with what the rules here ask of it as a whole, and its containers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pod {
    pub file: String,
    pub name: String,
    pub line: usize,
    /// Each kernel setting (`sysctls`) outside the standard's list of safe ones, and each entry with no name to read.
    pub sysctls: Asked,
    /// Each volume of a type the restricted level leaves out, and each container that may write its own cgroup.
    pub beyond: Lines,
    pub containers: Vec<Container>,
}

/// What a file writes that a rule finds, and what it writes that `cv` cannot read or cannot judge.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Asked {
    pub found: Lines,
    pub unclear: Lines,
}

/// A setting with one value.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum Set {
    #[default]
    Absent,
    To(String, usize),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Container {
    pub name: String,
    pub line: usize,
    /// Each folder of the node it mounts that gives it the node, or an account's keys.
    pub takes_node: Lines,
    /// Each other folder of the node it mounts.
    pub node_folders: Lines,
    pub host_ports: Asked,
    pub probe_hosts: Lines,
    pub unconfined: Asked,
    pub escalation: Set,
    pub seccomp: Set,
    pub dropped: Asked,
    /// Each capability added beyond those the baseline level allows, and what is added in a form `cv` cannot read.
    pub added: Lines,
    /// Each one added that the baseline level allows and the restricted level does not (backlog 1083).
    pub added_back: Lines,
    /// Why nothing about how it is confined can be credited: it is privileged, or `cv` cannot tell.
    pub privileged: Option<String>,
    /// The pod says it runs on Windows, where the restricted level's Linux settings do not apply.
    pub windows: bool,
}

/// The kernel settings the standard counts as safe (its "Sysctls" control, as it stood on 29 December 2026): each is the
/// container's or the pod's own, and not the node's.
const SAFE_SYSCTLS: [&str; 14] = [
    "kernel.shm_rmid_forced",
    "net.ipv4.ip_local_port_range",
    "net.ipv4.ip_unprivileged_port_start",
    "net.ipv4.tcp_syncookies",
    "net.ipv4.ping_group_range",
    "net.ipv4.ip_local_reserved_ports",
    "net.ipv4.tcp_keepalive_time",
    "net.ipv4.tcp_fin_timeout",
    "net.ipv4.tcp_keepalive_intvl",
    "net.ipv4.tcp_keepalive_probes",
    "net.ipv4.tcp_rmem",
    "net.ipv4.tcp_wmem",
    "net.ipv4.tcp_slow_start_after_idle",
    "net.ipv4.tcp_notsent_lowat",
];

/// The volume types the restricted level permits. One with a name and no type is an `emptyDir`.
const PERMITTED_VOLUMES: [&str; 8] = [
    "configMap",
    "csi",
    "downwardAPI",
    "emptyDir",
    "ephemeral",
    "persistentVolumeClaim",
    "projected",
    "secret",
];

/// The SELinux types the standard permits.
const SELINUX_TYPES: [&str; 5] = [
    "",
    "container_t",
    "container_init_t",
    "container_kvm_t",
    "container_engine_t",
];

/// The sockets a node's container engine takes orders on, beside Docker's and Podman's.
const ENGINE_SOCKETS: [&str; 3] = ["containerd.sock", "crio.sock", "cri-dockerd.sock"];

const APPARMOR_ANNOTATION: &str = "container.apparmor.security.beta.kubernetes.io/";

/// The pods of the file's workloads.
pub fn read(relative: &str, documents: &[Value]) -> Vec<Pod> {
    workloads(documents)
        .iter()
        .map(|workload| pod(relative, workload))
        .collect()
}

fn pod(relative: &str, workload: &Workload) -> Pod {
    let spec = workload.pod;
    let mut beyond = Lines::new();
    let mounted: Vec<&str> = workload
        .containers()
        .iter()
        .flat_map(|c| list(c.value.get("volumeMounts")))
        .filter_map(|m| m.get("name").and_then(Value::text))
        .collect();
    for volume in list(spec.get("volumes")) {
        let name = volume
            .get("name")
            .and_then(Value::text)
            .unwrap_or("unnamed");
        let Value::Map(settings) = volume else {
            continue;
        };
        for (kind, set) in settings {
            if kind == "name" || matches!(set, Value::Null) {
                continue;
            }
            let line = set.line().or_else(|| volume.line()).unwrap_or(1);
            if kind == "hostPath" {
                // One a container mounts is that container's to answer for.
                if !mounted.contains(&name) {
                    beyond.push((
                        format!("volume `{name}` of type hostPath, which no container mounts"),
                        line,
                    ));
                }
            } else if !PERMITTED_VOLUMES.contains(&kind.as_str()) {
                beyond.push((format!("volume `{name}` of type {kind}"), line));
            }
        }
    }
    let containers: Vec<Container> = workload
        .containers()
        .iter()
        .map(|written| {
            let mode = written
                .value
                .get("securityContext")
                .and_then(|c| c.get("cgroupOptions"));
            if let Some((mode, line)) = field(mode, "mountMode")
                && mode != "ReadOnly"
            {
                beyond.push((
                    format!("cgroupOptions.mountMode: {mode} of {}", written.name),
                    line,
                ));
            }
            container(workload, written.value, written.name.clone())
        })
        .collect();
    let mut sysctls = Asked::default();
    match spec.get("securityContext").and_then(|c| c.get("sysctls")) {
        None | Some(Value::Null) => {}
        Some(Value::Seq(entries)) => {
            for entry in entries {
                match field(Some(entry), "name") {
                    Some((name, line)) if templated(&name) => sysctls.unclear.push((name, line)),
                    Some((name, line)) => {
                        // Kubernetes takes slashes between the parts as well as dots, since 1.25.
                        if !SAFE_SYSCTLS.contains(&name.replace('/', ".").as_str()) {
                            sysctls.found.push((name, line));
                        }
                    }
                    None => sysctls.unclear.push((
                        "an entry with no name".to_owned(),
                        entry.line().unwrap_or(1),
                    )),
                }
            }
        }
        Some(other) => sysctls
            .unclear
            .push(("not a list".to_owned(), other.line().unwrap_or(1))),
    }
    Pod {
        file: relative.to_owned(),
        name: workload.describe(),
        line: spec.line().unwrap_or(1),
        sysctls,
        beyond,
        containers,
    }
}

fn container(workload: &Workload, written: &Value, name: String) -> Container {
    let spec = workload.pod;
    let shared = spec.get("securityContext");
    let own = written.get("securityContext");
    let (takes_node, node_folders) = node_mounts(spec, written);
    let (added, added_unclear) = capabilities(own, "add");
    let (added_back, added): (Lines, Lines) = added
        .into_iter()
        .filter(|(name, _)| !only_binds_ports(name))
        .partition(|(name, _)| baseline_allows(name));
    let (dropped, dropped_unclear) = capabilities(own, "drop");
    let privileged = match field(own, "privileged") {
        Some((value, line)) => match boolean(&value) {
            Some(false) => None,
            Some(true) => Some(format!(
                "the container is privileged (line {line}), and Kubernetes gives a privileged container no such guard, \
                 whatever else the manifest writes"
            )),
            None => Some(format!(
                "the manifest writes `privileged: {value}` (line {line}), which cv cannot read as on or off, and \
                 Kubernetes gives a privileged container no such guard, whatever else the manifest writes"
            )),
        },
        None => None,
    };
    Container {
        line: written.line().unwrap_or(1),
        takes_node,
        node_folders,
        host_ports: host_ports(written),
        probe_hosts: probe_hosts(written),
        unconfined: unconfined(workload, own, shared, written),
        escalation: set(own, "allowPrivilegeEscalation"),
        seccomp: set(effective(own, shared, "seccompProfile"), "type"),
        dropped: Asked {
            found: dropped,
            unclear: dropped_unclear,
        },
        added: added.into_iter().chain(added_unclear).collect(),
        added_back,
        privileged,
        windows: field(spec.get("os"), "name").is_some_and(|(os, _)| os == "windows"),
        name,
    }
}

/// The container's own value of a profile when it writes one, or else its pod's, as Kubernetes applies them: one is
/// taken whole, never joined to the other.
fn effective<'a>(
    own: Option<&'a Value>,
    shared: Option<&'a Value>,
    name: &str,
) -> Option<&'a Value> {
    let written = |context: Option<&'a Value>| {
        context
            .and_then(|c| c.get(name))
            .filter(|v| !matches!(v, Value::Null))
    };
    written(own).or_else(|| written(shared))
}

fn set(context: Option<&Value>, name: &str) -> Set {
    match context.and_then(|c| c.get(name)) {
        None | Some(Value::Null) => match context {
            // A profile that is there and holds no type: neither left out nor readable.
            Some(profile) if name == "type" => Set::To(
                "a profile with no type".to_owned(),
                profile.line().unwrap_or(1),
            ),
            _ => Set::Absent,
        },
        Some(Value::Scalar(value, line)) => Set::To(value.clone(), *line),
        Some(other) => Set::To(
            "something that is not one value".to_owned(),
            other.line().unwrap_or(1),
        ),
    }
}

fn list(value: Option<&Value>) -> &[Value] {
    match value {
        Some(Value::Seq(items)) => items,
        _ => &[],
    }
}

/// Whether a value waits for a template or a variable to fill it in.
fn templated(value: &str) -> bool {
    value.contains("{{") || value.contains('$') || crate::helm::marked(value)
}

/// The node's folders a container mounts (`hostPath`), those that give it the node or an account's keys apart from the
/// rest. A folder of the node is a finding whatever it is, since the standard forbids them all: what one gives decides
/// which.
fn node_mounts(spec: &Value, written: &Value) -> (Lines, Lines) {
    let (mut takes, mut folders) = (Lines::new(), Lines::new());
    for mount in list(written.get("volumeMounts")) {
        let Some(name) = mount.get("name").and_then(Value::text) else {
            continue;
        };
        let Some(host) = list(spec.get("volumes"))
            .iter()
            .filter(|v| v.get("name").and_then(Value::text) == Some(name))
            .find_map(|v| v.get("hostPath").filter(|h| !matches!(h, Value::Null)))
        else {
            continue;
        };
        let line = mount.line().unwrap_or(1);
        let Some((path, _)) = field(Some(host), "path") else {
            folders.push((
                "a folder of the node with no path cv can read".to_owned(),
                line,
            ));
            continue;
        };
        // Only a part of the folder is mounted when the mount names one.
        let whole = match field(Some(mount), "subPath") {
            Some((part, _)) if !part.is_empty() => format!("{}/{part}", path.trim_end_matches('/')),
            _ => path,
        };
        let read_only = field(Some(mount), "readOnly").map(|(value, _)| boolean(&value));
        let mode = match read_only {
            Some(Some(true)) => ", read-only",
            Some(None) => ", read-only or not in a way cv cannot read",
            Some(Some(false)) | None => "",
        };
        // A mode cv cannot read is taken as one that lets the container write: Kubernetes' own default.
        match takes_the_node(&whole, read_only == Some(Some(true))) {
            Some(what) => takes.push((format!("{whole}{mode} ({what})"), line)),
            None => folders.push((format!("{whole}{mode}"), line)),
        }
    }
    (takes, folders)
}

/// What a folder or file of the computer a container runs on is, when mounting it gives the container that computer, or
/// keys kept there.
pub(crate) fn takes_the_node(path: &str, read_only: bool) -> Option<&'static str> {
    const ENGINE: &str = "the socket that gives the node's container engine its orders";
    if path
        .rsplit('/')
        .next()
        .is_some_and(|last| ENGINE_SOCKETS.contains(&last))
    {
        return Some(ENGINE);
    }
    match node_mount(path, read_only) {
        Mount::Socket => Some(ENGINE),
        Mount::HoldsSocket => Some("a folder that holds the node's container engine's socket"),
        Mount::Agent => Some("an SSH agent's socket"),
        Mount::Keys(what) | Mount::HostWritable(what) => Some(what),
        Mount::HostReadable(_) | Mount::ModeUnclear | Mount::Unclear | Mount::Other => None,
    }
}

fn host_ports(written: &Value) -> Asked {
    let mut asked = Asked::default();
    for port in list(written.get("ports")) {
        let Some((value, line)) = field(Some(port), "hostPort") else {
            continue;
        };
        match value.parse::<u32>() {
            Ok(0) => {}
            Ok(_) => asked.found.push((value, line)),
            Err(_) => asked.unclear.push((value, line)),
        }
    }
    asked
}

/// Each address a probe or a lifecycle hook names for the node to call in place of the pod's own.
fn probe_hosts(written: &Value) -> Lines {
    let mut out = Lines::new();
    let probes = ["livenessProbe", "readinessProbe", "startupProbe"].map(|p| (p, written.get(p)));
    let hooks =
        ["postStart", "preStop"].map(|h| (h, written.get("lifecycle").and_then(|l| l.get(h))));
    for (called, handler) in probes.into_iter().chain(hooks) {
        for how in ["httpGet", "tcpSocket"] {
            if let Some((host, line)) = field(handler.and_then(|h| h.get(how)), "host")
                && !host.is_empty()
            {
                out.push((format!("{called}.{how}.host: {host}"), line));
            }
        }
    }
    out
}

/// What turns off one of the kernel's guards around a container: a seccomp or AppArmor profile of `Unconfined`, the
/// cover over `/proc` taken off, or an SELinux type that is confined by nothing. A profile, a label, a user, or a role
/// of the person's own is one `cv` cannot judge: the standard permits the first and not the others, and what any of
/// them allows is not in the manifest.
fn unconfined(
    workload: &Workload,
    own: Option<&Value>,
    shared: Option<&Value>,
    written: &Value,
) -> Asked {
    let mut asked = Asked::default();
    for name in ["seccompProfile", "appArmorProfile"] {
        if let Set::To(kind, line) = set(effective(own, shared, name), "type") {
            match kind.as_str() {
                "RuntimeDefault" => {}
                "Unconfined" => asked.found.push((format!("{name}: {kind}"), line)),
                _ => asked.unclear.push((format!("{name}: {kind}"), line)),
            }
        }
    }
    let called = written.get("name").and_then(Value::text).unwrap_or("");
    let annotations = workload.metadata.and_then(|m| m.get("annotations"));
    if let Some((profile, line)) = field(annotations, &format!("{APPARMOR_ANNOTATION}{called}")) {
        let said = (
            format!("the annotation {APPARMOR_ANNOTATION}{called}: {profile}"),
            line,
        );
        match profile.as_str() {
            "" | "runtime/default" => {}
            "unconfined" => asked.found.push(said),
            _ => asked.unclear.push(said),
        }
    }
    if let Set::To(kind, line) = set(own, "procMount") {
        match kind.as_str() {
            "Default" => {}
            "Unmasked" => asked.found.push((format!("procMount: {kind}"), line)),
            _ => asked.unclear.push((format!("procMount: {kind}"), line)),
        }
    }
    let label = effective(own, shared, "seLinuxOptions");
    if let Some((kind, line)) = field(label, "type")
        && !SELINUX_TYPES.contains(&kind.as_str())
    {
        let said = (format!("seLinuxOptions.type: {kind}"), line);
        match kind.as_str() {
            // The types that are containers' in name and are held back by nothing.
            "spc_t" | "unconfined_t" => asked.found.push(said),
            _ => asked.unclear.push(said),
        }
    }
    for name in ["user", "role"] {
        if let Some((value, line)) = field(label, name)
            && !value.is_empty()
        {
            asked
                .unclear
                .push((format!("seLinuxOptions.{name}: {value}"), line));
        }
    }
    asked
}

// ---- The rules ----------------------------------------------------------------------------------------------------

/// Every rule of this file, with what it settled.
pub fn run(folder: &Folder, table: &Table) -> Vec<(&'static Rule, Vec<Assessed>)> {
    let each = |rule: &'static Rule, judge: &dyn Fn(&Container, &str) -> Option<Outcome>| {
        let settled = folder
            .pods
            .iter()
            .flat_map(|pod| pod.containers.iter().map(move |c| (pod, c)))
            .filter_map(|(pod, c)| {
                let outcome = judge(c, &pod.file)?;
                Some(assessed(rule, &pod.file, &c.name, c.line, outcome))
            })
            .collect();
        (rule, settled)
    };
    let whole = |rule: &'static Rule, judge: &dyn Fn(&Pod) -> Option<Outcome>| {
        let settled = folder
            .pods
            .iter()
            .filter_map(|pod| Some(assessed(rule, &pod.file, &pod.name, pod.line, judge(pod)?)))
            .collect();
        (rule, settled)
    };
    vec![
        each(&rules::KUBERNETES_HOST_PATH, &|c, file| {
            found(&c.takes_node, file)
        }),
        each(&rules::KUBERNETES_NODE_FOLDER, &|c, file| {
            found(&c.node_folders, file)
        }),
        each(&rules::KUBERNETES_UNCONFINED, &|c, file| {
            found(&c.unconfined.found, file).or_else(|| {
                let (said, line) = c.unconfined.unclear.first()?;
                Some(unknown(format!(
                    "the manifest writes `{said}` ({file} line {line}), which cv cannot say leaves the guard on: it \
                     does not read a seccomp or AppArmor profile or an SELinux label of your own, or a value a \
                     template fills in"
                )))
            })
        }),
        each(&rules::KUBERNETES_HOST_PORT, &|c, file| {
            found(&c.host_ports.found, file).or_else(|| {
                let (said, line) = c.host_ports.unclear.first()?;
                Some(unknown(format!(
                    "the manifest writes `hostPort: {said}` ({file} line {line}), which is not a number cv can read"
                )))
            })
        }),
        whole(&rules::KUBERNETES_SYSCTLS, &|pod| {
            found(&pod.sysctls.found, &pod.file).or_else(|| {
                let (said, line) = pod.sysctls.unclear.first()?;
                Some(unknown(format!(
                    "the pod's `sysctls` ({} line {line}) hold something cv cannot read as the name of a kernel \
                     setting: {said}",
                    pod.file
                )))
            })
        }),
        each(&rules::KUBERNETES_PROBE_HOST, &|c, file| {
            found(&c.probe_hosts, file)
        }),
        each(&rules::KUBERNETES_ESCALATION, &|c, file| {
            Some(escalation(c, file, table))
        }),
        each(&rules::KUBERNETES_NO_SECCOMP, &|c, file| {
            seccomp(c, file, table)
        }),
        each(&rules::KUBERNETES_CAPABILITIES_KEPT, &|c, file| {
            Some(kept(c, file, table))
        }),
        whole(&rules::KUBERNETES_NOT_RESTRICTED, &|pod| {
            found(&pod.beyond, &pod.file)
        }),
    ]
}

fn unknown(why: impl Into<String>) -> Outcome {
    Outcome::Unknown { why: why.into() }
}

fn at(file: &str, line: usize) -> Place {
    Place {
        file: file.to_owned(),
        line,
        layer: Layer::Kubernetes,
    }
}

fn assessed(rule: &Rule, file: &str, name: &str, line: usize, outcome: Outcome) -> Assessed {
    Assessed {
        rule_id: rule.id,
        setting: rule.setting,
        unit: format!("{name} in {file}"),
        unit_at: at(file, line),
        outcome,
        reported_by: None,
    }
}

/// One finding that names everything written, at the first one's line; nothing when nothing was. A pod has none of these
/// unless it asks for one, so one that asks for none is not spoken of: no default is credited, and nothing is left
/// unknown.
fn found(written: &Lines, file: &str) -> Option<Outcome> {
    let (_, line) = written.first()?;
    Some(Outcome::SetUnsafe {
        value: written
            .iter()
            .map(|(said, _)| said.as_str())
            .collect::<Vec<_>>()
            .join(", "),
        at: at(file, *line),
    })
}

/// Why the restricted level's Linux settings are not judged for a container, if they are not.
fn no_guard(c: &Container) -> Option<Outcome> {
    if c.windows {
        return Some(unknown(
            "the pod says it runs on Windows, where this setting does not apply",
        ));
    }
    c.privileged.clone().map(unknown)
}

fn missing(table: &Table, id: &str) -> Outcome {
    match table.holding(id, Version::Any) {
        Some(default) if !default.safe => Outcome::MissingDefaultUnsafe {
            defaults: vec![default.clone()],
        },
        _ => unknown(format!("the table of defaults holds no `{id}`")),
    }
}

fn escalation(c: &Container, file: &str, table: &Table) -> Outcome {
    if let Some(why) = no_guard(c) {
        return why;
    }
    match &c.escalation {
        Set::Absent => missing(table, "kubernetes.allow-privilege-escalation"),
        Set::To(value, line) => match boolean(value) {
            Some(true) => Outcome::SetUnsafe {
                value: value.clone(),
                at: at(file, *line),
            },
            // Kubernetes says that one with SYS_ADMIN can always gain privileges, and that the two cannot be set
            // together; a capability cv cannot read may be that one. One the baseline level allows, such as CHOWN, lets a
            // process gain nothing it did not start with.
            Some(false) if !c.added.is_empty() => unknown(format!(
                "`allowPrivilegeEscalation` is `{value}` ({file} line {line}), and the container adds capabilities ({}), \
                 some of which let a process gain privileges whatever it says",
                c.added
                    .iter()
                    .map(|(said, _)| said.as_str())
                    .collect::<Vec<_>>()
                    .join(", ")
            )),
            Some(false) => Outcome::SetSafe {
                value: value.clone(),
                at: at(file, *line),
            },
            None => unknown(format!(
                "`allowPrivilegeEscalation` is `{value}` ({file} line {line}), which cv cannot read as on or off"
            )),
        },
    }
}

/// `None` for a profile that is turned off by name: [`rules::KUBERNETES_UNCONFINED`] has the finding.
fn seccomp(c: &Container, file: &str, table: &Table) -> Option<Outcome> {
    if let Set::To(kind, _) = &c.seccomp
        && kind == "Unconfined"
    {
        return None;
    }
    if let Some(why) = no_guard(c) {
        return Some(why);
    }
    Some(match &c.seccomp {
        Set::Absent => missing(table, "kubernetes.seccomp-profile"),
        Set::To(kind, line) if kind == "RuntimeDefault" => Outcome::SetSafe {
            value: kind.clone(),
            at: at(file, *line),
        },
        Set::To(kind, line) => unknown(format!(
            "the seccomp profile is `{kind}` ({file} line {line}): the standard permits a profile of your own \
             (`Localhost`), but cv does not read what one allows"
        )),
    })
}

fn kept(c: &Container, file: &str, table: &Table) -> Outcome {
    if let Some(why) = no_guard(c) {
        return why;
    }
    if let Some((said, line)) = c.dropped.unclear.first() {
        return unknown(format!(
            "the manifest writes `{said}` ({file} line {line}), which cv cannot read as a list of capabilities"
        ));
    }
    let names = || {
        c.dropped
            .found
            .iter()
            .map(|(name, _)| name.as_str())
            .collect::<Vec<_>>()
            .join(", ")
    };
    let Some((_, first)) = c.dropped.found.first() else {
        return missing(table, "kubernetes.capabilities");
    };
    if let Some((_, line)) = c.dropped.found.iter().find(|(name, _)| name == "ALL") {
        // Dropping them all and adding some back is not having dropped them all.
        let back: Vec<&str> = c.added_back.iter().map(|(name, _)| name.as_str()).collect();
        return match (c.added.first(), c.added_back.first()) {
            (None, None) => Outcome::SetSafe {
                value: "ALL".to_owned(),
                at: at(file, *line),
            },
            // The restricted level lets a container add back only the one for low ports.
            (None, Some((_, first))) => Outcome::SetUnsafe {
                value: format!("ALL, with {} added back", back.join(", ")),
                at: at(file, *first),
            },
            (Some((said, back)), _) => unknown(format!(
                "the container drops every capability ({file} line {line}) and adds back `{said}` (line {back}), which \
                 is `{}`'s to say",
                rules::KUBERNETES_PRIVILEGED.id
            )),
        };
    }
    if c.dropped
        .found
        .iter()
        .any(|(name, _)| name.eq_ignore_ascii_case("ALL") || templated(name))
    {
        return unknown(format!(
            "the manifest drops `{}` ({file} line {first}): the standard takes only `ALL`, in capitals, as every \
             capability, and cv cannot say that the node's container engine reads this as that",
            names()
        ));
    }
    Outcome::SetUnsafe {
        value: names(),
        at: at(file, *first),
    }
}

#[cfg(test)]
#[path = "pods_tests.rs"]
mod pods_tests;
