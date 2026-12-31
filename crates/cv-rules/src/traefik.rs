//! Traefik's settings (backlog 1051), read from each place a folder writes them: its own files (`traefik.yml`, and the
//! routes it is told to read), the flags and environment of a container that runs it, a compose service's labels, and
//! Traefik's own kinds of Kubernetes object. Each becomes one list of settings, by path, for [`crate::traefik_rules`].
//!
//! What Traefik takes from where was read in the source of 3.8.3 (`pkg/cli`, and `github.com/traefik/paerser` 0.2.2) and
//! tried on that release on 30 December 2026: a settings file it finds is read alone, then flags alone, then the
//! environment. A name counts in any letters' case, and one it does not know at the top of a file is passed over.

use crate::terraform_source::Doubt;
use crate::unit::{Image, Layer, filled_in};
use crate::{Folder, dockerfile, kubernetes};
use sv_yaml::Value;
use toml::Spanned;
use toml::de::{DeTable, DeValue};

/// One setting: its path, as written (`http`, `serversTransports`, `shop`, `insecureSkipVerify`), and its value.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Setting {
    pub path: Vec<String>,
    /// `None` when it is decided somewhere the file does not hold: a variable, a template, or a YAML alias.
    pub value: Option<String>,
    pub line: usize,
}

impl Setting {
    /// Whether its path is this one, or starts with it. `*` stands for a name the person chose.
    fn starts(&self, path: &[&str]) -> bool {
        self.path.len() >= path.len()
            && self
                .path
                .iter()
                .zip(path)
                .all(|(own, asked)| *asked == "*" || own.eq_ignore_ascii_case(asked))
    }

    pub fn is(&self, path: &[&str]) -> bool {
        self.path.len() == path.len() && self.starts(path)
    }

    /// `true` or `false`, in each spelling Traefik takes (Go's `strconv.ParseBool`).
    pub fn flag(&self) -> Option<bool> {
        match self.value.as_deref()? {
            "1" | "t" | "T" | "TRUE" | "true" | "True" => Some(true),
            "0" | "f" | "F" | "FALSE" | "false" | "False" => Some(false),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum From {
    /// A file of Traefik's own.
    File,
    /// The flags, or else the environment, of a container that runs Traefik.
    Container,
    /// A compose service's labels, which tell Traefik how to reach it.
    Labels,
    /// An object of one of Traefik's own kinds.
    Object,
}

/// One place that gives Traefik settings.
#[derive(Debug, Clone)]
pub struct Source {
    pub from: From,
    pub file: String,
    pub line: usize,
    pub layer: Layer,
    /// How a report names it.
    pub name: String,
    pub settings: Vec<Setting>,
    /// Why what is written here may not be what Traefik runs with.
    pub doubts: Vec<Doubt>,
    /// The image of a container.
    pub image: Option<String>,
}

/// What Traefik reads once, when it starts, by the first part of its path: the rest are routes and what they use.
const AT_START: [&str; 16] = [
    "accesslog",
    "api",
    "certificatesresolvers",
    "core",
    "entrypoints",
    "experimental",
    "global",
    "hostresolver",
    "log",
    "metrics",
    "ocsp",
    "ping",
    "providers",
    "serverstransport",
    "tcpserverstransport",
    "tracing",
];

impl Source {
    /// Whether it holds what Traefik starts with, and not only routes and what they use.
    pub fn starts_traefik(&self) -> bool {
        match self.from {
            From::Container => true,
            From::File => self
                .settings
                .iter()
                .any(|s| AT_START.iter().any(|top| s.starts(&[top]))),
            From::Labels | From::Object => false,
        }
    }

    /// The setting of this path that counts: of two written, the last.
    pub fn last(&self, path: &[&str]) -> Option<&Setting> {
        self.settings.iter().rev().find(|s| s.is(path))
    }

    pub fn under<'a>(&'a self, path: &'a [&'a str]) -> impl Iterator<Item = &'a Setting> {
        self.settings.iter().filter(move |s| s.starts(path))
    }

