//! The reverse proxies' rules (backlog 0737; the owner's choice of nginx and Caddy first, 10 December 2026): what nginx
//! and Caddy are set to send and accept, read from their own files.
//!
//! - [`NGINX_SERVER_TOKENS`]: nginx names its version in the `Server` header and on its error pages.
//! - [`NGINX_TLS_PROTOCOLS`]: nginx accepts TLS older than 1.2.
//! - [`CADDY_TLS_PROTOCOLS`]: Caddy accepts TLS older than 1.2.
//!
//! nginx's settings are inherited: a `server` block takes the `http` block's value unless it sets its own. A server
//! whose `http` block is not in the folder (a `conf.d/` file the image's own `nginx.conf` includes), or whose blocks
//! `include` a file the folder does not hold, could be given the setting there, so leaving it out is not assessed.
//! Each default is the vendor's own, from `data/config-defaults.json`, and a version the table has not read is not
//! assessed.

use crate::defaults::{Table, Version, major_minor};
use crate::outcome::{Assessed, Outcome, Place, Rule};
use crate::unit::{Image, Layer};
use crate::{Directive, Folder, nginx};
use std::collections::BTreeSet;
use sv_core::Severity;

pub const NGINX_SERVER_TOKENS: Rule = Rule {
    id: "cv.nginx-server-tokens",
    setting: "server_tokens",
    // V13.4.6: the application does not expose detailed version information of backend components. nginx's version
    // in the `Server` header of every response, and on its error pages, is that.
    requirement_ids: &["V13.4.6"],
    cwe: &["CWE-200"],
    severity: Severity::Low,
    title: "nginx sends its version in every response",
    impact: "Each response's `Server` header, and each error page nginx makes, names nginx's exact version, which tells \
             anyone looking which published weaknesses to try.",
    fix: "Set `server_tokens off;` in nginx's `http` block.",
    scope: "Whether nginx names its version, for",
};

pub const NGINX_TLS_PROTOCOLS: Rule = Rule {
    id: "cv.nginx-tls-protocols",
    setting: "ssl_protocols",
    // V12.1.1: only the latest recommended versions of TLS are enabled, such as TLS 1.2 and TLS 1.3.
    requirement_ids: &["V12.1.1"],
    cwe: &["CWE-326"],
    severity: Severity::Medium,
    title: "nginx accepts TLS versions older than 1.2",
    impact: "A browser or client that offers TLS 1.0 or 1.1, whose weaknesses are published, is served over it, and \
             someone on the network path can try them.",
    fix: "Set `ssl_protocols TLSv1.2 TLSv1.3;` in nginx's `http` block.",
    scope: "The TLS versions nginx accepts, for",
};

pub const CADDY_TLS_PROTOCOLS: Rule = Rule {
    id: "cv.caddy-tls-protocols",
    setting: "tls protocols",
    requirement_ids: &["V12.1.1"],
    cwe: &["CWE-326"],
    severity: Severity::Medium,
    title: "Caddy accepts TLS versions older than 1.2",
    impact: "A browser or client that offers TLS 1.0 or 1.1, whose weaknesses are published, is served over it, and \
             someone on the network path can try them.",
    fix: "Remove the `protocols` line from the site's `tls` block, so Caddy uses its default of TLS 1.2 to 1.3, or \
          write `protocols tls1.2`.",
    scope: "The TLS versions Caddy accepts, for",
};

fn unknown(why: impl Into<String>) -> Outcome {
    Outcome::Unknown { why: why.into() }
}

// ---- nginx ------------------------------------------------------------------------------------------------------

/// A directive with the file it is in, `include`s followed.
#[derive(Debug)]
pub(crate) struct Node {
    pub(crate) file: String,
    pub(crate) name: String,
    pub(crate) args: Vec<String>,
    pub(crate) line: usize,
    pub(crate) block: Option<Vec<Node>>,
}

/// The name a node has in place of `include` when what it includes is a parameters file of nginx's own packages that
/// this folder does not hold. It sets nothing the rules here read, but `proxy_params` sets headers.
pub(crate) const PARAMETERS: &str = "(parameters)";

