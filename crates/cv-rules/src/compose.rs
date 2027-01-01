//! A compose file (`compose.yaml`, `docker-compose.yml`, and their kin), read with `sv`'s YAML reader into one
//! [`Unit`] per service: its `image`, `build`, `environment`, `env_file`, `user`, and published ports, and what hands
//! it more of the host than a container has by default (`privileged`, `cap_add`, `pid`, `ipc`, and `network_mode`;
//! backlog 0919), whether it mounts the Docker socket (`volumes`; backlog 0920), one of the host's own folders
//! (`volumes`, and the file's own named volumes bound to a path of the host; backlog 0928), or a place where keys are
//! kept (backlog 0929), and whether it turns off one of the
//! kernel's guards (`security_opt`), shares more of the host's namespaces (`userns_mode`, `cgroup`, `uts`), or is
//! handed a disk or the memory of the host (`devices`, `device_cgroup_rules`; backlog 0921).

use crate::unit::{Build, EnvVar, HostAddress, Layer, Published, Starts, Unit, dir_of, join};
use std::collections::BTreeMap;
use sv_yaml::{Value, parse_marking_aliases};

/// Whether a file's name says it is a compose file.
pub fn is_compose(file_name: &str) -> bool {
    let lower = file_name.to_ascii_lowercase();
    let stem = lower
        .strip_suffix(".yml")
        .or_else(|| lower.strip_suffix(".yaml"));
    stem.is_some_and(|s| s.starts_with("docker-compose") || s.starts_with("compose"))
}

/// A service whose settings could not be read whole: its name, the line it starts on, and why.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NotRead {
    pub name: String,
    pub line: usize,
    pub why: String,
}

/// The services of a file: those read, and those that hold an alias, a merge key's alias, or a tag, which are never
/// followed (backlog 0750; ADR-157, Later, 9 December 2026). An anchor only names a value, and is read past. `Err`
/// when the file itself cannot be read, or has no `services` that can be.
pub fn read(relative: &str, text: &str) -> Result<(Vec<Unit>, Vec<NotRead>), String> {
    let document = parse_marking_aliases(text)?;
    let Some(Value::Map(services)) = document.get("services") else {
        return Err(match document.get("services") {
            Some(Value::Unread(_)) => {
                "its `services` is written with a YAML alias or tag, which cv does not follow"
            }
            _ => "it has no `services`",
        }
        .to_owned());
    };
    let dir = dir_of(relative);
    let bound = bound_volumes(&document);
    let mut out = Vec::new();
    let mut not_read = Vec::new();
    for (name, service) in services {
        let line = service.line().unwrap_or(1);
        if service.has_unread() {
            not_read.push(NotRead {
                name: name.clone(),
                line,
                why: "its settings use a YAML alias, a merge key (`<<: *name`), or a tag, which cv does not follow, so \
                      none of them was read"
                    .to_owned(),
            });
            continue;
        }
        let mut unit = Unit::new(
            Layer::Compose,
            relative,
            line,
            format!("compose service `{name}`"),
        );
        unit.image = service
            .get("image")
            .and_then(Value::text)
            .map(str::to_owned);
        unit.image_line = service.get("image").and_then(Value::line);
        unit.build = build(service, dir);
        unit.env = environment(service.get("environment"));
        unit.env_elsewhere = service.get("env_file").map(|v| match v {
            Value::Scalar(s, _) => s.clone(),
            Value::Seq(items) => items
                .iter()
                .find_map(|i| i.text().or_else(|| i.get("path").and_then(Value::text)))
                .unwrap_or("env_file")
                .to_owned(),
            _ => "env_file".to_owned(),
        });
        unit.user = service.get("user").and_then(|v| match v {
            Value::Scalar(s, l) => Some((s.clone(), *l)),
            _ => None,
        });
        unit.mounted = mounted(service);
        unit.working = service
            .get("working_dir")
            .and_then(Value::text)
            .map(str::to_owned);
        unit.entry = starts_of(service, "entrypoint");
        unit.command = starts_of(service, "command");
        if let Some(Value::Seq(ports)) = service.get("ports") {
            unit.published = ports.iter().filter_map(published).collect();
        }
        unit.host_network = match service.get("network_mode") {
            Some(Value::Scalar(mode, line)) if mode == "host" => Some(*line),
            _ => None,
        };
        more_of_the_host(service, &mut unit);
        unit.hardening = crate::hardening::read(service);
        for (written, line, mount) in mounts(service, &bound) {
            match mount {
                Mount::Socket => unit.socket_mounts.push((written, line)),
                Mount::HoldsSocket => unit.socket_mounts.push((
                    format!("{written} (a folder of the host that holds the Docker socket)"),
                    line,
                )),
                Mount::Unclear => unit.mounts_unclear.push((written, line)),
                Mount::HostWritable(what) => {
                    unit.host_writable
                        .push((format!("{written} ({what})"), line));
                }
                Mount::HostReadable(what) => {
                    unit.host_readable
                        .push((format!("{written} ({what})"), line));
                }
                Mount::ModeUnclear => unit.host_mode_unclear.push((written, line)),
                Mount::Keys(what) => unit.key_mounts.push((format!("{written} ({what})"), line)),
                Mount::Agent => unit.agent_sockets.push((written, line)),
                Mount::Other => {}
            }
        }
        for (written, line, guard) in guards(service) {
            match guard {
                // The finding's setting is `security_opt` already, so each entry is named bare.
                Guard::Off => unit.unconfined.push((
                    written
                        .strip_prefix("security_opt: ")
                        .unwrap_or(&written)
                        .to_owned(),
                    line,
                )),
                Guard::Unclear => unit.confinement_unclear.push((written, line)),
                Guard::Kept => {}
            }
        }
        for (written, line, device) in devices(service).into_iter().chain(device_rules(service)) {
            match device.said() {
                Some(what) => unit
                    .host_devices
                    .push((format!("{written} ({what})"), line)),
                None if device == Device::Unclear => unit.devices_unclear.push((written, line)),
                None => {}
            }
        }
        out.push(unit);
    }
    Ok((out, not_read))
}