    pub fn has(&self, path: &[&str]) -> bool {
        self.under(path).next().is_some()
    }

    /// The items of a list, however it is written: a file's items, words with commas between (a flag's or a label's), or
    /// `name[0]`. `None` for one the file does not hold.
    pub fn list(&self, path: &[&str]) -> Vec<(Option<String>, usize)> {
        let (last, before) = path.split_last().expect("a path has a last part");
        let mut out = Vec::new();
        for setting in self.under(before) {
            let after = &setting.path[before.len()..];
            let named = after.first().is_some_and(|name| {
                name.split('[')
                    .next()
                    .is_some_and(|name| name.eq_ignore_ascii_case(last))
            });
            if !named || after.len() > 2 || (after.len() == 2 && !after[1].starts_with('[')) {
                continue;
            }
            match &setting.value {
                None => out.push((None, setting.line)),
                Some(value) => out.extend(
                    value
                        .split(',')
                        .map(str::trim)
                        .filter(|item| !item.is_empty())
                        .map(|item| (Some(item.to_owned()), setting.line)),
                ),
            }
        }
        out
    }

    /// The names the person chose at the end of this path (`http`, `routers`), each once.
    pub fn names<'a>(&'a self, path: &[&str]) -> Vec<&'a str> {
        let mut out: Vec<&str> = Vec::new();
        for setting in self.settings.iter().filter(|s| s.starts(path)) {
            if let Some(name) = setting.path.get(path.len())
                && !out.iter().any(|own| own.eq_ignore_ascii_case(name))
            {
                out.push(name);
            }
        }
        out
    }

    /// The compose service that labels, or the settings of a container, are written on.
    pub fn service(&self) -> Option<&str> {
        (self.layer == Layer::Compose)
            .then(|| self.name.split('`').nth(1))
            .flatten()
    }
}

// ---- Traefik's own files ----------------------------------------------------------------------------------------

/// Whether a file is Traefik's: its settings (`traefik.yml`), or the routes it is told to read, which can have any name.
pub fn is_one(relative: &str, text: &str) -> bool {
    let name = relative.rsplit('/').next().unwrap_or(relative);
    let toml = name.ends_with(".toml");
    if !toml && !name.ends_with(".yml") && !name.ends_with(".yaml") {
        return false;
    }
    let mut in_a_table = false;
    let tops: Vec<&str> = text
        .lines()
        .filter_map(|line| {
            if !toml {
                return line.split_once(':').map(|(key, _)| key);
            }
            let line = line.trim();
            if line.starts_with('[') {
                in_a_table = true;
                return line.trim_start_matches('[').split([']', '.']).next();
            }
            (!in_a_table)
                .then(|| line.split(['.', '=']).next())
                .flatten()
        })
        .map(str::trim)
        .collect();
    let top = |key: &str| tops.iter().any(|top| top.eq_ignore_ascii_case(key));
    let lower = text.to_ascii_lowercase();
    let holds = |key: &str| {
        lower.lines().any(|line| {
            let line = line.trim();
            line.strip_prefix(key).is_some_and(|r| r.starts_with(':'))
                || line.contains(&format!(".{key}."))
                || line.contains(&format!(".{key}]"))
        })
    };
    let routes = ["http", "tcp", "udp"].iter().any(|kind| top(kind))
        && (["routers", "middlewares", "serverstransports"]
            .iter()
            .any(|key| holds(key))
            || lower.contains("forwardauth")
            || lower.contains("loadbalancer"));
    let named = name.to_ascii_lowercase().starts_with("traefik")
        || relative
            .split('/')
            .any(|part| part.eq_ignore_ascii_case("traefik"));
    // `entryPoints` is a word of Traefik's own, and `VersionTLS12` is how it writes a version of TLS.
    routes
        || top("entryPoints")
        || (top("tls") && lower.contains("options") && text.contains("VersionTLS"))
        || (named
            && [
                "providers",
                "certificatesResolvers",
                "api",
                "http",
                "tcp",
                "tls",
                "serversTransport",
            ]
            .iter()
            .any(|key| top(key)))
}