/// The name of a block that holds what a file sets that was only taken for the one an `include` means.
const GUESSED: &str = "(guessed)";

impl Node {
    fn place(&self) -> Place {
        Place {
            file: self.file.clone(),
            line: self.line,
            layer: Layer::Nginx,
        }
    }
}

/// How many `include`s deep a file is followed: well past any real layout, and short of a file including itself.
pub(crate) const DEEPEST: usize = 8;

/// How many files are put in place of `include`s in all: files that include each other would otherwise grow without
/// end. An `include` past it is kept, so its block is known to hold more.
const MOST_INCLUDED: usize = 2_000;

/// A file's directives, with each `include` replaced by the directives of the folder's files it names. An `include`
/// that names none of them is kept as it is, so a block holding it is known to hold more than the folder shows.
fn expand(
    all: &[(String, Vec<Directive>)],
    file: &str,
    directives: &[Directive],
    depth: usize,
    left: &mut usize,
    included: &mut Vec<String>,
) -> Vec<Node> {
    let node = |d: &Directive, block: Option<Vec<Node>>| Node {
        file: file.to_owned(),
        name: d.name.clone(),
        args: d.args.clone(),
        line: d.line,
        block,
    };
    let mut out = Vec::new();
    for d in directives {
        if d.name == "include" && d.block.is_none() {
            let pattern = d.args.first().map(String::as_str).unwrap_or("");
            let matched = nginx::included(all, file, directives, pattern);
            if !matched.is_empty() && depth < DEEPEST && *left >= matched.len() {
                *left -= matched.len();
                for one in matched {
                    if !included.iter().any(|file| file == one.file) {
                        included.push(one.file.to_owned());
                    }
                    let inner = expand(all, one.file, one.directives, depth + 1, left, included);
                    let (blocks, plain): (Vec<_>, Vec<_>) = inner
                        .into_iter()
                        .partition(|n| one.sure || n.block.is_some());
                    out.extend(blocks);
                    if !plain.is_empty() {
                        // What it sets is looked at, and is not taken as set for what includes it.
                        out.push(node(d, None));
                        out.push(Node {
                            name: GUESSED.to_owned(),
                            ..node(d, Some(plain))
                        });
                    }
                }
                continue;
            }
            if nginx::is_parameters_file(pattern) {
                if pattern.ends_with("proxy_params") {
                    out.push(Node {
                        file: file.to_owned(),
                        name: PARAMETERS.to_owned(),
                        args: d.args.clone(),
                        line: d.line,
                        block: None,
                    });
                }
                continue;
            }
        }
        let block = d.block.as_ref();
        let block = block.map(|b| expand(all, file, b, depth, left, included));
        out.push(node(d, block));
    }
    out
}

/// A value written in a block, with where.
#[derive(Debug, Clone)]
struct Written {
    value: String,
    at: Place,
}

/// What one `server` block ends up with.
#[derive(Debug)]
struct Server {
    at: Place,
    tokens: Option<Written>,
    protocols: Option<Written>,
    tls: bool,
    /// Why a setting it does not have could still be given to it elsewhere.
    elsewhere: Option<String>,
}

#[derive(Debug, Default)]
struct Walked {
    servers: Vec<Server>,
    tokens: Vec<Written>,
    protocols: Vec<Written>,
}

fn own(nodes: &[Node], name: &str) -> Option<Written> {
    nodes
        .iter()
        .rev()
        .find(|n| n.name == name && n.block.is_none())
        .map(|n| Written {
            value: n.args.join(" "),
            at: n.place(),
        })
}

fn unresolved(nodes: &[Node]) -> Option<String> {
    nodes
        .iter()
        .find(|n| n.name == "include" && n.block.is_none())
        .map(|n| {
            format!(
                "{} line {} includes `{}`, which this folder does not hold and which could set it",
                n.file,
                n.line,
                n.args.join(" ")
            )
        })
}