/// The settings of a compose service that `cv` reads; any other is read past (backlog 0820). Of `volumes` it reads
/// only whether a mount is the Docker socket (backlog 0920), one of the host's own folders (backlog 0928), or a place
/// where keys are kept (backlog 0929), or an SSH agent's socket (backlog 0930), so every
/// other mount is still named as read past, and of
/// `devices` and `device_cgroup_rules` only whether one is a disk, the memory, or every device of the host, so every
/// other device is named as read past too (backlog 0921). A `read_only` that is off is named as well: no rule finds it
/// (backlog 0820).
pub const READ: [&str; 20] = [
    "image",
    "build",
    "environment",
    "env_file",
    "user",
    "ports",
    "network_mode",
    "privileged",
    "cap_add",
    "pid",
    "ipc",
    "volumes",
    "security_opt",
    "userns_mode",
    "cgroup",
    "uts",
    "devices",
    "device_cgroup_rules",
    "cap_drop",
    "read_only",
];

/// The parts of a path between its slashes, with `.` dropped and `..` taking the part before it.
fn path_parts(path: &str) -> Vec<&str> {
    let mut parts = Vec::new();
    for part in path.split('/') {
        match part {
            "" | "." => {}
            ".." => {
                parts.pop();
            }
            other => parts.push(other),
        }
    }
    parts
}

/// What one entry of a service's `security_opt` does to the kernel's guards around its container, as far as `cv` has
/// a rule for it (backlog 0921).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Guard {
    /// It turns one off: seccomp (the filter on what the container may ask of the kernel) or AppArmor `unconfined`,
    /// SELinux's `label` `disable`, or `systempaths=unconfined` (the cover over the parts of `/proc` and `/sys` that
    /// speak for the whole computer).
    Off,
    /// It leaves the guards as Docker has them, or adds one: `no-new-privileges`, `seccomp=builtin`, and
    /// `apparmor=docker-default`.
    Kept,
    /// `cv` cannot say: a seccomp or AppArmor profile or a label of the person's own, which `cv` does not read, an
    /// entry a variable fills in when compose runs, or one Docker has no such option for.
    Unclear,
}

/// Each entry of a service's `security_opt`, written as `security_opt: ENTRY`, with its line and what it does.
pub fn guards(service: &Value) -> Vec<(String, usize, Guard)> {
    let entries = match service.get("security_opt") {
        None | Some(Value::Null) => return Vec::new(),
        Some(Value::Seq(entries)) => entries,
        Some(other) => {
            return vec![(
                "security_opt, not written as a list".to_owned(),
                other.line().unwrap_or(1),
                Guard::Unclear,
            )];
        }
    };
    entries
        .iter()
        .map(|entry| {
            let line = entry.line().unwrap_or(1);
            match entry {
                Value::Scalar(text, _) => (format!("security_opt: {text}"), line, guard_is(text)),
                _ => (
                    "security_opt, with an entry that is not text".to_owned(),
                    line,
                    Guard::Unclear,
                ),
            }
        })
        .collect()
}

/// One `security_opt` entry, read as Docker reads it: `KEY=VALUE`, or `KEY:VALUE` when it holds no `=`, with the
/// names matched letter for letter (anything else Docker refuses, and `cv` calls unclear).
fn guard_is(text: &str) -> Guard {
    if text.contains('$') {
        return Guard::Unclear;
    }
    if text == "no-new-privileges" {
        return Guard::Kept;
    }
    let Some((key, value)) = text.split_once('=').or_else(|| text.split_once(':')) else {
        return Guard::Unclear;
    };
    match (key, value) {
        ("seccomp" | "apparmor" | "systempaths", "unconfined") | ("label", "disable") => Guard::Off,
        ("seccomp", "builtin") | ("apparmor", "docker-default") => Guard::Kept,
        // On or off, as Go's `ParseBool` reads it: off is what a container has when nothing is written.
        (
            "no-new-privileges",
            "1" | "t" | "T" | "TRUE" | "true" | "True" | "0" | "f" | "F" | "FALSE" | "false"
            | "False",
        ) => Guard::Kept,
        _ => Guard::Unclear,
    }
}

/// What one entry of a service's `devices` or `device_cgroup_rules` hands it, as far as `cv` has a rule for it
/// (backlog 0921).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Device {
    /// Every device of the host: `/dev` whole, or a rule for every device.
    All,
    /// The host's memory: `/dev/mem`, `/dev/kmem`, `/dev/port`, or a rule that allows them.
    Memory,
    /// A disk of the host, or a part of one: `/dev/sda`, `/dev/nvme0n1p2`, anything under `/dev/mapper` or
    /// `/dev/disk`, or a rule for block devices, which are disks.
    Disk,
    /// An entry `cv` cannot read: one a variable fills in when compose runs, or one in a form compose would not take.
    Unclear,
    /// Any other device (a serial port, a sound card, a graphics card). No rule looks at it, so it is named as read
    /// past: it may be what the app is for.
    Other,
}

impl Device {
    /// What a device that is a finding is, in a few words; `None` for one that is not.
    pub fn said(self) -> Option<&'static str> {
        match self {
            Device::All => Some("every device of the host"),
            Device::Memory => Some("the host's memory"),
            Device::Disk => Some("a disk of the host"),
            Device::Unclear | Device::Other => None,
        }
    }
}