/// Reads one of Traefik's own files.
pub fn read(folder: &mut Folder, relative: &str, text: &str) {
    let settings = if relative.ends_with(".toml") {
        of_toml(text)
    } else {
        of_yaml(text)
    };
    match settings {
        Ok(settings) => {
            folder.read.push((Layer::Traefik, relative.to_owned()));
            folder.traefik.push(Source {
                from: From::File,
                file: relative.to_owned(),
                line: settings.first().map_or(1, |s| s.line),
                layer: Layer::Traefik,
                name: format!("the Traefik configuration in {relative}"),
                doubts: template(relative, text, &settings).into_iter().collect(),
                settings,
                image: None,
            });
        }
        Err(why) if text.contains("{{") => folder.unread(
            relative,
            format!("it is a template that is no file of settings until it is filled in ({why})"),
        ),
        Err(why) => folder.unread(relative, why),
    }
}

/// Traefik fills in a file of routes as a Go template, and other tools fill in any file: what one leaves in or out is
/// not known here.
fn template(file: &str, text: &str, settings: &[Setting]) -> Option<Doubt> {
    let decides = text.match_indices("{{").any(|(at, open)| {
        let action = text[at + open.len()..].trim_start_matches(['-', ' ', '\t']);
        let word: String = action
            .chars()
            .take_while(char::is_ascii_alphabetic)
            .collect();
        matches!(
            word.as_str(),
            "if" | "else" | "range" | "with" | "define" | "block" | "template" | "end"
        )
    });
    if decides || text.contains("{%") {
        return Some(Doubt::Replaced(format!(
            "{file} is a template, and what is filled in decides which of its settings are there"
        )));
    }
    let open = text.contains("{{") || settings.iter().any(|s| s.value.is_none());
    open.then(|| {
        Doubt::Open(format!(
            "a part of {file} is decided when it is filled in, or stands for something written elsewhere"
        ))
    })
}

/// How a password's hash starts, each with more `$` after it.
const HASHES: [&str; 7] = ["2a$", "2b$", "2y$", "apr1$", "1$", "5$", "6$"];

/// A value, unless a variable or a template decides it. Traefik fills in no variable in its own files, so a `$` there is
/// one only where another tool could: before a name, and not in a password's hash, at the end of a pattern, or before a
/// number, which stands for a part of one.
fn settled(value: &str) -> Option<String> {
    let mut plain = String::with_capacity(value.len());
    let mut rest = value;
    while let Some((before, after)) = rest.split_once('$') {
        plain.push_str(before);
        if HASHES.iter().any(|hash| after.starts_with(hash)) {
            let end = after.find([',', ' ', '\n']).unwrap_or(after.len());
            rest = &after[end..];
            continue;
        }
        let name = after.strip_prefix('{').unwrap_or(after);
        if name.starts_with(|c: char| c == '_' || c.is_alphabetic()) {
            return None;
        }
        rest = after;
    }
    plain.push_str(rest);
    (!filled_in(&plain) && !value.contains("{{")).then(|| value.to_owned())
}

fn of_yaml(text: &str) -> Result<Vec<Setting>, String> {
    let document = sv_yaml::parse_marking_aliases(text)?;
    let mut out = Vec::new();
    from_yaml(&document, text, &mut Vec::new(), &mut out);
    Ok(out)
}

