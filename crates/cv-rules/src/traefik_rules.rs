//! The rules for Traefik (backlog 1051), over the settings [`crate::traefik`] reads:
//!
//! - [`TRAEFIK_API_OPEN`]: its dashboard and API answer anyone who reaches their port, with no sign-in.
//! - [`TRAEFIK_CERTIFICATE_UNCHECKED`]: it does not check whose certificate it is shown by a server it sends to.
//! - [`TRAEFIK_TLS_VERSIONS`]: it accepts TLS older than 1.2.
//!
//! What Traefik does with none written changed with its version, so a default is only spoken of for a version the
//! table of defaults has read, and only where nothing the folder lacks could have set it.

use crate::defaults::{Table, Version, major_minor};
use crate::outcome::{Assessed, Outcome, Place, Rule};
use crate::terraform_source::doubted;
use crate::traefik::{From, Setting, Source, is_image};
use crate::unit::{Image, Layer};
use crate::{Folder, terraform_source::Doubt};
use sv_core::Severity;

pub const TRAEFIK_API_OPEN: Rule = Rule {
    id: "cv.traefik-api-open",
    setting: "api.insecure",
    // V13.4.5: monitoring endpoints are not exposed unless explicitly intended. Traefik's dashboard and API are what
    // it is watched with.
    requirement_ids: &["V13.4.5"],
    cwe: &["CWE-306"],
    severity: Severity::Medium,
    title: "Traefik's dashboard and API answer anyone, with no sign-in",
    impact: "`api.insecure` puts Traefik's dashboard and API on a port of their own (8080 unless set) and asks nobody \
             who they are. Whoever reaches that port, another container among them, can read every route, every \
             server behind it, and the settings of each middleware, the password hashes of a `basicAuth` one \
             included.",
    fix: "Remove `api.insecure`. To keep the dashboard, give it a router of its own to the service `api@internal`, \
          with a middleware that asks for a sign-in.",
    scope: "Whether the dashboard and API are open to anyone, for",
};

pub const TRAEFIK_CERTIFICATE_UNCHECKED: Rule = Rule {
    id: "cv.traefik-certificate-unchecked",
    setting: "insecureSkipVerify",
    // V12.3.2: TLS clients validate certificates received before communicating with a TLS server. Traefik is the client
    // of each server it sends a request to.
    requirement_ids: &["V12.3.2"],
    cwe: &["CWE-295"],
    severity: Severity::Medium,
    title: "Traefik does not check the certificate of a server it sends requests to",
    impact: "The connection is encrypted, but to whoever answers: someone on the network between Traefik and the \
             server can answer in the server's place, and read or change every request and sign-in that passes.",
    fix: "Remove `insecureSkipVerify`. For a server with a certificate of your own making, name the authority that \
          signed it in `rootCAs` (`ca` for `forwardAuth`), and the name the certificate is for in `serverName`.",
    scope: "Whether certificates are checked by",
};

pub const TRAEFIK_TLS_VERSIONS: Rule = Rule {
    id: "cv.traefik-tls-versions",
    setting: "minVersion",
    // V12.1.1: only the latest recommended versions of TLS are enabled, such as TLS 1.2 and TLS 1.3.
    requirement_ids: &["V12.1.1"],
    cwe: &["CWE-326"],
    severity: Severity::Medium,
    title: "Traefik accepts TLS versions older than 1.2",
    impact: "A browser or client that offers TLS 1.0 or 1.1, whose weaknesses are published, is served over it, and \
             someone on the network path can try them.",
    fix: "Set `minVersion: VersionTLS12` in each of Traefik's `tls.options`, the one named `default` among them, \
          which every site that names no other uses.",
    scope: "The TLS versions accepted with",
};

pub(crate) fn unknown(why: impl Into<String>) -> Outcome {
    Outcome::Unknown { why: why.into() }
}

pub(crate) fn at(source: &Source, line: usize) -> Place {
    Place {
        file: source.file.clone(),
        line,
        layer: source.layer,
    }
}