/// Each entry of a service's `devices`, written as `devices: ENTRY` (the long form as `SOURCE:TARGET`), with its line
/// and what it is. What the service may do with the device (`r`, `w`, `m`) is not asked: reading a disk or the memory
/// whole already reads everything on it.
pub fn devices(service: &Value) -> Vec<(String, usize, Device)> {
    let entries = match service.get("devices") {
        None | Some(Value::Null) => return Vec::new(),
        Some(Value::Seq(entries)) => entries,
        Some(other) => {
            return vec![(
                "devices, not written as a list".to_owned(),
                other.line().unwrap_or(1),
                Device::Unclear,
            )];
        }
    };
    entries
        .iter()
        .map(|entry| {
            let line = entry.line().unwrap_or(1);
            match entry {
                // The short form, `HOST_PATH[:CONTAINER_PATH[:PERMISSIONS]]`: the first part is the host's.
                Value::Scalar(text, _) => {
                    let source = short_parts(text).first().copied().unwrap_or("");
                    (format!("devices: {text}"), line, device_is(source))
                }
                Value::Map(_) => match entry.get("source") {
                    Some(Value::Scalar(source, _)) => (
                        match entry.get("target").and_then(Value::text) {
                            Some(target) => format!("devices: {source}:{target}"),
                            None => format!("devices: {source}"),
                        },
                        line,
                        device_is(source),
                    ),
                    _ => (
                        "devices, with an entry that names no one source".to_owned(),
                        line,
                        Device::Unclear,
                    ),
                },
                _ => (
                    "devices, with an entry that is neither text nor a map".to_owned(),
                    line,
                    Device::Unclear,
                ),
            }
        })
        .collect()
}

/// What the host's side of a device mapping is. Only a path written whole from the host's top is read; a name the
/// container runtime picks a device by (`vendor.com/gpu=all`) is no path, and is another device.
fn device_is(source: &str) -> Device {
    if source.is_empty() || source.contains('$') {
        return Device::Unclear;
    }
    if !source.starts_with('/') {
        return Device::Other;
    }
    match path_parts(source).as_slice() {
        ["dev"] => Device::All,
        ["dev", "mem" | "kmem" | "port"] => Device::Memory,
        ["dev", "mapper" | "disk" | "block", ..] => Device::Disk,
        ["dev", name] if is_disk(name) => Device::Disk,
        _ => Device::Other,
    }
}

/// Whether a device's name under `/dev` is one Linux gives a disk or a part of one: `sda`, `sdb1`, `vda`, `xvdf`,
/// `hda`, `nvme0n1p2`, `mmcblk0`, `dm-0`, `md0`, `loop0` (and `loop-control`, which makes them), `nbd0`, `zd0`.
fn is_disk(name: &str) -> bool {
    let digits_off = name.trim_end_matches(|c: char| c.is_ascii_digit());
    // A prefix, then letters that count the disks (one for `hd`, at most three otherwise), then a part's number.
    let lettered = [("sd", 3), ("vd", 3), ("xvd", 3), ("hd", 1)]
        .iter()
        .any(|(prefix, most)| {
            digits_off.strip_prefix(prefix).is_some_and(|letters| {
                (1..=*most).contains(&letters.len())
                    && letters.chars().all(|c| c.is_ascii_lowercase())
            })
        });
    let numbered = ["nvme", "mmcblk", "dm-", "md", "loop", "nbd", "zd"]
        .iter()
        .any(|prefix| {
            name.strip_prefix(prefix)
                .is_some_and(|rest| rest.starts_with(|c: char| c.is_ascii_digit()))
        });
    lettered || numbered || name == "loop-control"
}

/// Each entry of a service's `device_cgroup_rules`, written as `device_cgroup_rules: ENTRY`, with its line and what
/// it allows. A rule allows a device without handing over its node; the container's root can make the node itself,
/// since Docker leaves it the capability to (`MKNOD`), so a rule for a disk is read as the disk.
pub fn device_rules(service: &Value) -> Vec<(String, usize, Device)> {
    let entries = match service.get("device_cgroup_rules") {
        None | Some(Value::Null) => return Vec::new(),
        Some(Value::Seq(entries)) => entries,
        Some(other) => {
            return vec![(
                "device_cgroup_rules, not written as a list".to_owned(),
                other.line().unwrap_or(1),
                Device::Unclear,
            )];
        }
    };
    entries
        .iter()
        .map(|entry| {
            let line = entry.line().unwrap_or(1);
            match entry {
                Value::Scalar(text, _) => {
                    (format!("device_cgroup_rules: {text}"), line, rule_is(text))
                }
                _ => (
                    "device_cgroup_rules, with an entry that is not text".to_owned(),
                    line,
                    Device::Unclear,
                ),
            }
        })
        .collect()
}

/// One rule, `TYPE MAJOR:MINOR ACCESS`, as the kernel's device controller takes it: `a` is every device, `b` a block
/// device (a disk), and `c` a character device, of which number 1's first, second, and fourth are the host's memory
/// (`/dev/mem`, `/dev/kmem`, `/dev/port`).
fn rule_is(text: &str) -> Device {
    if text.contains('$') {
        return Device::Unclear;
    }
    let words: Vec<&str> = text.split_whitespace().collect();
    let [kind, numbers, _access] = words.as_slice() else {
        return Device::Unclear;
    };
    let Some((major, minor)) = numbers.split_once(':') else {
        return Device::Unclear;
    };
    match (*kind, major, minor) {
        ("a", _, _) => Device::All,
        ("b", _, _) => Device::Disk,
        ("c", "*", _) | ("c", "1", "*" | "1" | "2" | "4") => Device::Memory,
        ("c", _, _) => Device::Other,
        _ => Device::Unclear,
    }
}