/// Settles every `server` in these blocks with what it inherits. Servers are looked for at the top of a file and in
/// `http`; a `stream` block's servers are not HTTP, and are left to the values written in them.
fn walk(
    nodes: &[Node],
    tokens: Option<&Written>,
    protocols: Option<&Written>,
    elsewhere: Option<&str>,
    out: &mut Walked,
) {
    for n in nodes {
        let Some(block) = &n.block else { continue };
        match n.name.as_str() {
            "http" => {
                let t = own(block, "server_tokens");
                let p = own(block, "ssl_protocols");
                let e = unresolved(block);
                walk(
                    block,
                    t.as_ref().or(tokens),
                    p.as_ref().or(protocols),
                    e.as_deref().or(elsewhere),
                    out,
                );
            }
            "server" => {
                let tls = block.iter().any(|d| {
                    (d.name == "listen" && d.args.iter().any(|a| a == "ssl"))
                        || (d.name == "ssl" && d.args.first().is_some_and(|a| a == "on"))
                });
                out.servers.push(Server {
                    at: n.place(),
                    tokens: own(block, "server_tokens").or_else(|| tokens.cloned()),
                    protocols: own(block, "ssl_protocols").or_else(|| protocols.cloned()),
                    tls,
                    elsewhere: unresolved(block).or_else(|| elsewhere.map(str::to_owned)),
                });
            }
            _ => {}
        }
    }
}

/// Every value of the two settings written anywhere, at any depth: in `http`, a `server`, a `location`, an `if`.
fn every(nodes: &[Node], out: &mut Walked) {
    for n in nodes {
        match &n.block {
            Some(block) => every(block, out),
            None if n.name == "server_tokens" || n.name == "ssl_protocols" => {
                let w = Written {
                    value: n.args.join(" "),
                    at: n.place(),
                };
                if n.name == "server_tokens" {
                    out.tokens.push(w);
                } else {
                    out.protocols.push(w);
                }
            }
            None => {}
        }
    }
}

/// The folder's nginx files that no other file includes, each with what it includes put in place: where nginx starts
/// reading. Of files that include each other the first is one of these, so that none is ever left out of all of them.
pub(crate) fn nginx_files(folder: &Folder) -> Vec<(String, Vec<Node>)> {
    let mut left = MOST_INCLUDED;
    let expanded: Vec<(String, Vec<Node>, Vec<String>)> = folder
        .nginx
        .iter()
        .map(|(file, directives)| {
            let mut brought = Vec::new();
            let nodes = expand(&folder.nginx, file, directives, 0, &mut left, &mut brought);
            (file.clone(), nodes, brought)
        })
        .collect();
    let included: BTreeSet<&String> = expanded
        .iter()
        .flat_map(|(file, _, brought)| brought.iter().filter(move |other| *other != file))
        .collect();
    let mut held: BTreeSet<&String> = BTreeSet::new();
    let mut starts = vec![false; expanded.len()];
    // First those nothing includes, then any that is still in none of them.
    for only_included in [false, true] {
        for (at, (file, _, brought)) in expanded.iter().enumerate() {
            if included.contains(file) == only_included && !held.contains(file) {
                starts[at] = true;
                held.insert(file);
                held.extend(brought);
            }
        }
    }
    expanded
        .into_iter()
        .zip(starts)
        .filter_map(|((file, nodes, _), starts)| starts.then_some((file, nodes)))
        .collect()
}

/// Every server the folder's nginx files hold, and every value they write. A file with no `http` block is a part of a
/// configuration the folder does not hold.
fn walked(folder: &Folder) -> Walked {
    let mut out = Walked::default();
    for (file, nodes) in &nginx_files(folder) {
        let main = nodes.iter().any(|n| n.name == "http" && n.block.is_some());
        let elsewhere = (!main).then(|| {
            format!(
                "{file} has no `http` block, so nginx's main configuration, which the server takes the setting from \
                 when it does not set it, is not in this folder"
            )
        });
        walk(nodes, None, None, elsewhere.as_deref(), &mut out);
        every(nodes, &mut out);
    }
    out
}