pub(crate) fn assessed(
    rule: &'static Rule,
    source: &Source,
    line: usize,
    unit: String,
    outcome: Outcome,
) -> Assessed {
    Assessed {
        rule_id: rule.id,
        setting: rule.setting,
        unit,
        unit_at: at(source, line),
        outcome: doubted(&source.doubts, rule, outcome),
        reported_by: None,
    }
}

// ---- The version ------------------------------------------------------------------------------------------------

/// The version a Traefik image names: a release (`v3.1`, `2.11.4`), or a major alone (`v3`), whose release moves.
fn version_of(image: &str) -> Option<Version> {
    let tag = Image::parse(image).tag?;
    let numbers: String = tag
        .trim_start_matches('v')
        .chars()
        .take_while(|c| c.is_ascii_digit() || *c == '.')
        .collect();
    let numbers = numbers.trim_end_matches('.');
    let (major, minor) = major_minor(numbers)?;
    Some(if numbers.contains('.') {
        Version::Releases((major, minor), (major, minor + 1))
    } else {
        Version::Major(major)
    })
}

/// The version that reads these settings: a container's own, or the one every Traefik image of the folder names.
fn version(folder: &Folder, source: &Source) -> Result<Version, String> {
    if source.layer == Layer::Systemd {
        return Err(
            "a systemd service does not say which version of Traefik is installed".to_owned(),
        );
    }
    if let Some(image) = &source.image {
        return version_of(image)
            .ok_or_else(|| format!("the image `{image}` names no version of Traefik"));
    }
    let images: Vec<&str> = folder
        .dockerfiles
        .iter()
        .flat_map(|d| d.stages.iter().map(|s| s.from.as_str()))
        .chain(folder.units.iter().filter_map(|u| u.image.as_deref()))
        .filter(|image| is_image(image))
        .collect();
    let mut found = None;
    for image in images {
        let one = version_of(image)
            .ok_or_else(|| format!("the image `{image}` names no version of Traefik"))?;
        if found.is_some_and(|other| other != one) {
            return Err("the folder's images name more than one version of Traefik".to_owned());
        }
        found = Some(one);
    }
    found.ok_or_else(|| "no image in this folder names the version of Traefik".to_owned())
}

/// What Traefik does with the setting left out, by the first of these defaults that holds for its version.
fn left_out(table: &Table, ids: &[&str], version: Result<Version, String>) -> Outcome {
    let version = match version {
        Ok(version) => version,
        Err(why) => {
            return unknown(format!(
                "it is not set, and {why}, by which the default differs"
            ));
        }
    };
    match ids.iter().find_map(|id| table.holding(id, version)) {
        Some(default) if default.safe => Outcome::MissingDefaultSafe {
            defaults: vec![default.clone()],
        },
        Some(default) => Outcome::MissingDefaultUnsafe {
            defaults: vec![default.clone()],
        },
        None => unknown(
            "it is not set, and the table of defaults has not read Traefik's for the version its image names",
        ),
    }
}

// ---- The dashboard ----------------------------------------------------------------------------------------------

pub fn api_open(folder: &Folder, table: &Table) -> Vec<Assessed> {
    let rule = &TRAEFIK_API_OPEN;
    folder
        .traefik
        .iter()
        .filter(|source| source.starts_traefik())
        .map(|source| {
            let written = source.last(&["api", "insecure"]);
            let outcome = match written {
                Some(setting) => api_written(source, setting),
                None => off_since_two(folder, table, source, "traefik.api_insecure"),
            };
            let line = written.map_or(source.line, |s| s.line);
            assessed(rule, source, line, source.name.clone(), outcome)
        })
        .collect()
}