/// Where in the container compose mounts something: its volumes, and its configs and secrets.
pub(crate) fn mounted(service: &Value) -> Vec<String> {
    let mut out = Vec::new();
    if let Some(Value::Seq(volumes)) = service.get("volumes") {
        for volume in volumes {
            out.extend(match volume {
                Value::Scalar(text, _) => {
                    let parts = short_parts(text);
                    parts.get(1).or(parts.first()).map(|t| (*t).to_owned())
                }
                other => other.get("target").and_then(Value::text).map(str::to_owned),
            });
        }
    }
    for list in ["configs", "secrets"] {
        let Some(Value::Seq(items)) = service.get(list) else {
            continue;
        };
        out.extend(
            items
                .iter()
                .filter_map(|item| item.get("target").and_then(Value::text))
                .map(str::to_owned),
        );
    }
    out
}

/// An entry point or a command, as a compose file or a manifest writes it.
pub(crate) fn starts_of(container: &Value, setting: &str) -> Option<Starts> {
    let value = container.get(setting)?;
    let line = value.line().or(container.line())?;
    let words: Vec<&str> = match value {
        Value::Null => return None,
        // Written elsewhere: nothing is said of it, and it still takes the place of the image's.
        other if other.has_unread() => vec!["*"],
        Value::Seq(items) => items.iter().filter_map(Value::text).collect(),
        other => other.text().into_iter().collect(),
    };
    Some(Starts {
        text: words.join(" "),
        shell: false,
        line,
    })
}