pub(crate) fn nginx_unit(folder: &Folder) -> (String, Place) {
    let first = &folder.nginx[0].0;
    let unit = match folder.nginx.len() {
        1 => format!("the nginx configuration in {first}"),
        n => format!("the nginx configuration in {n} files"),
    };
    (
        unit,
        Place {
            file: first.clone(),
            line: 1,
            layer: Layer::Nginx,
        },
    )
}

fn settled(rule: &'static Rule, folder: &Folder, outcome: Outcome) -> Vec<Assessed> {
    let (unit, unit_at) = nginx_unit(folder);
    vec![Assessed {
        rule_id: rule.id,
        setting: rule.setting,
        unit,
        unit_at,
        outcome,
        reported_by: None,
    }]
}

pub fn nginx_server_tokens(folder: &Folder, table: &Table) -> Vec<Assessed> {
    if folder.nginx.is_empty() {
        return Vec::new();
    }
    let w = walked(folder);
    let safe = |v: &str| v == "off" || v.is_empty();
    let outcome = if let Some(bad) = w
        .tokens
        .iter()
        .find(|t| t.value == "on" || t.value == "build")
    {
        Outcome::SetUnsafe {
            value: bad.value.clone(),
            at: bad.at.clone(),
        }
    } else if let Some(other) = w.tokens.iter().find(|t| !safe(&t.value)) {
        unknown(format!(
            "it is set in {} line {} to `{}`, a text nginx's commercial version fills in, whose words are decided when \
             it runs",
            other.at.file, other.at.line, other.value
        ))
    } else if w.servers.is_empty() {
        match w.tokens.first() {
            Some(t) => Outcome::SetSafe {
                value: t.value.clone(),
                at: t.at.clone(),
            },
            None => return Vec::new(),
        }
    } else if let Some(s) = w.servers.iter().find(|s| s.tokens.is_none()) {
        match &s.elsewhere {
            Some(why) => unknown(format!(
                "the server at {} line {} does not set it, and {why}",
                s.at.file, s.at.line
            )),
            None => match table.holding("nginx.server_tokens", Version::Any) {
                Some(d) if !d.safe => Outcome::MissingDefaultUnsafe {
                    defaults: vec![d.clone()],
                },
                Some(d) => Outcome::MissingDefaultSafe {
                    defaults: vec![d.clone()],
                },
                None => unknown("the table of defaults does not hold nginx's default for it"),
            },
        }
    } else {
        let t = w.servers[0].tokens.clone().expect("every server has it");
        Outcome::SetSafe {
            value: t.value,
            at: t.at,
        }
    };
    settled(&NGINX_SERVER_TOKENS, folder, outcome)
}

const OLD_TLS: &[&str] = &["SSLv2", "SSLv3", "TLSv1", "TLSv1.1"];

/// The nginx version the folder's images name, when they agree on one `major.minor`: `nginx:1.29-alpine`, or
/// `nginxinc/nginx-unprivileged:1.29`. An image with no version in its tag (`nginx:alpine`, `nginx:latest`) leaves it
/// unknown.
fn nginx_version(folder: &Folder) -> Result<Version, String> {
    let mut images: Vec<String> = folder
        .dockerfiles
        .iter()
        .flat_map(|d| d.stages.iter().map(|s| s.from.clone()))
        .chain(
            folder
                .units
                .iter()
                .filter(|u| !u.helper)
                .filter_map(|u| u.image.clone()),
        )
        .filter(|name| {
            let image = Image::parse(name);
            let last = image.repository.rsplit('/').next().unwrap_or("").to_owned();
            last == "nginx" || last == "nginx-unprivileged"
        })
        .collect();
    images.sort();
    images.dedup();
    let mut versions: Vec<(u32, u32)> = Vec::new();
    for name in &images {
        let tag = Image::parse(name).tag.unwrap_or_default();
        let numeric: String = tag
            .chars()
            .take_while(|c| c.is_ascii_digit() || *c == '.')
            .collect();
        match (numeric.matches('.').count() >= 1)
            .then(|| major_minor(numeric.trim_end_matches('.')))
            .flatten()
        {
            Some(v) => versions.push(v),
            None => {
                return Err(format!(
                    "the image `{name}` names no nginx version, and the default changed in nginx 1.27.3"
                ));
            }
        }
    }
    versions.sort();
    versions.dedup();
    match versions.as_slice() {
        [] => Err(
            "no image in this folder names the nginx version, and the default changed in nginx 1.27.3".to_owned(),
        ),
        [(major, minor)] => Ok(Version::Releases((*major, *minor), (*major, minor + 1))),
        _ => Err(format!(
            "the folder's images name {} nginx versions ({}), and the default changed in nginx 1.27.3",
            versions.len(),
            images.join(", ")
        )),
    }
}