fn from_yaml(value: &Value, text: &str, path: &mut Vec<String>, out: &mut Vec<Setting>) {
    match value {
        Value::Map(pairs) if !pairs.is_empty() => {
            for (key, value) in pairs {
                path.push(key.clone());
                from_yaml(value, text, path, out);
                path.pop();
            }
        }
        Value::Seq(items) if !items.is_empty() => {
            for (at, value) in items.iter().enumerate() {
                path.push(format!("[{at}]"));
                from_yaml(value, text, path, out);
                path.pop();
            }
        }
        // As if it were not written: Traefik passes over a name with nothing after it.
        Value::Null => {}
        _ => {
            let (value, line) = match value {
                Value::Scalar(value, line) => (settled(value), *line),
                Value::Unread(line) => (None, *line),
                // `{}` or `[]`, which has no line of its own.
                _ => {
                    let after = out.last().map_or(1, |s| s.line);
                    let key = path.last().map_or("", String::as_str);
                    (Some(String::new()), line_of(text, key, after))
                }
            };
            out.push(Setting {
                path: path.clone(),
                value,
                line,
            });
        }
    }
}

/// The first line at or after `from` that holds `key:`, or `from` when none does.
fn line_of(text: &str, key: &str, from: usize) -> usize {
    text.lines()
        .enumerate()
        .skip(from.saturating_sub(1))
        .find(|(_, line)| {
            line.split_once(key).is_some_and(|(_, after)| {
                after
                    .trim_start_matches(['"', '\'', ' '])
                    .starts_with([':', '{', '['])
            })
        })
        .map_or(from, |(at, _)| at + 1)
}

fn of_toml(text: &str) -> Result<Vec<Setting>, String> {
    let table = DeTable::parse(text).map_err(|e| format!("it is not TOML: {}", e.message()))?;
    let mut out = Vec::new();
    from_table(table.get_ref(), text, &mut Vec::new(), &mut out);
    out.sort_by_key(|setting| setting.line);
    Ok(out)
}

fn line_at(text: &str, byte: usize) -> usize {
    text.as_bytes()[..byte.min(text.len())]
        .iter()
        .filter(|b| **b == b'\n')
        .count()
        + 1
}

fn from_table(table: &DeTable, text: &str, path: &mut Vec<String>, out: &mut Vec<Setting>) {
    for (key, value) in table {
        path.push(key.get_ref().to_string());
        from_toml(value, key.span().start, text, path, out);
        path.pop();
    }
}

fn from_toml(
    value: &Spanned<DeValue>,
    at: usize,
    text: &str,
    path: &mut Vec<String>,
    out: &mut Vec<Setting>,
) {
    let written = match value.get_ref() {
        DeValue::Table(table) if !table.is_empty() => return from_table(table, text, path, out),
        DeValue::Array(items) if !items.is_empty() => {
            for (index, item) in items.iter().enumerate() {
                path.push(format!("[{index}]"));
                from_toml(item, item.span().start, text, path, out);
                path.pop();
            }
            return;
        }
        DeValue::Table(_) | DeValue::Array(_) => String::new(),
        DeValue::String(value) => value.to_string(),
        DeValue::Integer(value) => value.as_str().to_owned(),
        DeValue::Float(value) => value.as_str().to_owned(),
        DeValue::Boolean(value) => value.to_string(),
        DeValue::Datetime(value) => value.to_string(),
    };
    out.push(Setting {
        path: path.clone(),
        value: settled(&written),
        line: line_at(text, at),
    });
}

// ---- A container that runs Traefik ------------------------------------------------------------------------------

/// Whether an image is Traefik's, by its name: Docker's `traefik`, and any copy of it another registry holds.
pub fn is_image(name: &str) -> bool {
    Image::parse(name).repository.rsplit('/').next() == Some("traefik")
}

/// What a container's file says of how it is started.
struct Container<'a> {
    file: &'a str,
    line: usize,
    layer: Layer,
    name: String,
    image: Option<String>,
    /// What replaces the image's own program, and what it is given: compose's `entrypoint` and `command`, Kubernetes'
    /// `command` and `args`.
    program: Option<&'a Value>,
    given: Option<&'a Value>,
    env: Vec<Setting>,
    /// The place more variables come from.
    env_elsewhere: Option<&'a str>,
    /// Where in the container something is mounted, and its working folder.
    mounted: Vec<String>,
    working: Option<&'a str>,
}