/// What one entry of a service's `volumes` is, as far as `cv` has a rule for it (backlog 0920).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mount {
    /// The Docker socket itself, wherever it is (`/var/run/docker.sock`, `/run/docker.sock`, a rootless one under
    /// the person's own runtime folder), Podman's, which answers the same requests, or Docker's named pipe on Windows.
    Socket,
    /// A folder of the host that holds the socket: `/`, `/run`, or `/var/run`.
    HoldsSocket,
    /// A source `cv` cannot read as a path: one whose last part a variable fills in when compose runs, or an entry
    /// in a form compose would not take.
    Unclear,
    /// A folder or file where keys or sign-ins are kept, by its name (`.ssh`, `.aws/credentials`, `.kube/config`),
    /// with what it holds. Read-only or not is not asked: reading a key is the harm (backlog 0929).
    Keys(&'static str),
    /// The socket of an SSH agent, by its name: the variable `SSH_AUTH_SOCK`, or a socket named `ssh-auth.sock`. The
    /// container can use the keys the agent holds, read-only or not, and cannot copy them (backlog 0930).
    Agent,
    /// One of the host's own folders or files, which the service may change, with what it holds (backlog 0928).
    HostWritable(&'static str),
    /// One of the host's own folders or files that holds what is private to the host, mounted read-only, with what it
    /// holds (backlog 0928).
    HostReadable(&'static str),
    /// One of the host's own folders or files, with a mode `cv` cannot read as read-only or not (backlog 0928).
    ModeUnclear,
    /// Any other mount, a read-only one of a folder of the host that holds nothing private (`/proc` and `/sys`, as a
    /// monitoring agent mounts them) among them. No rule speaks of it, so it is named as read past.
    Other,
}

/// Each entry of a service's `volumes`, as the file writes it (the long form as `SOURCE:TARGET`), with its line and
/// what it is. Whether a mount is read-only is not asked: requests go through the socket, they are not written to it,
/// so a read-only mount of it gives the same control.
pub fn mounts(service: &Value, bound: &BTreeMap<String, String>) -> Vec<(String, usize, Mount)> {
    let entries = match service.get("volumes") {
        None | Some(Value::Null) => return Vec::new(),
        Some(Value::Seq(entries)) => entries,
        Some(other) => {
            return vec![(
                "volumes, not written as a list".to_owned(),
                other.line().unwrap_or(1),
                Mount::Unclear,
            )];
        }
    };
    entries
        .iter()
        .map(|entry| {
            let line = entry.line().unwrap_or(1);
            match entry {
                // The short form, `[SOURCE:]TARGET[:MODE]`. One part alone is a volume with no name, never the host's.
                Value::Scalar(text, _) => {
                    let parts = short_parts(text);
                    match parts.as_slice() {
                        [_] => (text.clone(), line, Mount::Other),
                        [source, rest @ ..] => {
                            // The third part is the mount's options, `ro` among them; with none it may be written to.
                            let read_only = match rest.get(1) {
                                None => Some(false),
                                Some(options) if options.contains('$') => None,
                                Some(options) => Some(options.split(',').any(|o| o.trim() == "ro")),
                            };
                            let (mount, device) = mount_is(source, read_only, bound);
                            (said_bound(text, device), line, mount)
                        }
                        [] => (text.clone(), line, Mount::Unclear),
                    }
                }
                // The long form: a map with `type`, `source`, and `target`. A volume's name is never a path, so the
                // source alone says what is mounted, whatever `type` says.
                Value::Map(_) => {
                    let target = entry.get("target").and_then(Value::text).unwrap_or("?");
                    match entry.get("source") {
                        None | Some(Value::Null) => (target.to_owned(), line, Mount::Other),
                        Some(Value::Scalar(source, _)) => {
                            let read_only = match entry.get("read_only") {
                                None | Some(Value::Null) => Some(false),
                                Some(Value::Scalar(value, _)) => boolean(value),
                                Some(_) => None,
                            };
                            let (mount, device) = mount_is(source, read_only, bound);
                            let written = match read_only {
                                Some(true) => format!("{source}:{target}:ro"),
                                _ => format!("{source}:{target}"),
                            };
                            (said_bound(&written, device), line, mount)
                        }
                        Some(_) => (
                            format!("a mount to {target} whose source is not one path"),
                            line,
                            Mount::Unclear,
                        ),
                    }
                }
                _ => (
                    "an entry that is neither text nor a map".to_owned(),
                    line,
                    Mount::Unclear,
                ),
            }
        })
        .collect()
}

/// The path of the host each of the file's own named volumes is bound to: a volume at the top of the file whose
/// `driver_opts` has `bind` among its `o` and a `device`. A service that mounts such a volume by its name mounts that
/// folder of the host (backlog 0928).
fn bound_volumes(document: &Value) -> BTreeMap<String, String> {
    let Some(Value::Map(volumes)) = document.get("volumes") else {
        return BTreeMap::new();
    };
    volumes
        .iter()
        .filter_map(|(name, volume)| {
            let options = volume.get("driver_opts")?;
            let binds = options
                .get("o")
                .and_then(Value::text)?
                .split(',')
                .any(|o| o.trim() == "bind");
            let device = options.get("device").and_then(Value::text)?;
            binds.then(|| (name.clone(), device.to_owned()))
        })
        .collect()
}

/// A mount as the file writes it, with the path of the host its named volume is bound to, when it is one.
fn said_bound(written: &str, device: Option<&str>) -> String {
    match device {
        Some(device) => format!("{written} (a volume bound to {device} at the top of the file)"),
        None => written.to_owned(),
    }
}

/// What a mount's source is, read-only or not: the Docker socket first, then a place where keys are kept, then one of
/// the host's own folders. A source that is the name of a volume bound to a path of the host is read as that path,
/// which is given back with it.
fn mount_is<'a>(
    source: &str,
    read_only: Option<bool>,
    bound: &'a BTreeMap<String, String>,
) -> (Mount, Option<&'a str>) {
    let device = bound.get(source).map(String::as_str);
    let path = device.unwrap_or(source);
    let read = match source_is(path) {
        _ if agent_socket(path) => Mount::Agent,
        // A home folder named by its variable is still a home folder, though no path can be read from it.
        Mount::Unclear if home_whole(path) => Mount::Other,
        read => read,
    };
    let mount = match (read, key_store(path), host_place(path)) {
        // A key is a key in whatever home it is kept, root's among them, and read-only does not keep it from being read.
        (Mount::Other, Some(what), _) => Mount::Keys(what),
        (Mount::Other, None, Some((what, private))) => match read_only {
            Some(false) => Mount::HostWritable(what),
            Some(true) if private => Mount::HostReadable(what),
            // Read-only, and nothing private in it: what a monitoring agent mounts by design.
            Some(true) => Mount::Other,
            None => Mount::ModeUnclear,
        },
        (mount, _, _) => mount,
    };
    (mount, device)
}

/// What a folder or file of the node is to a Kubernetes container that mounts it (backlog 0904), by the lists a compose
/// mount is held to.
pub(crate) fn node_mount(path: &str, read_only: bool) -> Mount {
    mount_is(path, Some(read_only), &BTreeMap::new()).0
}

/// Whether a path is a place where keys or sign-ins are kept, with what it holds in a few words (backlog 0929; the
/// list is ADR-157's, Later, 25 December 2026). It is read by its names, wherever it is: `~/.ssh`, `${HOME}/.ssh`,
/// `/home/ana/.ssh`, and `./deploy/.ssh` are all a folder of SSH keys. A file under one that holds no key
/// (`.ssh/known_hosts`, `.aws/config`) is not on the list, and neither is a home folder whole, which may hold none.
fn key_store(path: &str) -> Option<&'static str> {
    let slashed = unbraced(path).replace('\\', "/");
    let parts = path_parts(&slashed);
    for (at, part) in parts.iter().enumerate() {
        let under = parts.get(at + 1..).unwrap_or_default();
        let what = match (*part, under) {
            // The folder whole, or anything in it that is not a list of other computers, settings, or a public key.
            (".ssh", []) => Some("SSH keys"),
            (".ssh", [file, ..])
                if !matches!(
                    *file,
                    "known_hosts"
                        | "known_hosts.old"
                        | "config"
                        | "authorized_keys"
                        | "authorized_keys2"
                ) && !file.ends_with(".pub") =>
            {
                Some("SSH keys")
            }
            (".aws", [] | ["credentials" | "sso" | "cli", ..]) => {
                Some("the keys to an AWS account")
            }
            (".kube", [] | ["config"]) => Some("the sign-in to Kubernetes clusters"),
            (".azure", []) => Some("the sign-in to an Azure account"),
            (".gnupg", [] | ["private-keys-v1.d" | "secring.gpg", ..]) => {
                Some("GnuPG's private keys")
            }
            (".docker", [] | ["config.json"]) => Some("Docker's sign-ins to registries"),
            (".config", ["gcloud"])
            | (
                ".config",
                [
                    "gcloud",
                    "application_default_credentials.json"
                    | "credentials.db"
                    | "access_tokens.db"
                    | "legacy_credentials",
                    ..,
                ],
            ) => Some("the sign-in to a Google Cloud account"),
            (".config", ["gh"] | ["gh", "hosts.yml"]) => Some("the sign-in to GitHub"),
            // One file, by the name the tools that write it give it.
            ("id_rsa" | "id_ed25519" | "id_ecdsa" | "id_dsa", []) => Some("an SSH private key"),
            (
                ".netrc" | "_netrc" | ".git-credentials" | ".pypirc" | ".pgpass" | ".vault-token",
                [],
            ) => Some("saved passwords or sign-in tokens"),
            _ => None,
        };
        if what.is_some() {
            return what;
        }
    }
    None
}

/// A source with what is inside each variable's braces taken out: a variable in braces may hold slashes of its own
/// (`${SOCK:-/var/run/docker.sock}`), and it is one part of the path whatever its default says, since the shell's
/// value wins when there is one.
fn unbraced(source: &str) -> String {
    let mut whole = String::new();
    let mut depth = 0usize;
    for c in source.chars() {
        match c {
            '{' => depth += 1,
            '}' => depth = depth.saturating_sub(1),
            _ if depth == 0 => whole.push(c),
            _ => {}
        }
    }
    whole
}

