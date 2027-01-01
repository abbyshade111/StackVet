//! The hosting platforms' own files (backlog 0776; the owner's choice of explicit settings, 10 December 2026):
//! `vercel.json`, `netlify.toml`, `fly.toml` (and `fly.<name>.toml`), and `render.yaml`.
//!
//! - [`FLY_HTTPS_NOT_FORCED`]: a Fly.io service answers plain HTTP without sending it on to HTTPS.
//! - [`FLY_OLD_TLS`]: a Fly.io service allows TLS older than 1.2.
//! - [`RENDER_DATASTORE_OPEN`]: a Render database or Key Value takes connections from any address on the internet.
//! - [`VERCEL_SVG_IMAGES`]: Vercel's image optimizer is allowed to serve SVG, which can carry scripts.
//! - [`PLATFORM_HSTS_WEAK`]: a Strict-Transport-Security header written in a platform file asks for less than a year.
//!
//! The platforms' documentation states few defaults, so a setting left out is judged only where it does: Vercel's
//! two-year HSTS and its SVG switch, off, and Render's databases, which allow every address. Everywhere else, left
//! out is not assessed. No rule of `sv`'s reads these files; a secret written in one is `sv`'s own secret scan's.

use crate::defaults::{Table, Version};
use crate::outcome::{Assessed, Outcome, Place, Rule};
use crate::unit::Layer;
use serde_json::Value;
use sv_core::Severity;

pub const FLY_HTTPS_NOT_FORCED: Rule = Rule {
    id: "cv.fly-https-not-forced",
    setting: "force_https",
    // V12.2.1: TLS for all connectivity to external facing HTTP services, with no fall back to unencrypted.
    requirement_ids: &["V12.2.1"],
    cwe: &["CWE-319"],
    severity: Severity::Medium,
    title: "Fly.io serves the app over plain HTTP as well as HTTPS",
    impact: "A visitor who types the address without `https://`, or follows an old link, is served over plain HTTP, \
             and their session cookie and everything they send can be read on the way.",
    fix: "Set `force_https = true` in the `[http_service]` section of `fly.toml` (or on the service's port 80).",
    scope: "Whether Fly.io sends plain HTTP on to HTTPS, for",
};

pub const FLY_OLD_TLS: Rule = Rule {
    id: "cv.fly-old-tls",
    setting: "tls_options.versions",
    // V12.1.1: only the latest recommended TLS versions, such as 1.2 and 1.3.
    requirement_ids: &["V12.1.1"],
    cwe: &["CWE-326"],
    severity: Severity::Medium,
    title: "Fly.io is told to accept TLS versions older than 1.2",
    impact: "A browser or client that offers TLS 1.0 or 1.1, whose weaknesses are published, is served over it, and \
             someone on the network path can try them.",
    fix: "Set `versions = [\"TLSv1.2\", \"TLSv1.3\"]` in the service's `tls_options`.",
    scope: "The TLS versions Fly.io accepts, for",
};

pub const RENDER_DATASTORE_OPEN: Rule = Rule {
    id: "cv.render-datastore-open",
    setting: "ipAllowList",
    // No requirement speaks to a data store reachable from the whole internet; V13.2.1 asks that the connection be
    // authenticated, which a password does whatever the list says. Left uncited rather than stretched.
    requirement_ids: &[],
    cwe: &["CWE-668"],
    severity: Severity::Medium,
    title: "A Render database or Key Value accepts connections from anywhere on the internet",
    impact: "Anyone on the internet can reach the data store and try its password, and a weakness in it, or a password \
             that leaks, is open to all of them rather than to the app alone.",
    fix: "Set `ipAllowList: []` so only the app's own services on Render's private network can connect, or list only \
          the addresses that need it.",
    scope: "Who may connect to the data store, for",
};

pub const VERCEL_SVG_IMAGES: Rule = Rule {
    id: "cv.vercel-svg-images",
    setting: "images.dangerouslyAllowSVG",
    // No requirement fits whole: V1.3.4 asks that SVG a user supplies be sanitized, which this switch neither does
    // nor promises. Left uncited.
    requirement_ids: &[],
    cwe: &["CWE-79"],
    severity: Severity::Medium,
    title: "Vercel's image optimizer is allowed to serve SVG files",
    impact: "An SVG file can hold script. Served from the app's own address, a script in an SVG the optimizer fetches \
             runs as the app's, with the visitor's session.",
    fix: "Remove `dangerouslyAllowSVG` from `images` in `vercel.json`, or serve SVG files as they are, not through the \
          image optimizer.",
    scope: "Whether Vercel's image optimizer serves SVG, for",
};

