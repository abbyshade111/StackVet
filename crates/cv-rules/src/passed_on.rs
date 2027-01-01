//! Whether the nginx, Caddy, or Traefik settings in the folder let a visitor write the header an app takes sign-in from
//! (backlogs 0965 and 1060). `stackvet.toml` names the header (ADR-171); a proxy passes a visitor's own headers on unless it is told not
//! to, so each place that sends requests to the app has to set it, or take it out.
//!
//! This file holds the rule and what is said of the places; `passed_on_nginx.rs`, `passed_on_caddy.rs`, and
//! `passed_on_traefik.rs` find them.
//! A place is judged only when what it sends to is the app as far as the files say: another program behind the same
//! proxy is not asked, and where the two cannot be told apart nothing is said for or against.

use crate::Folder;
use crate::joins::IDENTITY_HEADER_PASSED_ON;
use crate::outcome::{Assessed, Outcome, Place};
use crate::unit::Layer;
use std::collections::HashMap;

/// What a place that sends requests on does with the header.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum State {
    /// Nothing sets it, so what a visitor sent goes on. With what is worth adding, or nothing.
    Passed(String),
    /// Set to something a visitor does not choose, or taken out.
    Set(Written),
    /// Set from something the visitor sent.
    Visitor(Written),
    Unsure(String),
}

/// A line that sets the header, and to what.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Written {
    pub value: String,
    pub file: String,
    pub line: usize,
}

/// A place that sends requests on.
#[derive(Debug, Clone)]
pub struct Sent {
    pub file: String,
    pub line: usize,
    pub to: To,
    pub state: State,
}

/// Where requests are sent: the address as a person reads it, and what is there.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct To {
    pub address: String,
    pub kind: Kind,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// A compose service built from this folder, or the one program in Kubernetes here that is none of the well-known
    /// ones.
    App,
    /// A compose service run from an image, or a well-known program in Kubernetes.
    Another,
    /// What signs people in, by its name, or since the proxy asks it.
    SignIn,
    Unknown,
    /// No place at all: a file that is brought in, is not in the folder, and may hold one.
    NotShown,
}

/// Programs that sign people in for a proxy, by how their hosts are named.
const SIGN_IN: [&str; 7] = [
    "oauth2-proxy",
    "oauth2_proxy",
    "authelia",
    "authentik",
    "vouch",
    "pomerium",
    "keycloak",
];

/// Whether a host, or an image, is named like a program that signs people in.
pub fn signs_in(name: &str) -> bool {
    SIGN_IN.iter().any(|own| name.contains(own))
}

/// Headers whose names another company's proxy gives them. One in front of nginx, Caddy, or Traefik sets it, and passing it on is
/// then right, so what is in the file settles nothing.
const NAMED_BY_OTHERS: [(&str, &str); 7] = [
    ("tailscale-", "Tailscale Serve"),
    ("cf-access-", "Cloudflare Access"),
    ("x-goog-authenticated-", "Google's Identity-Aware Proxy"),
    ("x-goog-iap-", "Google's Identity-Aware Proxy"),
    ("x-amzn-oidc-", "an Amazon load balancer"),
    ("x-ms-client-principal", "Azure App Service"),
    ("x-pomerium-", "Pomerium"),
];

pub fn named_by_another(header: &str) -> Option<&'static str> {
    let lower = header.to_ascii_lowercase().replace('_', "-");
    NAMED_BY_OTHERS
        .iter()
        .find(|(start, _)| lower.starts_with(start))
        .map(|(_, who)| *who)
}

/// The host and port of `http://web:8000/path`. `None` for a socket or one a variable fills in.
fn host_and_port(written: &str) -> Option<(String, String)> {
    if written.contains(['$', '{']) || written.starts_with("unix") {
        return None;
    }
    let (scheme, rest) = written.split_once("://").unwrap_or(("http", written));
    let rest = rest.split('/').next().unwrap_or(rest);
    let (host, port) = match rest.rsplit_once(':') {
        Some((host, port)) if !port.contains(']') => (host, port),
        _ if scheme == "https" => (rest, "443"),
        _ => (rest, "80"),
    };
    let host = match host {
        "localhost" | "[::1]" | "" => "127.0.0.1",
        other => other,
    };
    Some((host.to_ascii_lowercase(), port.to_owned()))
}