pub fn nginx_tls_protocols(folder: &Folder, table: &Table) -> Vec<Assessed> {
    if folder.nginx.is_empty() {
        return Vec::new();
    }
    let w = walked(folder);
    let old = |v: &str| {
        v.split_whitespace()
            .find(|p| OLD_TLS.contains(p))
            .map(str::to_owned)
    };
    let tls: Vec<&Server> = w.servers.iter().filter(|s| s.tls).collect();
    let outcome = if let Some(bad) = w.protocols.iter().find(|p| old(&p.value).is_some()) {
        Outcome::SetUnsafe {
            value: bad.value.clone(),
            at: bad.at.clone(),
        }
    } else if tls.is_empty() {
        // TLS does not end in this nginx, as far as its files say: which versions it would accept settles nothing.
        return Vec::new();
    } else if let Some(s) = tls.iter().find(|s| s.protocols.is_none()) {
        match &s.elsewhere {
            Some(why) => unknown(format!(
                "the server at {} line {} does not set it, and {why}",
                s.at.file, s.at.line
            )),
            None => match nginx_version(folder) {
                Err(why) => unknown(format!(
                    "the server at {} line {} does not set it, and {why}",
                    s.at.file, s.at.line
                )),
                Ok(version) => {
                    let held = ["nginx.ssl_protocols", "nginx.ssl_protocols-before-1.27.3"]
                        .iter()
                        .find_map(|id| table.holding(id, version));
                    match held {
                        Some(d) if !d.safe => Outcome::MissingDefaultUnsafe {
                            defaults: vec![d.clone()],
                        },
                        Some(d) => Outcome::MissingDefaultSafe {
                            defaults: vec![d.clone()],
                        },
                        None => unknown(format!(
                            "the server at {} line {} does not set it, and the table of defaults has not read nginx's \
                             default for the version the images name (it holds 1.0 to 1.26, and 1.28 to 1.31; within \
                             1.27, it changed at 1.27.3)",
                            s.at.file, s.at.line
                        )),
                    }
                }
            },
        }
    } else {
        let p = tls[0].protocols.clone().expect("every TLS server has it");
        Outcome::SetSafe {
            value: p.value,
            at: p.at,
        }
    };
    settled(&NGINX_TLS_PROTOCOLS, folder, outcome)
}

// ---- Caddy ------------------------------------------------------------------------------------------------------

/// A site's directives with each `import` of a snippet pasted in, and the first `import` that names none.
fn site_directives<'a>(
    block: &'a [Directive],
    snippets: &[(&'a str, &'a [Directive])],
    depth: usize,
    out: &mut Vec<&'a Directive>,
    unresolved: &mut Option<&'a Directive>,
) {
    for d in block {
        if d.name == "import" && d.block.is_none() {
            let name = d.args.first().map(String::as_str).unwrap_or("");
            match snippets.iter().find(|(n, _)| *n == name) {
                Some((_, inner)) if depth < DEEPEST => {
                    site_directives(inner, snippets, depth + 1, out, unresolved)
                }
                _ => {
                    unresolved.get_or_insert(d);
                }
            }
            continue;
        }
        out.push(d);
    }
}

/// Whether Caddy serves the site over TLS, by its addresses: `https://`, or a host name with no port or a port other
/// than 80, unless automatic HTTPS is off. A `tls` directive always means TLS.
fn serves_tls(site: &Directive, has_tls: bool, auto_https_off: bool) -> bool {
    if has_tls {
        return true;
    }
    if auto_https_off {
        return false;
    }
    std::iter::once(&site.name)
        .chain(site.args.iter())
        .any(|address| {
            if let Some(rest) = address.strip_prefix("https://") {
                return !rest.is_empty();
            }
            if address.starts_with("http://") || address.starts_with(':') {
                return false;
            }
            !address.ends_with(":80")
        })
}