pub const PLATFORM_HSTS_WEAK: Rule = Rule {
    id: "cv.platform-hsts-weak",
    setting: "Strict-Transport-Security",
    // V3.4.1: a Strict-Transport-Security header on all responses with a maximum age of at least a year. In part: a
    // header the file asks for on the paths it names, not what each response carries.
    requirement_ids: &["V3.4.1"],
    cwe: &["CWE-319"],
    severity: Severity::Medium,
    title: "A hosting platform file asks for HSTS of less than a year",
    impact: "Browsers forget the promise to use HTTPS soon after a visit, so a later visit by plain HTTP can be read or \
             changed on the way.",
    fix: "Set the header to `max-age=31536000; includeSubDomains` or longer.",
    scope: "The HSTS the platform file asks for, for",
};

/// Which platform a file belongs to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Vercel,
    Netlify,
    Fly,
    Render,
}

impl Kind {
    pub fn of(file_name: &str) -> Option<Kind> {
        let lower = file_name.to_ascii_lowercase();
        match lower.as_str() {
            "vercel.json" => Some(Kind::Vercel),
            "netlify.toml" => Some(Kind::Netlify),
            "render.yaml" | "render.yml" => Some(Kind::Render),
            "fly.toml" => Some(Kind::Fly),
            _ if lower.starts_with("fly.") && lower.ends_with(".toml") => Some(Kind::Fly),
            _ => None,
        }
    }

    pub(crate) fn name(self) -> &'static str {
        match self {
            Kind::Vercel => "Vercel",
            Kind::Netlify => "Netlify",
            Kind::Fly => "Fly.io",
            Kind::Render => "Render",
        }
    }
}

/// One platform file, read. JSON, TOML, and YAML are all held as JSON values; the text is kept to find lines.
#[derive(Debug, Clone)]
pub struct PlatformFile {
    pub file: String,
    pub kind: Kind,
    pub text: String,
    pub doc: Value,
}

/// Reads a platform file, or says why it could not be read whole.
pub fn read(file: &str, kind: Kind, text: &str) -> Result<PlatformFile, String> {
    let doc = match kind {
        Kind::Vercel => serde_json::from_str(text).map_err(|e| format!("it is not JSON: {e}"))?,
        Kind::Netlify | Kind::Fly => {
            let value: toml::Value =
                toml::from_str(text).map_err(|e| format!("it is not TOML: {e}"))?;
            serde_json::to_value(value).map_err(|e| e.to_string())?
        }
        Kind::Render => {
            let value = sv_yaml::parse(text)?;
            yaml_to_json(&value)
        }
    };
    Ok(PlatformFile {
        file: file.to_owned(),
        kind,
        text: text.to_owned(),
        doc,
    })
}

pub(crate) fn yaml_to_json(value: &sv_yaml::Value) -> Value {
    match value {
        sv_yaml::Value::Scalar(s, _) => Value::String(s.clone()),
        sv_yaml::Value::Seq(items) => Value::Array(items.iter().map(yaml_to_json).collect()),
        sv_yaml::Value::Map(pairs) => Value::Object(
            pairs
                .iter()
                .map(|(k, v)| (k.clone(), yaml_to_json(v)))
                .collect(),
        ),
        sv_yaml::Value::Null | sv_yaml::Value::Unread(_) => Value::Null,
    }
}

impl PlatformFile {
    /// The first line, at or after `from`, holding `needle`; `from` itself when none does.
    fn line_of(&self, needle: &str, from: usize) -> usize {
        self.text
            .lines()
            .enumerate()
            .skip(from.saturating_sub(1))
            .find(|(_, l)| l.contains(needle))
            .map_or(from.max(1), |(i, _)| i + 1)
    }

    fn place(&self, line: usize) -> Place {
        Place {
            file: self.file.clone(),
            line,
            layer: Layer::Platform,
        }
    }

    fn assessed(
        &self,
        rule: &'static Rule,
        unit: String,
        line: usize,
        outcome: Outcome,
    ) -> Assessed {
        Assessed {
            rule_id: rule.id,
            setting: rule.setting,
            unit,
            unit_at: self.place(line),
            outcome,
            reported_by: None,
        }
    }
}