/// What is at these addresses, which one place sends to.
pub fn to(folder: &Folder, written: &[String]) -> To {
    let mut addresses = Vec::new();
    let mut kinds = Vec::new();
    for one in written {
        let Some((host, port)) = host_and_port(one) else {
            addresses.push(one.clone());
            kinds.push(Kind::Unknown);
            continue;
        };
        let service = folder
            .units
            .iter()
            .find(|u| u.layer == Layer::Compose && u.name == format!("compose service `{host}`"));
        kinds.push(match service {
            Some(u) if u.build.is_some() => Kind::App,
            _ if port == "4180" || signs_in(&host) => Kind::SignIn,
            Some(_) => Kind::Another,
            None => Kind::Unknown,
        });
        addresses.push(format!("{host}:{port}"));
    }
    addresses.sort();
    addresses.dedup();
    let first = kinds.first().copied().unwrap_or(Kind::Unknown);
    To {
        address: addresses.join(", "),
        kind: if kinds.contains(&Kind::App) {
            Kind::App
        } else if kinds.iter().all(|k| *k == first) {
            first
        } else {
            Kind::Unknown
        },
    }
}

impl State {
    fn mentions(&self) -> bool {
        matches!(self, State::Set(_) | State::Visitor(_))
    }
}

/// What all the places say together: a finding where one lets a visitor write the header, a credit only when every one
/// that may send to the app sets it, and otherwise what could not be told.
pub fn settle(sent: &[Sent], manifest: &str, header: &str, layer: Layer) -> Outcome {
    let unknown = |why: String| Outcome::Unknown { why };
    let mut sets: HashMap<&str, &Sent> = HashMap::new();
    for s in sent.iter().filter(|s| s.state.mentions()) {
        sets.entry(&s.to.address).or_insert(s);
    }
    let set_for = |to: &To| sets.get(to.address.as_str());
    let app_named = sent.iter().any(|s| s.to.kind == Kind::App);
    // A sign-in program, and beside an app known by its name another program, are asked nothing unless they are sent
    // the header.
    let asked: Vec<&Sent> = sent
        .iter()
        .filter(|s| match s.to.kind {
            Kind::App | Kind::Unknown | Kind::NotShown => true,
            Kind::SignIn => set_for(&s.to).is_some(),
            Kind::Another => !app_named || set_for(&s.to).is_some(),
        })
        .collect();
    let mut places: Vec<&To> = asked
        .iter()
        .map(|s| &s.to)
        .filter(|to| to.kind != Kind::NotShown)
        .collect();
    places.sort_by(|a, b| a.address.cmp(&b.address));
    places.dedup();
    let built = places.iter().filter(|t| t.kind == Kind::App).count();

    let mut found: Vec<(&str, usize, String)> = Vec::new();
    let mut unsure: Vec<String> = Vec::new();
    for s in &asked {
        let at = format!("{} line {}", s.file, s.line);
        match &s.state {
            State::Set(_) => {}
            // What signs people in reads its own names, so what reaches it is no finding, and settles nothing.
            State::Visitor(_) | State::Passed(_) if s.to.kind == Kind::SignIn => {
                unsure.push(format!(
                    "{at} sends requests to {}, which signs people in, and cv cannot tell whether it is the app too",
                    s.to.address
                ));
            }
            State::Visitor(w) => found.push((
                &w.file,
                w.line,
                format!(
                    "{} line {} sets `{header}` from `{}`, which the visitor writes",
                    w.file, w.line, w.value
                ),
            )),
            State::Unsure(why) if s.to.kind == Kind::NotShown => unsure.push(why.clone()),
            State::Unsure(why) => unsure.push(format!(
                "{at} sends requests to {}, and {why}",
                s.to.address
            )),
            State::Passed(more) => {
                let known = match s.to.kind {
                    _ if set_for(&s.to).is_some() => true,
                    Kind::App => built == 1,
                    Kind::Unknown => places.len() == 1,
                    Kind::Another | Kind::SignIn | Kind::NotShown => false,
                };
                if known {
                    let other = set_for(&s.to).and_then(|other| match &other.state {
                        State::Set(w) | State::Visitor(w) => Some(format!(
                            ", though {} line {} sets it for requests sent to the same place",
                            w.file, w.line
                        )),
                        State::Passed(_) | State::Unsure(_) => None,
                    });
                    found.push((
                        &s.file,
                        s.line,
                        format!(
                            "{at} sends requests to {} and nothing sets `{header}` for them{more}{}",
                            s.to.address,
                            other.unwrap_or_default()
                        ),
                    ));
                } else {
                    unsure.push(format!(
                        "{at} sends requests to {} with nothing setting `{header}` for them, and cv cannot tell \
                         whether that is the app",
                        s.to.address
                    ));
                }
            }
        }
    }
    found.dedup();
    if let Some(((file, line, first), others)) = found.split_first() {
        let more = match others.len() {
            0 => String::new(),
            n => format!(
                ". So it is in {n} more: {}",
                others
                    .iter()
                    .take(10)
                    .map(|(file, line, _)| format!("{file} line {line}"))
                    .collect::<Vec<_>>()
                    .join(", ")
            ),
        };
        return Outcome::Joined {
            found: format!(
                "{manifest} says a proxy names who is signed in, in `{header}`, and {first}, so a visitor's own copy \
                 reaches the app{more}"
            ),
            at: Place {
                file: (*file).to_owned(),
                line: *line,
                layer,
            },
        };
    }
    if let Some(first) = unsure.first() {
        return unknown(match unsure.len() - 1 {
            0 => first.clone(),
            n => format!("{first}. So it is in {n} more"),
        });
    }
    match asked.first().map(|s| &s.state) {
        Some(State::Set(w)) => Outcome::SetSafe {
            value: if w.value.is_empty() {
                "taken out".to_owned()
            } else {
                w.value.clone()
            },
            at: Place {
                file: w.file.clone(),
                line: w.line,
                layer,
            },
        },
        _ => unknown(format!(
            "it holds no place that cv can tell sends requests to the app, so what it does with `{header}` was not \
             assessed"
        )),
    }
}

