//! Whose word Traefik takes for who a visitor is (backlog 1060), over the settings [`crate::traefik`] reads:
//!
//! - [`TRAEFIK_FORWARDED_HEADERS`]: an entry point keeps the `X-Forwarded-For` and the like that anyone sends.
//! - [`TRAEFIK_PROXY_PROTOCOL`]: an entry point takes a visitor's address from whoever connects.
//!
//! Which headers those are, and that each is taken out unless it is told otherwise, was read in the source of 3.8.3
//! (`pkg/middlewares/forwardedheaders`) and tried on that release on 30 December 2026. What it does with a header an app
//! takes sign-in from is [`crate::passed_on_traefik`].

use crate::Folder;
use crate::defaults::Table;
use crate::outcome::{Assessed, Outcome, Rule};
use crate::traefik::{From, Source, is_image};
use crate::traefik_rules::{assessed, at, off_since_two, only_itself, unknown};
use crate::unit::{HostAddress, Layer, Unit};
use sv_core::Severity;

pub const TRAEFIK_FORWARDED_HEADERS: Rule = Rule {
    id: "cv.traefik-forwarded-headers",
    setting: "forwardedHeaders.insecure",
    // V4.1.3: a header the application uses and an intermediary layer sets cannot be overridden by the end user. Its own
    // examples are X-Real-IP and X-Forwarded-*, which are what this decides.
    requirement_ids: &["V4.1.3"],
    cwe: &["CWE-348"],
    severity: Severity::Medium,
    title: "Traefik passes on the X-Forwarded headers that anyone sends",
    impact: "Traefik tells the app a visitor's address, and whether they came over HTTPS, in headers such as \
             `X-Forwarded-For`, `X-Real-Ip`, and `X-Forwarded-Proto`. Here it keeps the ones a visitor wrote, so \
             whoever connects to it can give any address as theirs, and get past a limit on sign-in attempts, a list \
             of addresses let in, or a log.",
    fix: "Remove `forwardedHeaders.insecure`. When a proxy of yours stands in front of Traefik, write that proxy's own \
          addresses in `forwardedHeaders.trustedIPs`, and no range that others can be in.",
    scope: "Whether a visitor's own X-Forwarded headers are passed on, for",
};

pub const TRAEFIK_PROXY_PROTOCOL: Rule = Rule {
    id: "cv.traefik-proxy-protocol",
    setting: "proxyProtocol.insecure",
    // V15.3.4: proxying components transfer the user's original address using trusted data fields that the end user cannot
    // manipulate. The PROXY protocol's first line is such a field, and is no HTTP header, so V4.1.3 is not cited.
    requirement_ids: &["V15.3.4"],
    cwe: &["CWE-348"],
    severity: Severity::Medium,
    title: "Traefik takes a visitor's address from whoever connects",
    impact: "With the PROXY protocol, a load balancer says ahead of each connection whose it is. Here Traefik believes \
             that from anyone, so whoever connects to it can give any address as theirs, one that Traefik trusts for \
             other things among them.",
    fix: "Replace `proxyProtocol.insecure` with `proxyProtocol.trustedIPs`, and write your load balancer's own addresses \
          in it.",
    scope: "Whether a visitor's address is taken from anyone who connects, for",
};

/// What one entry point believes, the worst last.
enum Believes {
    Nobody(Option<(String, usize)>),
    Unsure(String),
    Anyone(String, usize),
}

/// Whether a range of addresses holds every one, or half of them.
fn everyone(range: &str) -> bool {
    range
        .rsplit_once('/')
        .is_some_and(|(_, bits)| matches!(bits.trim(), "0" | "1"))
}

