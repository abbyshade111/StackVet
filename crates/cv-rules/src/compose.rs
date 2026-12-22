//! A compose file (`compose.yaml`, `docker-compose.yml`, and their kin), read with `sv`'s YAML reader into one
//! [`Unit`] per service: its `image`, `build`, `environment`, `env_file`, and `user`.

use crate::unit::{Build, EnvVar, HostAddress, Layer, Published, Unit, dir_of, join};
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
        if let Some(Value::Seq(ports)) = service.get("ports") {
            unit.published = ports.iter().filter_map(published).collect();
        }
        unit.host_network = match service.get("network_mode") {
            Some(Value::Scalar(mode, line)) if mode == "host" => Some(*line),
            _ => None,
        };
        out.push(unit);
    }
    Ok((out, not_read))
}

/// The settings of a compose service that `cv` reads; any other is read past (backlog 0820).
pub const READ: [&str; 7] = [
    "image",
    "build",
    "environment",
    "env_file",
    "user",
    "ports",
    "network_mode",
];

/// Each service read, with its line and the settings it sets that `cv` reads past and so does not assess, in the file's
/// order (backlog 0820). A service with none is left out, and so is one `read` could not read, which is said apart.
pub fn read_past(text: &str) -> Vec<(String, usize, Vec<String>)> {
    let Ok(document) = parse_marking_aliases(text) else {
        return Vec::new();
    };
    let Some(Value::Map(services)) = document.get("services") else {
        return Vec::new();
    };
    services
        .iter()
        .filter(|(_, service)| !service.has_unread())
        .filter_map(|(name, service)| {
            let Value::Map(settings) = service else {
                return None;
            };
            let past: Vec<String> = settings
                .iter()
                .map(|(key, _)| key.clone())
                .filter(|key| !READ.contains(&key.as_str()))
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
    Some(Build {
        dockerfile: join(&context, dockerfile)?,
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