pub fn identity_header_passed_on(folder: &Folder) -> Vec<Assessed> {
    let Some(declared) = &folder.declared.identity_header else {
        return Vec::new();
    };
    let mut out = Vec::new();
    let mut add = |unit: String, unit_at: Place, sent: &[Sent]| {
        out.push(Assessed {
            rule_id: IDENTITY_HEADER_PASSED_ON.id,
            setting: IDENTITY_HEADER_PASSED_ON.setting,
            unit,
            outcome: settle(sent, &declared.file, &declared.header, unit_at.layer),
            unit_at,
            reported_by: None,
        });
    };
    if !folder.nginx.is_empty() {
        let (unit, at) = crate::proxies::nginx_unit(folder);
        add(
            unit,
            at,
            &crate::passed_on_nginx::sent(folder, &declared.header),
        );
    }
    for (file, top) in &folder.caddyfiles {
        let at = Place {
            file: file.clone(),
            line: 1,
            layer: Layer::Caddyfile,
        };
        add(
            format!("the Caddyfile {file}"),
            at,
            &crate::passed_on_caddy::sent(folder, file, top, &declared.header),
        );
    }
    // Traefik's routes stand in several places, and are one answer between them.
    let routes = |s: &&crate::traefik::Source| s.starts_traefik() || s.has(&["http", "routers"]);
    if let Some(first) = folder.traefik.iter().find(routes) {
        let at = Place {
            file: first.file.clone(),
            line: first.line,
            layer: first.layer,
        };
        add(
            "Traefik's routes".to_owned(),
            at,
            &crate::passed_on_traefik::sent(folder, &declared.header),
        );
        if let Some(Outcome::Joined { at, .. } | Outcome::SetSafe { at, .. }) =
            out.last_mut().map(|a| &mut a.outcome)
            && let Some(source) = folder.traefik.iter().find(|s| s.file == at.file)
        {
            at.layer = source.layer;
        }
    }
    out
}