/// Whether a source is the variable `name` and nothing else, braces or not, with or without a default
/// (`$HOME`, `${HOME}`, `${HOME:-/root}`), and with or without a slash after it.
fn variable_alone(source: &str, name: &str) -> bool {
    let source = source.trim().trim_end_matches(['/', '\\']);
    if let Some(inner) = source
        .strip_prefix("${")
        .and_then(|rest| rest.strip_suffix('}'))
    {
        // One variable and nothing after it: `${HOME:-/srv}/data${N}` also starts and ends with a brace.
        return unbraced(source) == "$"
            && inner
                .strip_prefix(name)
                .is_some_and(|after| after.is_empty() || after.starts_with([':', '-', '?', '+']));
    }
    source.strip_prefix('$') == Some(name)
}

/// Whether a source is the socket of an SSH agent, by its name: the variable every SSH tool reads to find it, or the
/// name Docker Desktop gives the one it passes on (`/run/host-services/ssh-auth.sock`). A socket under another name
/// is not known to be one (backlog 0930).
fn agent_socket(source: &str) -> bool {
    variable_alone(source, "SSH_AUTH_SOCK")
        || path_parts(&unbraced(source).replace('\\', "/")).last() == Some(&"ssh-auth.sock")
}

/// Whether a source is a person's home folder, whole: `~`, the variable that names it (`$HOME`, and
/// `$USERPROFILE` on Windows), or one folder under `/home` or macOS's `/Users` (backlog 0930). `cv` reads the compose
/// file, not the folder, so it says what a home folder is, not what this one holds.
fn home_whole(source: &str) -> bool {
    if variable_alone(source, "HOME") || variable_alone(source, "USERPROFILE") {
        return true;
    }
    if source.contains('$') || source.starts_with("//") {
        return false;
    }
    match path_parts(source).as_slice() {
        ["~"] => !source.starts_with('/'),
        ["home", _] => source.starts_with('/'),
        // `/Users/Shared` is the folder a Mac's users share, not one person's.
        ["Users", name] => source.starts_with('/') && *name != "Shared",
        _ => false,
    }
}

/// Whether a source is one of the host's own folders or files, or one that belongs to one of its users, with what
/// it holds in a few words and whether that is private, so that reading it alone is a finding: a person's home
/// folder whole, the list of keys that may sign in as someone, then [`host_folder`]'s list.
fn host_place(path: &str) -> Option<(&'static str, bool)> {
    if home_whole(path) {
        return Some((
            "a person's home folder, with their own files and any keys kept there",
            true,
        ));
    }
    // A list of public keys is not private, wherever it is; changing it adds a key that may sign in.
    let slashed = unbraced(path).replace('\\', "/");
    if let [.., ".ssh", "authorized_keys" | "authorized_keys2"] = path_parts(&slashed).as_slice() {
        return Some(("the list of keys that may sign in as its owner", false));
    }
    host_folder(path)
}

/// Whether a path, written whole from the host's top, is one of the host's own folders or files, with what it holds
/// in a few words and whether that is private to the host, so that reading it alone is a finding (backlog 0928; the
/// list is ADR-157's, Later, 25 December 2026). `/`, `/run`, and `/var/run` are [`Mount::HoldsSocket`] already. A
/// folder under one of these that is not named here (`/etc/nginx`, `/home/ana/app`) may be the app's own, and is not
/// on the list.
fn host_folder(path: &str) -> Option<(&'static str, bool)> {
    if !path.starts_with('/') || path.starts_with("//") || path.contains('$') {
        return None;
    }
    Some(match path_parts(path).as_slice() {
        ["etc"] => (
            "the host's settings, its accounts and passwords among them",
            true,
        ),
        ["etc", "shadow" | "gshadow"] => ("the host's passwords", true),
        ["etc", "ssh", ..] => ("the host's SSH keys and settings", true),
        ["etc", "passwd" | "group"] => ("the host's accounts", false),
        ["etc", "sudoers"] | ["etc", "sudoers.d" | "pam.d", ..] => {
            ("who may act as root on the host", false)
        }
        ["etc", "crontab" | "ld.so.preload"]
        | [
            "etc",
            "cron.d" | "cron.hourly" | "cron.daily" | "cron.weekly" | "cron.monthly" | "systemd",
            ..,
        ]
        | ["var", "spool", "cron", ..] => ("what the host runs as root", false),
        ["root"] => ("the home folder of the host's root user", true),
        ["root", ".ssh", ..] => ("the SSH keys of the host's root user", true),
        ["home"] => ("the home folders of the host's users", true),
        ["boot", ..] => ("the host's kernel and how it starts", false),
        ["usr" | "bin" | "sbin" | "lib" | "lib64"]
        | ["usr", "bin" | "sbin" | "lib" | "lib64" | "local"]
        | ["usr", "local", "bin" | "sbin"] => ("the programs the host runs", false),
        // One program (`/usr/bin/docker`): read-only it gives the container nothing its image could not hold, and
        // writable it changes what the host runs (backlog 0930).
        ["bin" | "sbin", _] | ["usr", "bin" | "sbin", _] | ["usr", "local", "bin" | "sbin", _] => {
            ("a program the host runs", false)
        }
        ["var"] | ["var", "lib"] => (
            "the host's own data, every container's files among it",
            true,
        ),
        ["var", "lib", "docker" | "containerd" | "kubelet"]
        | ["var", "lib", "docker" | "containerd" | "kubelet", _] => {
            ("the files of every container on the host", true)
        }
        ["proc", ..] | ["sys", ..] => ("the host's kernel and its settings", false),
        ["dev"] => ("the host's devices", false),
        _ => return None,
    })
}