/// The words of a command, each with its line: a list's items, or a text split as a shell splits it.
fn words(value: Option<&Value>) -> Result<Vec<(String, usize)>, String> {
    let unread = || "its command is written in a way cv does not read".to_owned();
    match value {
        None | Some(Value::Null) => Ok(Vec::new()),
        Some(Value::Seq(items)) => items
            .iter()
            .map(|item| match item {
                Value::Scalar(word, line) => Ok((word.clone(), *line)),
                _ => Err(unread()),
            })
            .collect(),
        Some(Value::Scalar(text, line)) if !text.contains('\\') => Ok(dockerfile::words(text)
            .iter()
            .map(|word| (dockerfile::unquote(word), *line))
            .collect()),
        Some(_) => Err(unread()),
    }
}

/// The settings a list of flags gives, as Traefik reads them, and why there may be more.
fn flags(words: &[(String, usize)]) -> (Vec<Setting>, Option<String>) {
    let mut out = Vec::new();
    let mut words = words.iter().peekable();
    while let Some((word, line)) = words.next() {
        let bare = word.strip_prefix("--").or_else(|| word.strip_prefix('-'));
        let Some(bare) = bare.filter(|bare| !bare.is_empty()) else {
            return (out, Some(format!("`{word}` on line {line} is not a flag")));
        };
        let (name, value) = match bare.split_once('=') {
            Some((name, value)) => (name, value.to_owned()),
            // A flag that is on or off takes no word after it, and any other takes the next.
            None => match words.next_if(|(next, _)| !next.starts_with('-') && !on_or_off(bare)) {
                Some((next, _)) => (bare, next.clone()),
                None => (bare, "true".to_owned()),
            },
        };
        if filled_in(name) {
            return (
                out,
                Some(format!("a variable stands for a flag on line {line}")),
            );
        }
        out.push(Setting {
            path: name.split('.').map(str::to_owned).collect(),
            value: (!filled_in(&value)).then_some(value),
            line: *line,
        });
    }
    (out, None)
}

/// Whether a flag the rules read takes no word after it.
fn on_or_off(name: &str) -> bool {
    let last = name.rsplit('.').next().unwrap_or(name);
    ["api", "insecure", "insecureSkipVerify", "dashboard", "tls"]
        .iter()
        .any(|own| last.eq_ignore_ascii_case(own))
}

/// Whether something mounted here can hold the settings file Traefik looks for by itself: `traefik.toml`, `.yaml`, or
/// `.yml` in `/etc/traefik`, its user's `.config`, or the folder it starts in.
fn may_hold_settings(target: &str, working: Option<&str>) -> bool {
    let target = target.trim_end_matches('/');
    let last = target.rsplit('/').next().unwrap_or(target);
    matches!(
        target,
        "" | "/etc" | "/etc/traefik" | "/root" | "/root/.config" | "/root/.config/traefik"
    ) || matches!(last, "traefik.toml" | "traefik.yaml" | "traefik.yml")
        || working.is_some_and(|working| working.trim_end_matches('/') == target)
        || filled_in(target)
}