fn api_written(source: &Source, setting: &Setting) -> Outcome {
    let place = at(source, setting.line);
    let off = source.last(&["api"]).filter(|s| s.flag() == Some(false));
    match setting.flag() {
        None => unknown(format!(
            "{} line {} sets it to something cv cannot read as on or off",
            place.file, place.line
        )),
        Some(false) => Outcome::SetSafe {
            value: "false".to_owned(),
            at: place,
        },
        Some(true) if off.is_some() => Outcome::SetSafe {
            value: "true, with `api` itself off".to_owned(),
            at: place,
        },
        Some(true) => match source.last(&["entryPoints", "traefik", "address"]) {
            Some(address) if only_itself(address) => unknown(format!(
                "it is on, at an address only the machine or container Traefik runs in can reach ({} line {}), and cv \
                 does not say who else is let in there",
                place.file, address.line
            )),
            _ => Outcome::SetUnsafe {
                value: "true".to_owned(),
                at: place,
            },
        },
    }
}

/// Whether an entry point listens on the loopback address alone.
pub(crate) fn only_itself(address: &Setting) -> bool {
    address.value.as_deref().is_some_and(|value| {
        value.starts_with("127.") || value.starts_with("localhost:") || value.starts_with("[::1]")
    })
}

/// What Traefik 2 and later leave off, and Traefik 1 did not (its `[api]` alone opened the dashboard, and it believed
/// anyone's `X-Forwarded-For`): with nothing set, a version is needed, or `providers`, which Traefik 1 did not have.
pub(crate) fn off_since_two(
    folder: &Folder,
    table: &Table,
    source: &Source,
    id: &'static str,
) -> Outcome {
    match table.get(id) {
        Some(default) if source.has(&["providers"]) => Outcome::MissingDefaultSafe {
            defaults: vec![default.clone()],
        },
        _ => left_out(table, &[id], version(folder, source)),
    }
}

// ---- The certificates of the servers behind it ------------------------------------------------------------------

/// Where Traefik has the setting: how it reaches the servers behind it, and what else it connects to itself. A plugin's
/// settings are its own.
pub(crate) fn of_a_connection(source: &Source, setting: &Setting) -> bool {
    let ends = setting
        .path
        .last()
        .is_some_and(|last| last.eq_ignore_ascii_case("insecureSkipVerify"));
    let plugin = setting
        .path
        .iter()
        .any(|part| part.eq_ignore_ascii_case("plugin"));
    ends && !plugin
        && match source.from {
            From::Object => true,
            // Labels say nothing of how servers are reached in general: Traefik passes over what they say of it.
            From::Labels => ["http", "tcp"].iter().any(|kind| {
                setting.is(&[
                    kind,
                    "middlewares",
                    "*",
                    "forwardAuth",
                    "tls",
                    "insecureSkipVerify",
                ])
            }),
            // Routes and what they use are never given by flags or the environment.
            From::Container => setting
                .path
                .first()
                .is_none_or(|first| !first.eq_ignore_ascii_case("http")),
            From::File => true,
        }
}

pub fn certificate_unchecked(folder: &Folder) -> Vec<Assessed> {
    let rule = &TRAEFIK_CERTIFICATE_UNCHECKED;
    let mut out = Vec::new();
    for source in &folder.traefik {
        for setting in &source.settings {
            if !of_a_connection(source, setting) {
                continue;
            }
            let holder = setting.path.split_last();
            let holder = holder.map(|(_, above)| above).unwrap_or_default();
            let spiffe: Vec<&str> = holder
                .iter()
                .map(String::as_str)
                .chain(["spiffe"])
                .collect();
            let place = at(source, setting.line);
            let outcome = match setting.flag() {
                _ if source.has(&spiffe) => unknown(format!(
                    "`{}` also sets `spiffe`, which checks the server in a way of its own",
                    holder.join(".")
                )),
                Some(true) => Outcome::SetUnsafe {
                    value: "true".to_owned(),
                    at: place,
                },
                Some(false) => Outcome::SetSafe {
                    value: "false".to_owned(),
                    at: place,
                },
                None => unknown(format!(
                    "{} line {} sets it to something cv cannot read as on or off",
                    place.file, place.line
                )),
            };
            let unit = if source.from == From::Object || holder.is_empty() {
                source.name.clone()
            } else {
                format!("`{}` in {}", holder.join("."), source.name)
            };
            out.push(assessed(rule, source, setting.line, unit, outcome));
        }
    }
    out
}