fn believes(source: &Source, entry: &str, part: &str) -> Believes {
    let of_it = |last| ["entryPoints", entry, part, last];
    let insecure = source.last(&of_it("insecure"));
    let trusted = source.list(&of_it("trustedIPs"));
    let place = |line: usize| format!("{} line {line}", source.file);
    let anyone = match insecure {
        Some(s) if s.flag() == Some(true) => Some(("true".to_owned(), s.line)),
        _ => trusted.iter().find_map(|(range, line)| {
            let range = range.as_deref().filter(|range| everyone(range))?;
            Some((format!("`trustedIPs` holding {range}"), *line))
        }),
    };
    if let Some((value, line)) = anyone {
        return match source.last(&["entryPoints", entry, "address"]) {
            Some(address) if only_itself(address) => Believes::Unsure(format!(
                "it is on for the entry point `{entry}`, which only the machine or container Traefik runs in can reach \
                 ({}), and cv does not say who else is let in there",
                place(address.line)
            )),
            _ => Believes::Anyone(format!("{value}, for the entry point `{entry}`"), line),
        };
    }
    if let Some(s) = insecure.filter(|s| s.flag().is_none()) {
        return Believes::Unsure(format!(
            "{} sets it to something cv cannot read as on or off",
            place(s.line)
        ));
    }
    if let Some((first, line)) = trusted.first() {
        let ranges: Vec<&str> = trusted.iter().filter_map(|(r, _)| r.as_deref()).collect();
        return Believes::Unsure(match first {
            Some(_) if ranges.len() == trusted.len() => format!(
                "the entry point `{entry}` believes {} ({}), and cv cannot tell whether each of those is a proxy of \
                 yours that writes this itself, and no visitor",
                ranges.join(", "),
                place(*line)
            ),
            _ => format!(
                "whom the entry point `{entry}` believes is filled in from somewhere else ({})",
                place(*line)
            ),
        });
    }
    Believes::Nobody(insecure.map(|s| ("false".to_owned(), s.line)))
}

/// The Traefiks these settings are for, when each is a compose service that publishes no port: what reaches it then came
/// through something else.
fn behind_another(folder: &Folder, source: &Source) -> Option<String> {
    let runs = |u: &&Unit| match source.from {
        From::Container => {
            u.layer == source.layer
                && u.file == source.file
                && source
                    .service()
                    .is_some_and(|name| u.name == format!("compose service `{name}`"))
        }
        _ => u.image.as_deref().is_some_and(is_image),
    };
    let traefiks: Vec<&Unit> = folder.units.iter().filter(runs).collect();
    let closed = |u: &&Unit| {
        u.layer == Layer::Compose
            && u.host_network.is_none()
            && u.published
                .iter()
                .all(|p| p.address == HostAddress::Loopback)
    };
    let first = traefiks.first()?;
    traefiks.iter().all(closed).then(|| {
        format!(
            "{} in {} publishes no port to others, so requests reach it through something else, and cv cannot tell \
             whether that writes this itself",
            first.name, first.file
        )
    })
}

/// What the entry points of one Traefik believe together: the worst of them, and nothing when none is written.
fn together(folder: &Folder, source: &Source, part: &str) -> Option<(Outcome, usize)> {
    let mut off = None;
    let mut unsure = None;
    for entry in source.names(&["entryPoints"]) {
        match believes(source, entry, part) {
            Believes::Anyone(value, line) => {
                let outcome = match behind_another(folder, source) {
                    Some(why) => unknown(format!("it is {value}, and {why}")),
                    None => Outcome::SetUnsafe {
                        value,
                        at: at(source, line),
                    },
                };
                return Some((outcome, line));
            }
            Believes::Unsure(why) => {
                unsure.get_or_insert((unknown(why), source.line));
            }
            Believes::Nobody(Some((value, line))) => {
                off.get_or_insert((
                    Outcome::SetSafe {
                        value,
                        at: at(source, line),
                    },
                    line,
                ));
            }
            Believes::Nobody(None) => {}
        }
    }
    unsure.or(off)
}

pub fn forwarded_headers(folder: &Folder, table: &Table) -> Vec<Assessed> {
    let id = "traefik.forwarded_headers_insecure";
    folder
        .traefik
        .iter()
        .filter(|source| source.starts_traefik())
        .map(|source| {
            let (outcome, line) = together(folder, source, "forwardedHeaders")
                .unwrap_or_else(|| (off_since_two(folder, table, source, id), source.line));
            assessed(
                &TRAEFIK_FORWARDED_HEADERS,
                source,
                line,
                source.name.clone(),
                outcome,
            )
        })
        .collect()
}

/// Nothing is said of a Traefik that does not use the PROXY protocol, and nothing for one that does: Traefik with
/// `insecure: false` and no `trustedIPs` does not start.
pub fn proxy_protocol(folder: &Folder) -> Vec<Assessed> {
    folder
        .traefik
        .iter()
        .filter(|source| source.starts_traefik())
        .filter_map(|source| {
            let (outcome, line) = together(folder, source, "proxyProtocol")?;
            if matches!(outcome, Outcome::SetSafe { .. }) {
                return None;
            }
            let unit = source.name.clone();
            Some(assessed(
                &TRAEFIK_PROXY_PROTOCOL,
                source,
                line,
                unit,
                outcome,
            ))
        })
        .collect()
}