/// What a container gives Traefik, if it runs Traefik and gives it anything.
fn of_container(container: Container) -> Option<Source> {
    let mut doubts = Vec::new();
    let mut doubt = |why: String| doubts.push(Doubt::Replaced(why));
    let program = words(container.program);
    let given = words(container.given);
    let mut all: Vec<(String, usize)> = Vec::new();
    for part in [&program, &given] {
        match part {
            Ok(words) => all.extend(words.iter().cloned()),
            Err(why) => doubt(why.clone()),
        }
    }
    let own = container.image.as_deref().is_some_and(is_image);
    // The image's own program puts `traefik` before what it is given when that is a flag.
    let first = all.first().map(|(word, _)| word.as_str()).unwrap_or("");
    if first.rsplit('/').next() == Some("traefik") {
        all.remove(0);
    } else if !(first.is_empty() || first.starts_with('-') || filled_in(first)) {
        doubt(format!(
            "`{first}` starts it, and can start Traefik with other settings"
        ));
        all.retain(|(word, _)| word.starts_with('-'));
    }
    let (mut settings, more) = flags(&all);
    let says_traefik = settings.iter().any(|s| {
        ["entrypoints", "providers", "certificatesresolvers"]
            .iter()
            .any(|top| s.starts(&[top, "*"]))
            || s.is(&["api", "insecure"])
    });
    let by_env = container
        .env
        .iter()
        .any(|s| s.starts(&["entrypoints"]) || s.starts(&["providers"]) || s.starts(&["api"]));
    if !own && !says_traefik && !by_env {
        return None;
    }
    if container.image.is_none() {
        doubt(
            "its image is built, and can hold a settings file, which Traefik then reads alone"
                .to_owned(),
        );
    }
    if settings.iter().any(|s| s.is(&["configFile"])) {
        doubt("`--configfile` names a settings file, and Traefik reads that one alone".to_owned());
    }
    if let Some(at) = container
        .mounted
        .iter()
        .find(|target| may_hold_settings(target, container.working))
    {
        doubt(format!(
            "what is mounted at `{at}` can hold a settings file, which Traefik then reads alone"
        ));
    }
    if let Some(why) = more {
        doubts.push(Doubt::Open(why));
    }
    if all.is_empty() {
        settings = container.env;
        if let Some(place) = container.env_elsewhere {
            doubts.push(Doubt::Open(format!(
                "`{place}` can give it more of Traefik's settings"
            )));
        }
    }
    (!settings.is_empty()).then_some(Source {
        from: From::Container,
        file: container.file.to_owned(),
        line: container.line,
        layer: container.layer,
        name: container.name,
        settings,
        doubts,
        image: container.image,
    })
}

/// A variable that gives Traefik a setting: `TRAEFIK_API_INSECURE` is `api.insecure`.
fn of_variable(name: &str, value: Option<&str>, line: usize) -> Option<Setting> {
    let lower = name.to_ascii_lowercase();
    Some(Setting {
        path: lower
            .strip_prefix("traefik_")?
            .split('_')
            .map(str::to_owned)
            .collect(),
        value: value.filter(|v| !filled_in(v)).map(str::to_owned),
        line,
    })
}

/// The Traefiks a compose file runs, and what its services' labels tell one.
pub fn of_compose(relative: &str, text: &str) -> Vec<Source> {
    let mut out = Vec::new();
    // Reading the file a second time is worth it only where a word of Traefik's is in it.
    let lower = text.to_ascii_lowercase();
    if ![
        "traefik",
        "entrypoints.",
        "providers.",
        "certificatesresolvers.",
        "api.insecure",
    ]
    .iter()
    .any(|word| lower.contains(word))
    {
        return out;
    }
    let Ok(document) = sv_yaml::parse_marking_aliases(text) else {
        return out;
    };
    let Some(Value::Map(services)) = document.get("services") else {
        return out;
    };
    for (name, service) in services {
        let labelled = |settings: Vec<Setting>, more: Option<String>| Source {
            from: From::Labels,
            file: relative.to_owned(),
            line: settings
                .first()
                .map_or(service.line().unwrap_or(1), |s| s.line),
            layer: Layer::Compose,
            name: format!("the labels of compose service `{name}` in {relative}"),
            settings,
            doubts: more.map(Doubt::Open).into_iter().collect(),
            image: None,
        };
        // One with an alias in it is named among what was read in part.
        if service.has_unread() {
            out.push(labelled(
                Vec::new(),
                Some(format!(
                    "compose service `{name}` in {relative} is written with an alias, which can stand for labels"
                )),
            ));
            continue;
        }
        let text = |key: &str| service.get(key).and_then(Value::text);
        let line = service.line().unwrap_or(1);
        let elsewhere = service
            .get("env_file")
            .map(|_| "env_file")
            .or_else(|| service.get("extends").map(|_| "extends"));
        out.extend(of_container(Container {
            file: relative,
            line,
            layer: Layer::Compose,
            name: format!("Traefik in compose service `{name}` in {relative}"),
            image: service
                .get("build")
                .is_none()
                .then(|| text("image").unwrap_or_default().to_owned()),
            program: service.get("entrypoint"),
            given: service.get("command"),
            env: pairs(service.get("environment"))
                .iter()
                .filter_map(|(name, value, line)| of_variable(name, value.as_deref(), *line))
                .collect(),
            env_elsewhere: elsewhere,
            mounted: crate::compose::mounted(service),
            working: text("working_dir"),
        }));
        let settings = labels(service);
        let more = ["label_file", "extends"]
            .iter()
            .find(|key| service.get(key).is_some())
            .map(|key| {
                format!("`{key}` can give compose service `{name}` in {relative} more labels")
            });
        if !settings.is_empty() || more.is_some() {
            out.push(labelled(settings, more));
        }
    }
    out
}