// ---- The versions of TLS ----------------------------------------------------------------------------------------

const OPTIONS: [&str; 3] = ["tls", "options", "*"];

/// The defaults for an option that names no lowest version, and for sites that name no option.
const OPTION_DEFAULTS: [&str; 2] = [
    "traefik.tls_option_min_version",
    "traefik.tls_option_min_version-before-2.11",
];
const SITE_DEFAULTS: [&str; 2] = [
    "traefik.tls_min_version",
    "traefik.tls_min_version-before-2.9",
];

pub fn tls_versions(folder: &Folder, table: &Table) -> Vec<Assessed> {
    let rule = &TRAEFIK_TLS_VERSIONS;
    let mut out = Vec::new();
    for source in &folder.traefik {
        if source.from == From::Labels {
            continue;
        }
        let mut names: Vec<&str> = Vec::new();
        for setting in source.under(&OPTIONS) {
            if let Some(name) = setting.path.get(2)
                && !names.contains(&name.as_str())
            {
                names.push(name);
            }
        }
        for name in names {
            let of_it = ["tls", "options", name];
            let lowest = source.last(&["tls", "options", name, "minVersion"]);
            let line = lowest
                .or_else(|| source.under(&of_it).next())
                .map_or(source.line, |s| s.line);
            let unit = if source.from == From::Object {
                source.name.clone()
            } else {
                format!("the TLS option `{name}` in {}", source.name)
            };
            let outcome = of_option(folder, table, source, lowest);
            out.push(assessed(rule, source, line, unit, outcome));
        }
    }
    out.extend(with_no_option(folder, table));
    out
}

fn of_option(folder: &Folder, table: &Table, source: &Source, lowest: Option<&Setting>) -> Outcome {
    let Some(setting) = lowest else {
        return missing(folder, table, &OPTION_DEFAULTS, version(folder, source));
    };
    let place = at(source, setting.line);
    match setting.value.as_deref() {
        Some(value @ ("VersionTLS10" | "VersionTLS11")) => Outcome::SetUnsafe {
            value: value.to_owned(),
            at: place,
        },
        Some(value @ ("VersionTLS12" | "VersionTLS13")) => Outcome::SetSafe {
            value: value.to_owned(),
            at: place,
        },
        Some(_) => unknown(format!(
            "{} line {} sets it to a word Traefik does not know, and Traefik then goes by its default and says nothing",
            place.file, place.line
        )),
        None => unknown(format!(
            "{} line {} leaves its value to be filled in",
            place.file, place.line
        )),
    }
}

/// What Traefik accepts with no lowest version set.
fn missing(
    folder: &Folder,
    table: &Table,
    ids: &[&str],
    version: Result<Version, String>,
) -> Outcome {
    if folder.units.iter().any(|u| u.env("GODEBUG").is_some()) {
        return unknown(
            "it is not set, and a container here sets `GODEBUG`, which can change the versions a Go program such as \
             Traefik accepts",
        );
    }
    left_out(table, ids, version)
}

/// Whether what a source says has Traefik serve a site over TLS.
fn serves_tls(source: &Source) -> bool {
    let on = |path: &[&str]| source.under(path).any(|s| s.flag() != Some(false));
    match source.from {
        From::Object => false,
        From::Container => {
            on(&["entryPoints", "*", "http", "tls"]) || source.has(&["certificatesResolvers"])
        }
        From::File | From::Labels => {
            on(&["entryPoints", "*", "http", "tls"])
                || on(&["http", "routers", "*", "tls"])
                || on(&["tcp", "routers", "*", "tls"])
                || source.has(&["certificatesResolvers"])
                || source.has(&["tls", "certificates"])
        }
    }
}