pub fn caddy_tls_protocols(folder: &Folder, table: &Table) -> Vec<Assessed> {
    let mut out = Vec::new();
    for (file, top) in &folder.caddyfiles {
        let place = |line: usize| Place {
            file: file.clone(),
            line,
            layer: Layer::Caddyfile,
        };
        let auto_https_off = top
            .iter()
            .filter(|d| d.name.is_empty())
            .filter_map(|d| d.block.as_ref())
            .flatten()
            .any(|d| d.name == "auto_https" && d.args.first().is_some_and(|a| a == "off"));
        let snippets: Vec<(&str, &[Directive])> = top
            .iter()
            .filter(|d| d.name.starts_with('(') && d.name.ends_with(')'))
            .filter_map(|d| {
                d.block
                    .as_deref()
                    .map(|b| (&d.name[1..d.name.len() - 1], b))
            })
            .collect();
        let mut unsafe_at = None;
        let mut odd_at = None;
        let mut safe_at = None;
        let mut missing: Option<(usize, Option<usize>)> = None;
        let mut any_tls = false;
        for site in top
            .iter()
            .filter(|d| !d.name.is_empty() && !d.name.starts_with('(') && d.block.is_some())
        {
            let mut directives = Vec::new();
            let mut unresolved = None;
            site_directives(
                site.block.as_deref().unwrap_or(&[]),
                &snippets,
                0,
                &mut directives,
                &mut unresolved,
            );
            let tls = directives.iter().find(|d| d.name == "tls");
            if !serves_tls(site, tls.is_some(), auto_https_off) {
                continue;
            }
            any_tls = true;
            let protocols = tls
                .and_then(|t| t.block.as_ref())
                .and_then(|b| b.iter().find(|d| d.name == "protocols"));
            match protocols.and_then(|p| p.args.first().map(|min| (p, min))) {
                Some((p, min)) if min == "tls1.0" || min == "tls1.1" => {
                    unsafe_at.get_or_insert((p.args.join(" "), p.line));
                }
                Some((p, min)) if min == "tls1.2" || min == "tls1.3" => {
                    safe_at.get_or_insert((p.args.join(" "), p.line));
                }
                Some((p, _)) => {
                    odd_at.get_or_insert((p.args.join(" "), p.line));
                }
                None => {
                    missing.get_or_insert((site.line, unresolved.map(|d| d.line)));
                }
            }
        }
        let outcome = if let Some((value, line)) = unsafe_at {
            Outcome::SetUnsafe {
                value,
                at: place(line),
            }
        } else if let Some((value, line)) = odd_at {
            unknown(format!(
                "it is set in {file} line {line} to `{value}`, which is decided when Caddy starts or is not a version \
                 cv reads"
            ))
        } else if !any_tls {
            continue;
        } else if let Some((site_line, import)) = missing {
            match import {
                Some(line) => unknown(format!(
                    "the site at {file} line {site_line} does not set it, and line {line} imports something this \
                     Caddyfile does not hold, which could"
                )),
                None => match table.holding("caddy.tls_protocols", Version::Any) {
                    Some(d) if !d.safe => Outcome::MissingDefaultUnsafe {
                        defaults: vec![d.clone()],
                    },
                    Some(d) => Outcome::MissingDefaultSafe {
                        defaults: vec![d.clone()],
                    },
                    None => unknown("the table of defaults does not hold Caddy's default for it"),
                },
            }
        } else {
            let (value, line) = safe_at.expect("a TLS site that sets it");
            Outcome::SetSafe {
                value,
                at: place(line),
            }
        };
        out.push(Assessed {
            rule_id: CADDY_TLS_PROTOCOLS.id,
            setting: CADDY_TLS_PROTOCOLS.setting,
            unit: format!("the Caddyfile {file}"),
            unit_at: place(1),
            outcome,
            reported_by: None,
        });
    }
    out
}