/// `name: value` pairs, or a list of `name=value`.
fn pairs(value: Option<&Value>) -> Vec<(String, Option<String>, usize)> {
    match value {
        Some(Value::Map(pairs)) => pairs
            .iter()
            .map(|(name, value)| {
                let text = value.text().map(str::to_owned);
                (name.clone(), text, value.line().unwrap_or(1))
            })
            .collect(),
        Some(Value::Seq(items)) => items
            .iter()
            .filter_map(|item| match item {
                Value::Scalar(text, line) => Some(match text.split_once('=') {
                    Some((name, value)) => (name.to_owned(), Some(value.to_owned()), *line),
                    None => (text.clone(), None, *line),
                }),
                _ => None,
            })
            .collect(),
        _ => Vec::new(),
    }
}

/// What a service's labels tell Traefik: that alone, when they tell it to leave the service alone.
fn labels(service: &Value) -> Vec<Setting> {
    let deployed = service.get("deploy").and_then(|d| d.get("labels"));
    let mut settings: Vec<Setting> = [service.get("labels"), deployed]
        .into_iter()
        .flat_map(pairs)
        .filter_map(|(name, value, line)| {
            let mut path = name.split('.').map(str::to_owned);
            path.next().filter(|p| p.eq_ignore_ascii_case("traefik"))?;
            Some(Setting {
                path: path.collect(),
                value: value.filter(|v| !filled_in(v)),
                line,
            })
        })
        .collect();
    let off = |s: &Setting| s.is(&["enable"]) && s.flag() == Some(false);
    if settings.iter().any(off) {
        settings.retain(off);
    }
    settings
}

/// The settings of a compose service or a container that were read here, and so were not read past.
pub fn read_here(sources: &[Source], file: &str, part: &str) -> &'static [&'static str] {
    let of_it = |from: From| {
        sources
            .iter()
            .any(|s| s.from == from && s.file == file && s.name.contains(part))
    };
    match (of_it(From::Container), of_it(From::Labels)) {
        (true, true) => &["entrypoint", "command", "args", "labels"],
        (true, false) => &["entrypoint", "command", "args"],
        (false, true) => &["labels"],
        (false, false) => &[],
    }
}

// ---- Kubernetes -------------------------------------------------------------------------------------------------

/// The Traefiks a manifest runs, and its objects of Traefik's own kinds.
pub fn of_manifest(relative: &str, layer: Layer, documents: &[Value]) -> Vec<Source> {
    let mut out = Vec::new();
    for workload in kubernetes::workloads(documents) {
        for written in workload.containers().into_iter().filter(|w| !w.helper) {
            let value = written.value;
            if value.has_unread() {
                continue;
            }
            let mounts = match value.get("volumeMounts") {
                Some(Value::Seq(mounts)) => mounts.as_slice(),
                _ => &[],
            };
            out.extend(of_container(Container {
                file: relative,
                line: value.line().unwrap_or(1),
                layer,
                name: format!("Traefik in {} in {relative}", written.name),
                image: Some(
                    value
                        .get("image")
                        .and_then(Value::text)
                        .unwrap_or_default()
                        .to_owned(),
                ),
                program: value.get("command"),
                given: value.get("args"),
                env: variables(value.get("env")),
                env_elsewhere: value.get("envFrom").map(|_| "envFrom"),
                mounted: mounts
                    .iter()
                    .filter_map(|m| m.get("mountPath").and_then(Value::text))
                    .map(str::to_owned)
                    .collect(),
                working: value.get("workingDir").and_then(Value::text),
            }));
        }
    }
    out.extend(
        documents
            .iter()
            .filter_map(|document| of_object(relative, layer, document)),
    );
    out
}