/// The sites that name no TLS option, when the folder's files give Traefik none named `default`: for each Traefik that
/// serves one over TLS. Routes and labels do not say which Traefik reads them, so where one of those has a site served
/// over TLS, each may be the one that does.
fn with_no_option(folder: &Folder, table: &Table) -> Vec<Assessed> {
    let given = folder
        .traefik
        .iter()
        .any(|s| s.from != From::Labels && s.has(&["tls", "options", "default"]));
    if given {
        return Vec::new();
    }
    let route = folder
        .traefik
        .iter()
        .find(|s| !s.starts_traefik() && serves_tls(s));
    let mut serving: Vec<&Source> = folder
        .traefik
        .iter()
        .filter(|s| s.starts_traefik() && (route.is_some() || serves_tls(s)))
        .collect();
    if serving.is_empty() {
        serving.extend(route);
    }
    serving
        .into_iter()
        .map(|source| Assessed {
            rule_id: TRAEFIK_TLS_VERSIONS.id,
            setting: TRAEFIK_TLS_VERSIONS.setting,
            unit: format!("no TLS option named, in {}", source.name),
            unit_at: at(source, source.line),
            outcome: match given_elsewhere(folder, &HOLDS_NO_OPTION) {
                Some(why) => unknown(format!(
                    "no file here sets it for the option named `default`, and {why}"
                )),
                None => missing(folder, table, &SITE_DEFAULTS, version(folder, source)),
            },
            reported_by: None,
        })
        .collect()
}

/// What gives Traefik routes by labels, or by objects that can name a TLS option and hold none.
const HOLDS_NO_OPTION: [&str; 6] = [
    "docker",
    "swarm",
    "ecs",
    "nomad",
    "consulcatalog",
    "kubernetesingress",
];

/// Why some of what Traefik reads could be somewhere this folder does not show, past the providers named, which cannot
/// hold it or are read here.
pub(crate) fn given_elsewhere(folder: &Folder, settled: &[&str]) -> Option<String> {
    let mut starts = folder
        .traefik
        .iter()
        .filter(|s| s.starts_traefik())
        .peekable();
    if starts.peek().is_none() {
        return Some("no file here says what else Traefik reads".to_owned());
    }
    // Labels hold no TLS option, and what is said of routes asks of each one's own doubts.
    let whole = |s: &&Source| !matches!(s.from, From::Labels | From::Object);
    for source in folder.traefik.iter().filter(whole) {
        if let Some(Doubt::Replaced(why) | Doubt::Open(why)) = source.doubts.first() {
            return Some(why.clone());
        }
    }
    for source in starts {
        for setting in source.under(&["providers", "*"]) {
            let Some(written) = setting.path.get(1) else {
                continue;
            };
            let provider = written.to_ascii_lowercase();
            let line = format!("{} line {}", source.file, setting.line);
            match provider.as_str() {
                "providersthrottleduration" | "precedence" => {}
                one if settled.contains(&one) => {}
                "file" => {
                    let named = setting.is(&["providers", "file", "filename"])
                        || setting.is(&["providers", "file", "directory"]);
                    if named && !is_here(folder, setting.value.as_deref()) {
                        return Some(format!(
                            "{line} has Traefik read a place this folder does not hold"
                        ));
                    }
                }
                _ => {
                    return Some(format!(
                        "{line} has Traefik take settings from `{written}`, which this folder does not hold"
                    ));
                }
            }
        }
    }
    folder
        .unread
        .iter()
        .find(|u| {
            [".yml", ".yaml", ".toml"]
                .iter()
                .any(|end| u.file.ends_with(end))
        })
        .map(|u| format!("{} was not read", u.file))
}

/// Whether a file, or a folder of them, that Traefik is told to read is one that was read here, by its last name: where
/// it is in the container is not where it is in the folder.
pub(crate) fn is_here(folder: &Folder, place: Option<&str>) -> bool {
    let Some(place) = place else { return false };
    let Some(last) = place.trim_end_matches('/').rsplit('/').next() else {
        return false;
    };
    folder
        .traefik
        .iter()
        .filter(|s| s.from == From::File)
        .any(|s| s.file.rsplit('/').take(2).any(|part| part == last))
}