/// `true`, `"true"`, or `false`, as TOML and YAML write a flag.
fn flag(value: &Value) -> Option<bool> {
    match value {
        Value::Bool(b) => Some(*b),
        Value::String(s) if s == "true" => Some(true),
        Value::String(s) if s == "false" => Some(false),
        _ => None,
    }
}

fn defaulted(table: &Table, id: &str, missing_why: &str) -> Outcome {
    match table.holding(id, Version::Any) {
        Some(d) if !d.safe => Outcome::MissingDefaultUnsafe {
            defaults: vec![d.clone()],
        },
        Some(d) => Outcome::MissingDefaultSafe {
            defaults: vec![d.clone()],
        },
        None => Outcome::Unknown {
            why: missing_why.to_owned(),
        },
    }
}

// ---- Fly.io -----------------------------------------------------------------------------------------------------

/// A Fly.io service's HTTP ports: `[http_service]`, and each `[[services]]` port whose handlers take plain HTTP.
fn fly_http_ports(f: &PlatformFile) -> Vec<(String, &Value, usize)> {
    let mut out = Vec::new();
    if let Some(service) = f.doc.get("http_service") {
        out.push((
            "`[http_service]`".to_owned(),
            service,
            f.line_of("[http_service]", 1),
        ));
    }
    for (i, service) in f
        .doc
        .get("services")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .enumerate()
    {
        for port in service["ports"].as_array().into_iter().flatten() {
            let handlers: Vec<&str> = port["handlers"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(Value::as_str)
                .collect();
            if handlers.contains(&"http") && !handlers.contains(&"tls") {
                let number = port["port"]
                    .as_i64()
                    .map_or("?".to_owned(), |p| p.to_string());
                out.push((
                    format!("service {} port {number}", i + 1),
                    port,
                    f.line_of("[[services", 1),
                ));
            }
        }
    }
    out
}

pub fn fly_https_not_forced(folder: &crate::Folder) -> Vec<Assessed> {
    let mut out = Vec::new();
    for f in folder.platforms.iter().filter(|f| f.kind == Kind::Fly) {
        for (what, port, at) in fly_http_ports(f) {
            let line = f.line_of("force_https", at);
            let unit = format!("Fly.io {what} in {}", f.file);
            let outcome = match port.get("force_https").and_then(flag) {
                Some(false) => Outcome::SetUnsafe {
                    value: "false".to_owned(),
                    at: f.place(line),
                },
                Some(true) => Outcome::SetSafe {
                    value: "true".to_owned(),
                    at: f.place(line),
                },
                None => Outcome::Unknown {
                    why: "it is not set, and Fly.io's documentation does not state its default"
                        .to_owned(),
                },
            };
            out.push(f.assessed(&FLY_HTTPS_NOT_FORCED, unit, at, outcome));
        }
    }
    out
}

/// Every `tls_options` in a Fly.io file: `[http_service]`'s and each port's.
fn fly_tls_options(f: &PlatformFile) -> Vec<(String, Option<&Value>, usize)> {
    let mut out = Vec::new();
    if let Some(service) = f.doc.get("http_service") {
        out.push((
            "`[http_service]`".to_owned(),
            service.get("tls_options"),
            f.line_of("[http_service]", 1),
        ));
    }
    for (i, service) in f
        .doc
        .get("services")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .enumerate()
    {
        for port in service["ports"].as_array().into_iter().flatten() {
            let handlers: Vec<&str> = port["handlers"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(Value::as_str)
                .collect();
            if handlers.contains(&"tls") {
                let number = port["port"]
                    .as_i64()
                    .map_or("?".to_owned(), |p| p.to_string());
                out.push((
                    format!("service {} port {number}", i + 1),
                    port.get("tls_options"),
                    f.line_of("[[services", 1),
                ));
            }
        }
    }
    out
}

const OLD_TLS: &[&str] = &["TLSv1", "TLSv1.0", "TLSv1.1", "SSLv3"];

pub fn fly_old_tls(folder: &crate::Folder) -> Vec<Assessed> {
    let mut out = Vec::new();
    for f in folder.platforms.iter().filter(|f| f.kind == Kind::Fly) {
        for (what, options, at) in fly_tls_options(f) {
            let unit = format!("Fly.io {what} in {}", f.file);
            let versions: Option<Vec<&str>> = options
                .and_then(|o| o.get("versions"))
                .and_then(Value::as_array)
                .map(|v| v.iter().filter_map(Value::as_str).collect());
            let line = f.line_of("versions", at);
            let outcome = match versions {
                None => Outcome::Unknown {
                    why: "`tls_options.versions` is not set, and Fly.io's documentation does not state its default"
                        .to_owned(),
                },
                Some(v) if v.iter().any(|x| OLD_TLS.contains(x)) => Outcome::SetUnsafe {
                    value: v.join(", "),
                    at: f.place(line),
                },
                Some(v) if !v.is_empty() && v.iter().all(|x| *x == "TLSv1.2" || *x == "TLSv1.3") => Outcome::SetSafe {
                    value: v.join(", "),
                    at: f.place(line),
                },
                Some(v) => Outcome::Unknown {
                    why: format!(
                        "it is set to `{}`, which Fly.io's documentation does not name",
                        v.join(", ")
                    ),
                },
            };
            out.push(f.assessed(&FLY_OLD_TLS, unit, at, outcome));
        }
    }
    out
}

// ---- Render -----------------------------------------------------------------------------------------------------

const EVERYWHERE: &[&str] = &["0.0.0.0/0", "::/0"];

pub fn render_datastore_open(folder: &crate::Folder, table: &Table) -> Vec<Assessed> {
    let mut out = Vec::new();
    for f in folder.platforms.iter().filter(|f| f.kind == Kind::Render) {
        let databases = f
            .doc
            .get("databases")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .map(|d| (d, "database"));
        let key_values = f
            .doc
            .get("services")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter(|s| s["type"] == "keyvalue" || s["type"] == "redis")
            .map(|s| (s, "Key Value"));
        for (store, what) in databases.chain(key_values) {
            let name = store["name"].as_str().unwrap_or("unnamed");
            let at = f.line_of(&format!("name: {name}"), 1);
            let unit = format!("Render {what} `{name}` in {}", f.file);
            let line = f.line_of("ipAllowList", at);
            let outcome = match store.get("ipAllowList") {
                None | Some(Value::Null) if what == "database" => defaulted(
                    table,
                    "render.database.ipAllowList",
                    "it is not set, and the table of defaults does not hold Render's default for it",
                ),
                None | Some(Value::Null) => Outcome::Unknown {
                    why: "it is not set, though Render's Blueprint specification says a Key Value must set it, so \
                          Render's own check will decide"
                        .to_owned(),
                },
                Some(Value::Array(entries)) => {
                    let sources: Vec<&str> = entries.iter().filter_map(|e| e["source"].as_str()).collect();
                    if let Some(all) = sources.iter().find(|s| EVERYWHERE.contains(s)) {
                        Outcome::SetUnsafe {
                            value: (*all).to_owned(),
                            at: f.place(f.line_of(all, at)),
                        }
                    } else if sources.len() == entries.len() {
                        Outcome::SetSafe {
                            value: if sources.is_empty() {
                                "[] (private network only)".to_owned()
                            } else {
                                sources.join(", ")
                            },
                            at: f.place(line),
                        }
                    } else {
                        Outcome::Unknown {
                            why: "an entry has no `source` cv can read".to_owned(),
                        }
                    }
                }
                Some(other) => Outcome::Unknown {
                    why: format!("it is `{other}`, not a list"),
                },
            };
            out.push(f.assessed(&RENDER_DATASTORE_OPEN, unit, at, outcome));
        }
    }
    out
}

// ---- Vercel -----------------------------------------------------------------------------------------------------

pub fn vercel_svg_images(folder: &crate::Folder, table: &Table) -> Vec<Assessed> {
    let mut out = Vec::new();
    for f in folder.platforms.iter().filter(|f| f.kind == Kind::Vercel) {
        let unit = format!("Vercel project {}", f.file);
        let line = f.line_of("dangerouslyAllowSVG", 1);
        let images = f.doc.get("images");
        let of_images = |name: &str| images.and_then(|i| i.get(name));
        let outcome = match of_images("dangerouslyAllowSVG").and_then(flag) {
            Some(true) if of_images("contentSecurityPolicy").is_some() => Outcome::Unknown {
                why: "it is on, with a `contentSecurityPolicy` for images, which can keep an SVG's scripts from \
                      running; whether this one does is the browser's to decide"
                    .to_owned(),
            },
            Some(true) => Outcome::SetUnsafe {
                value: "true".to_owned(),
                at: f.place(line),
            },
            Some(false) => Outcome::SetSafe {
                value: "false".to_owned(),
                at: f.place(line),
            },
            None if f.doc.get("images").is_none() => continue,
            None => defaulted(
                table,
                "vercel.images.dangerouslyAllowSVG",
                "it is not set, and the table of defaults does not hold Vercel's default for it",
            ),
        };
        out.push(f.assessed(&VERCEL_SVG_IMAGES, unit, 1, outcome));
    }
    out
}

// ---- HSTS, in Vercel's, Netlify's, and Render's files -----------------------------------------------------------

/// Every header a platform file writes: its name, its value, and the path it is for.
pub(crate) fn headers(f: &PlatformFile) -> Vec<(String, String, String)> {
    let mut out = Vec::new();
    let listed = |name: &str| {
        f.doc
            .get(name)
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
    };
    match f.kind {
        Kind::Vercel => {
            for rule in listed("headers") {
                let path = rule["source"].as_str().unwrap_or("").to_owned();
                for h in rule["headers"].as_array().into_iter().flatten() {
                    if let (Some(k), Some(v)) = (h["key"].as_str(), h["value"].as_str()) {
                        out.push((k.to_owned(), v.to_owned(), path.clone()));
                    }
                }
            }
        }
        Kind::Netlify => {
            for rule in listed("headers") {
                let path = rule["for"].as_str().unwrap_or("").to_owned();
                for (k, v) in rule["values"].as_object().into_iter().flatten() {
                    if let Some(v) = v.as_str() {
                        out.push((k.clone(), v.to_owned(), path.clone()));
                    }
                }
            }
        }
        Kind::Render => {
            for service in listed("services") {
                for h in service["headers"].as_array().into_iter().flatten() {
                    if let (Some(k), Some(v)) = (h["name"].as_str(), h["value"].as_str()) {
                        out.push((
                            k.to_owned(),
                            v.to_owned(),
                            h["path"].as_str().unwrap_or("").to_owned(),
                        ));
                    }
                }
            }
        }
        Kind::Fly => {}
    }
    out
}

/// `max-age`'s seconds in an HSTS value, when it has a number.
fn max_age(value: &str) -> Option<u64> {
    value.split(';').find_map(|part| {
        let (k, v) = part.trim().split_once('=')?;
        (k.trim().eq_ignore_ascii_case("max-age"))
            .then(|| v.trim().trim_matches('"').parse().ok())?
    })
}

const A_YEAR: u64 = 31_536_000;

pub fn platform_hsts_weak(folder: &crate::Folder, table: &Table) -> Vec<Assessed> {
    let mut out = Vec::new();
    for f in folder.platforms.iter().filter(|f| f.kind != Kind::Fly) {
        let unit = format!("{} file {}", f.kind.name(), f.file);
        let hsts: Vec<(String, String)> = headers(f)
            .into_iter()
            .filter(|(k, _, _)| k.eq_ignore_ascii_case("strict-transport-security"))
            .map(|(_, v, path)| (v, path))
            .collect();
        let outcome = if hsts.is_empty() {
            match f.kind {
                Kind::Vercel => defaulted(
                    table,
                    "vercel.strict-transport-security",
                    "it is not written, and the table of defaults does not hold Vercel's default for it",
                ),
                // Neither Netlify's nor Render's documentation states a default HSTS header.
                _ => continue,
            }
        } else {
            let line = |v: &str| f.place(f.line_of(v, 1));
            match hsts
                .iter()
                .find(|(v, _)| max_age(v).is_some_and(|age| age < A_YEAR))
            {
                Some((v, path)) => Outcome::SetUnsafe {
                    value: format!("{v} (for `{path}`)"),
                    at: line(v),
                },
                None => match hsts.iter().find(|(v, _)| max_age(v).is_none()) {
                    Some((v, _)) => Outcome::Unknown {
                        why: format!("its value `{v}` has no `max-age` cv can read"),
                    },
                    None => match hsts.first() {
                        Some((v, path)) => Outcome::SetSafe {
                            value: format!("{v} (for `{path}`)"),
                            at: line(v),
                        },
                        None => continue,
                    },
                },
            }
        };
        out.push(f.assessed(&PLATFORM_HSTS_WEAK, unit, 1, outcome));
    }
    out
}