/// The parts of a short-form mount, split at each colon that is not inside a variable's braces
/// (`${SOCK:-/var/run/docker.sock}:/var/run/docker.sock` is two parts).
pub(crate) fn short_parts(text: &str) -> Vec<&str> {
    let mut parts = Vec::new();
    let (mut depth, mut start) = (0usize, 0usize);
    for (at, c) in text.char_indices() {
        match c {
            '{' => depth += 1,
            '}' => depth = depth.saturating_sub(1),
            ':' if depth == 0 => {
                parts.extend(text.get(start..at));
                start = at + 1;
            }
            _ => {}
        }
    }
    parts.extend(text.get(start..));
    parts
}

/// What a mount's source is. The path is read as written, `.` and `..` worked out, with either slash; links on the
/// host are not followed, since `cv` reads files, not the host.
fn source_is(source: &str) -> Mount {
    let slashed = unbraced(source).replace('\\', "/");
    let parts = path_parts(&slashed);
    let last = parts.last().copied().unwrap_or("");
    if last.contains('$') {
        return Mount::Unclear;
    }
    let windows_pipe = matches!(parts.as_slice(), [.., before, _] if before.eq_ignore_ascii_case("pipe"))
        && last.eq_ignore_ascii_case("docker_engine");
    if last == "docker.sock" || last == "podman.sock" || windows_pipe {
        return Mount::Socket;
    }
    // Only a path written whole from the host's top can be said to hold the socket.
    if slashed.starts_with('/')
        && !slashed.starts_with("//")
        && !slashed.contains('$')
        && matches!(parts.as_slice(), [] | ["run"] | ["var", "run"])
    {
        return Mount::HoldsSocket;
    }
    Mount::Other
}

/// The settings that share one of the host's namespaces with the service when their value is `host`: its processes,
/// its shared memory, and its network (backlog 0919), and its users, its resource groups, and its name (backlog
/// 0921).
const HOST_NAMESPACES: [&str; 6] = ["pid", "ipc", "network_mode", "userns_mode", "cgroup", "uts"];

/// What hands the service more of the host than a container has by default (backlog 0919, as backlog 0849 reads a
/// Kubernetes container): `privileged`, a host namespace, and each capability `cap_add` adds beyond
/// `NET_BIND_SERVICE`, which Docker's containers hold already. A value written with a variable (`${MODE}`), or in a
/// form compose would not take, reads neither as on nor as off, and is kept apart so that the service is never said to
/// set none of them.
fn more_of_the_host(service: &Value, unit: &mut Unit) {
    match service.get("privileged") {
        None | Some(Value::Null) => {}
        Some(Value::Scalar(value, line)) => match boolean(value) {
            Some(true) => {
                unit.privileged = Some(*line);
                unit.escalated.push((format!("privileged: {value}"), *line));
            }
            Some(false) => {}
            None => unit.unclear.push((format!("privileged: {value}"), *line)),
        },
        Some(other) => unit.unclear.push((
            "privileged, as a list or a map".to_owned(),
            other.line().unwrap_or(unit.line),
        )),
    }
    for namespace in HOST_NAMESPACES {
        if let Some(Value::Scalar(value, line)) = service.get(namespace) {
            if value == "host" {
                unit.escalated
                    .push((format!("{namespace}: {value}"), *line));
            } else if value.contains('$') {
                unit.unclear.push((format!("{namespace}: {value}"), *line));
            }
        }
    }
    match service.get("cap_add") {
        None | Some(Value::Null) => {}
        Some(Value::Seq(added)) => {
            for capability in added {
                let Value::Scalar(name, line) = capability else {
                    unit.unclear.push((
                        "cap_add, with an entry that is not one word".to_owned(),
                        capability.line().unwrap_or(unit.line),
                    ));
                    continue;
                };
                if name.contains('$') {
                    unit.unclear.push((format!("cap_add: {name}"), *line));
                } else if !crate::hardening::given_anyway(name) {
                    unit.escalated.push((format!("cap_add: {name}"), *line));
                }
            }
        }
        Some(other) => unit.unclear.push((
            match other.text() {
                Some(value) => format!("cap_add: {value}"),
                None => "cap_add, as a map".to_owned(),
            },
            other.line().unwrap_or(unit.line),
        )),
    }
}

/// A setting that is on or off, as compose reads it: `true` and `false` in any mix of capitals, and, with a warning,
/// YAML 1.1's `y`, `yes`, `on`, `n`, `no`, and `off` (compose-go's `toBoolean`, `loader/interpolate.go`, read on 25
/// December 2026). `None` for anything else, a variable among them, which compose fills in from the shell.
pub(crate) fn boolean(value: &str) -> Option<bool> {
    match value.to_ascii_lowercase().as_str() {
        "true" | "y" | "yes" | "on" => Some(true),
        "false" | "n" | "no" | "off" => Some(false),
        _ => None,
    }
}