fn variables(env: Option<&Value>) -> Vec<Setting> {
    let Some(Value::Seq(items)) = env else {
        return Vec::new();
    };
    items
        .iter()
        .filter_map(|item| {
            let line = item.line().unwrap_or(1);
            of_variable(item.get("name")?.text()?, item.get("value")?.text(), line)
        })
        .collect()
}

/// An object of one of Traefik's own kinds that a rule speaks of, as the settings the same thing has in a file. Its names
/// count to the letter, since Kubernetes drops one it does not know.
fn of_object(relative: &str, layer: Layer, document: &Value) -> Option<Source> {
    let group = document.get("apiVersion")?.text()?.split('/').next()?;
    if !matches!(group, "traefik.io" | "traefik.containo.us") {
        return None;
    }
    let kind = document.get("kind")?.text()?;
    let name = document
        .get("metadata")
        .and_then(|m| m.get("name"))
        .and_then(Value::text)
        .unwrap_or("unnamed");
    let spec = document.get("spec");
    let within = |path: &[&str]| path.iter().try_fold(spec?, |at, key| at.get(key));
    let line = document.line().unwrap_or(1);
    // What a route names is not read: that there is one is.
    if kind == "IngressRoute" {
        return Some(Source {
            from: From::Object,
            file: relative.to_owned(),
            line,
            layer,
            name: format!("{kind} `{name}` in {relative}"),
            settings: vec![Setting {
                path: ["http", "routers", name].map(str::to_owned).to_vec(),
                value: Some(String::new()),
                line,
            }],
            doubts: Vec::new(),
            image: None,
        });
    }
    let (place, value): (&[&str], Option<&Value>) = match kind {
        "ServersTransport" => (
            &["http", "serversTransports", name, "insecureSkipVerify"],
            within(&["insecureSkipVerify"]),
        ),
        "ServersTransportTCP" => (
            &[
                "tcp",
                "serversTransports",
                name,
                "tls",
                "insecureSkipVerify",
            ],
            within(&["tls", "insecureSkipVerify"]),
        ),
        "Middleware" => (
            &[
                "http",
                "middlewares",
                name,
                "forwardAuth",
                "tls",
                "insecureSkipVerify",
            ],
            within(&["forwardAuth", "tls", "insecureSkipVerify"]),
        ),
        "TLSOption" => (
            &["tls", "options", name, "minVersion"],
            within(&["minVersion"]),
        ),
        _ => return None,
    };
    let mut path: Vec<String> = place.iter().map(|p| (*p).to_owned()).collect();
    let setting = match value {
        Some(value) if !matches!(value, Value::Null) => Setting {
            path,
            value: value.text().and_then(settled),
            line: value.line().unwrap_or(line),
        },
        // One with no lowest version of its own is still an option that sites can use.
        _ if kind == "TLSOption" => {
            path.pop();
            Setting {
                path,
                value: Some(String::new()),
                line,
            }
        }
        _ => return None,
    };
    let spiffe = within(&["spiffe"]).is_some();
    Some(Source {
        from: From::Object,
        file: relative.to_owned(),
        line,
        layer,
        name: format!("{kind} `{name}` in {relative}"),
        settings: vec![setting],
        doubts: spiffe
            .then(|| {
                Doubt::Replaced("its `spiffe` checks the server in a way of its own".to_owned())
            })
            .into_iter()
            .collect(),
        image: None,
    })
}