/// Each service read, with its line and the settings it sets that `cv` reads past and so does not assess, in the file's
/// order (backlog 0820). A service with none is left out, and so is one `read` could not read, which is said apart.
pub fn read_past(text: &str) -> Vec<(String, usize, Vec<String>)> {
    let Ok(document) = parse_marking_aliases(text) else {
        return Vec::new();
    };
    let Some(Value::Map(services)) = document.get("services") else {
        return Vec::new();
    };
    let bound = bound_volumes(&document);
    services
        .iter()
        .filter(|(_, service)| !service.has_unread())
        .filter_map(|(name, service)| {
            let Value::Map(settings) = service else {
                return None;
            };
            // `volumes` is read for the Docker socket alone (backlog 0920): each mount that is not one has had no rule
            // look at what it mounts, and is named so, where `volumes` was once named whole.
            let past: Vec<String> = settings
                .iter()
                .flat_map(|(key, _)| match key.as_str() {
                    "volumes" => mounts(service, &bound)
                        .into_iter()
                        .filter(|(_, _, mount)| *mount == Mount::Other)
                        .map(|(written, _, _)| format!("volumes: {written}"))
                        .collect(),
                    // As with `volumes`: a device that is no disk and no memory of the host has had no rule look at
                    // what it is, and may be what the app is for (backlog 0921).
                    "devices" | "device_cgroup_rules" => {
                        let entries = if key == "devices" {
                            devices(service)
                        } else {
                            device_rules(service)
                        };
                        entries
                            .into_iter()
                            .filter(|(_, _, device)| *device == Device::Other)
                            .map(|(written, _, _)| written)
                            .collect()
                    }
                    "read_only"
                        if service.get(key).and_then(Value::text).and_then(boolean)
                            == Some(false) =>
                    {
                        vec!["read_only: false".to_owned()]
                    }
                    // Which Dockerfile it is built from is read, and nothing else of how (backlog 1082).
                    "build" => match service.get("build") {
                        Some(Value::Map(build)) => build
                            .iter()
                            .filter(|(key, _)| {
                                !["context", "dockerfile", "dockerfile_inline"]
                                    .contains(&key.as_str())
                            })
                            .map(|(key, _)| format!("build.{key}"))
                            .collect(),
                        _ => Vec::new(),
                    },
                    key if READ.contains(&key) => Vec::new(),
                    key => vec![key.to_owned()],
                })
                .collect();
            (!past.is_empty()).then(|| (name.clone(), service.line().unwrap_or(1), past))
        })
        .collect()
}

/// `build: ./api` or `build: { context: ., dockerfile: docker/Dockerfile.prod }`: the Dockerfile, relative to the
/// folder. A context that is a web address or leaves the folder is not followed.
fn build(service: &Value, dir: &str) -> Option<Build> {
    let value = service.get("build")?;
    let line = value.line().unwrap_or(1);
    let (context, dockerfile) = match value {
        Value::Scalar(context, _) => (context.as_str(), "Dockerfile"),
        Value::Map(_) => (
            value.get("context").and_then(Value::text).unwrap_or("."),
            value
                .get("dockerfile")
                .and_then(Value::text)
                .unwrap_or("Dockerfile"),
        ),
        _ => return None,
    };
    if context.contains("://") || context.starts_with("git@") {
        return None;
    }
    let context = join(dir, context)?;
    // The service writes its Dockerfile in the compose file itself. Until 29 December 2026 the `Dockerfile` in its
    // context was read in its place, and a service whose own text says `USER root` was credited with that file's user.
    if value.get("dockerfile_inline").is_some() {
        return Some(Build {
            dockerfile: "the text of its `dockerfile_inline`".to_owned(),
            named: true,
            context,
            line,
        });
    }
    Some(Build {
        dockerfile: join(&context, dockerfile)?,
        named: value.get("dockerfile").and_then(Value::text).is_some(),
        context,
        line,
    })
}

/// `environment:` as a map (`NODE_ENV: production`) or a list (`- NODE_ENV=production`, or `- NODE_ENV` alone, which
/// passes the shell's value through).
fn environment(value: Option<&Value>) -> Vec<EnvVar> {
    match value {
        Some(Value::Map(pairs)) => pairs
            .iter()
            .map(|(name, v)| EnvVar {
                name: name.clone(),
                value: v.text().map(str::to_owned),
                line: v.line().unwrap_or(1),
            })
            .collect(),
        Some(Value::Seq(items)) => items
            .iter()
            .filter_map(|item| match item {
                Value::Scalar(s, line) => Some(match s.split_once('=') {
                    Some((name, value)) => EnvVar {
                        name: name.to_owned(),
                        value: Some(value.to_owned()),
                        line: *line,
                    },
                    None => EnvVar {
                        name: s.clone(),
                        value: None,
                        line: *line,
                    },
                }),
                _ => None,
            })
            .collect(),
        _ => Vec::new(),
    }
}

/// One entry of `ports:`. The short form is `[HOST:]CONTAINER[/PROTOCOL]`, where HOST is `[IP:]PORT`, with an IPv6
/// address in brackets; the long form is a map with `target`, `published`, and `host_ip`. Anything with a variable is
/// left unread: compose fills it in from the shell, so the address could be any.
fn published(entry: &Value) -> Option<Published> {
    let line = entry.line().unwrap_or(1);
    let (written, address) = match entry {
        Value::Scalar(text, _) => (text.clone(), short_port_address(text)),
        Value::Map(_) => {
            let written = format!(
                "target: {}",
                entry.get("target").and_then(Value::text).unwrap_or("?")
            );
            let address = match entry.get("host_ip") {
                None => HostAddress::All,
                Some(Value::Scalar(ip, _)) => ip_address(ip),
                Some(_) => HostAddress::Unread("host_ip".to_owned()),
            };
            (written, address)
        }
        _ => return None,
    };
    Some(Published {
        written,
        address,
        line,
    })
}

fn short_port_address(text: &str) -> HostAddress {
    if text.contains('$') {
        return HostAddress::Unread(text.to_owned());
    }
    let spec = text.split('/').next().unwrap_or(text);
    if let Some(rest) = spec.strip_prefix('[') {
        return match rest.split_once(']') {
            Some((ip, _)) => ip_address(ip),
            None => HostAddress::Unread(text.to_owned()),
        };
    }
    match spec.split(':').collect::<Vec<_>>().as_slice() {
        [_] | [_, _] => HostAddress::All,
        [ip, _, _] => ip_address(ip),
        _ => HostAddress::Unread(text.to_owned()),
    }
}

fn ip_address(ip: &str) -> HostAddress {
    if ip.contains('$') {
        HostAddress::Unread(ip.to_owned())
    } else if ip.is_empty() || ip == "0.0.0.0" || ip == "::" {
        HostAddress::All
    } else if ip.starts_with("127.") || ip == "::1" {
        HostAddress::Loopback
    } else {
        HostAddress::Named(ip.to_owned())
    }
}
