//! The joins between layers (backlog 0733, ADR-157 part 5): findings that need two layers read together, each made only
//! where both were read, and not assessed, never passed, where either is missing.
//!
//! What ties the layers is a compose service's `build:` context: the Django settings under it are the code that
//! service runs. Nothing else ties a deployment file to the code with certainty (a Kubernetes image is named by
//! whatever builds it, outside the files), so a Django app with no compose service that builds it is not assessed.
//!
//! - [`PROXY_HEADER_OPEN_PORT`]: Django trusts `X-Forwarded-Proto` (`SECURE_PROXY_SSL_HEADER`) while the service that
//!   runs it publishes a port on the host's addresses, where a client goes around any proxy and sets the header itself.
//! - [`SECRET_KEY_FALLBACK`]: `SECRET_KEY` falls back to a value written in the settings, and no layer that runs the app
//!   sets the variable it reads.
//! - [`IDENTITY_HEADER_OPEN_PORT`]: `stackvet.toml` says a proxy names who is signed in, in a header (ADR-171), while
//!   a compose service built from the folder publishes a port on the host's addresses, where a client goes around
//!   the proxy and writes the header itself (backlog 0821). Its tie is looser than Django's and it says so: any
//!   service built from the folder runs the app's code, and with several, none is singled out.
//!
//! Read from Django's own documentation source on 9 December 2026 (`docs/ref/settings.txt`): `SECURE_PROXY_SSL_HEADER`
//! is to be set "only ... if you control your proxy or have some other guarantee that it sets/strips this header", and
//! a known `SECRET_KEY` "defeats many of Django's security protections".

use crate::Folder;
use crate::outcome::{Assessed, Outcome, Place, Rule};
use crate::rules::assignments;
use crate::unit::{HostAddress, Layer, Unit};
use sv_core::Severity;

pub const PROXY_HEADER_OPEN_PORT: Rule = Rule {
    id: "cv.django-proxy-header-open-port",
    setting: "SECURE_PROXY_SSL_HEADER",
    // V4.1.3: a header set by an intermediary layer (it names X-Forwarded-*) cannot be overridden by the end user.
    requirement_ids: &["V4.1.3"],
    cwe: &["CWE-348"],
    severity: Severity::Medium,
    title: "Django trusts X-Forwarded-Proto while its port is open to anyone who can reach the host",
    impact: "A client that reaches the published port goes around any proxy in front and can send \
             `X-Forwarded-Proto: https` over plain HTTP. Django then takes the request for HTTPS, which its CSRF \
             protection and the app's own checks rely on.",
    fix: "Publish the app's port only on the host itself (`127.0.0.1:8000:8000`), or not at all, and let only the \
          proxy reach it; or remove SECURE_PROXY_SSL_HEADER if nothing in front sets the header.",
    scope: "Whether the header Django trusts can come only from its proxy, for",
};

pub const SECRET_KEY_FALLBACK: Rule = Rule {
    id: "cv.django-secret-key-fallback",
    setting: "SECRET_KEY",
    // V13.3.1: secrets are kept in a secrets management solution, and "must not be included in application source
    // code".
    requirement_ids: &["V13.3.1"],
    cwe: &["CWE-798"],
    severity: Severity::High,
    title: "Django runs with the SECRET_KEY written in its settings, because nothing sets the variable",
    impact: "Anyone who can read the code knows the key that signs the app's sessions, password-reset links, and \
             signed values, so they can forge them.",
    fix: "Set the variable where the app runs (the compose service's `environment`, or a secret it reads), and \
          remove the value written in the settings, so the app refuses to start without one.",
    scope: "Where Django's SECRET_KEY comes from, for",
};

/// Decided in `passed_on.rs`: what `stackvet.toml` names, and the nginx or Caddy file in the folder.
pub const IDENTITY_HEADER_PASSED_ON: Rule = Rule {
    id: "cv.identity-header-passed-on",
    setting: "the header that names who is signed in",
    // V4.1.3: a header the application uses and an intermediary layer sets cannot be overridden by the end user. Its
    // own examples include X-User-ID.
    requirement_ids: &["V4.1.3"],
    cwe: &["CWE-290"],
    severity: Severity::High,
    title: "The proxy passes on a visitor's own copy of the header that says who is signed in",
    impact: "The app takes who is signed in from this header. A visitor who sends it with somebody else's name in it \
             is taken for that person.",
    fix: "Set the header in every place that sends requests to the app. In nginx, write `proxy_set_header` for it \
          beside `proxy_pass`, since a block that sets any header drops those set above it. In Caddy, write \
          `header_up` for it inside `reverse_proxy`, or `request_header` with a `-` before its name ahead of whatever \
          signs people in. In Traefik, name it in `authResponseHeaders` of the `forwardAuth` middleware, and give that \
          middleware to every route that leads to the app.",
    scope: "Whether the proxy sets the header that names who is signed in, for",
};

pub const IDENTITY_HEADER_OPEN_PORT: Rule = Rule {
    id: "cv.identity-header-open-port",
    setting: "the header that names who is signed in",
    // V4.1.3: a header the application uses and an intermediary layer sets cannot be overridden by the end user. Its
    // own examples include X-User-ID.
    requirement_ids: &["V4.1.3"],
    cwe: &["CWE-290"],
    severity: Severity::High,
    title: "The app takes who is signed in from a header, while its port is open to anyone who can reach the host",
    impact: "A client that reaches the published port goes around the proxy that signs people in, and can write the \
             header itself with anyone's name in it. The app then takes the request for that person's.",
    fix: "Publish the app's port only on the host itself (`127.0.0.1:8000:8000`), or not at all, so that only the \
          proxy reaches it.",
    scope: "Whether the header that names who is signed in can come only from the proxy, for",
};

pub const FLEXIBLE_UNDER_HSTS: Rule = Rule {
    id: "cv.cloudflare-flexible-under-django-hsts",
    setting: "SECURE_HSTS_SECONDS",
    // No requirement of its own: the plain-HTTP connection is cv.cloudflare-origin-unencrypted's finding, against V12.3.1,
    // on the same zone. This join says what it means for the app: the browser is promised what the last leg does not
    // keep. Citing V12.3.1 again would count one connection twice.
    requirement_ids: &[],
    cwe: &["CWE-319"],
    severity: Severity::Medium,
    title: "Django promises browsers HTTPS all the way, while Cloudflare reaches it over plain HTTP",
    impact: "Django sends HSTS because it takes Cloudflare's `X-Forwarded-Proto: https` for an encrypted request, so \
             browsers are told the site is encrypted end to end. Under Flexible, the leg from Cloudflare to the app is \
             plain HTTP, and the session cookies and everything else cross it readable.",
    fix: "Give the app's server a certificate (Cloudflare's free Origin CA certificate will do) and set the zone's \
          SSL/TLS mode to Full (strict).",
    scope: "Whether the HSTS Django sends is kept to the app, for",
};

/// What a Cloudflare zone sends requests on to, as `cv live cloudflare` read it, in words this crate can hold without
/// knowing Cloudflare's types.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Behind {
    /// This many proxied records send requests on to a server.
    Servers(usize),
    /// None does: the mode guards no connection.
    Nothing,
    /// Not known, and why.
    NotKnown(String),
}

/// Join 3 (backlog 0733): the zone's SSL/TLS mode is Flexible, a proxied record sends requests on to a server, and the
/// Django settings in the folder the owner names with `--app` send HSTS through it, which they do only when
/// `SECURE_PROXY_SSL_HEADER` takes Cloudflare's `X-Forwarded-Proto: https` for HTTPS. The owner's `--app` is the tie:
/// nothing in either layer says which app a zone serves. Any one side read and safe settles it (no finding); any side
/// not read leaves it not assessed.
pub fn flexible_under_hsts(
    folder: &Folder,
    zone: &str,
    mode: Option<&str>,
    behind: &Behind,
) -> Assessed {
    let rule = &FLEXIBLE_UNDER_HSTS;
    let first = folder
        .django_settings
        .first()
        .map(|(f, _)| f.clone())
        .unwrap_or_default();
    let mut assessed = Assessed {
        rule_id: rule.id,
        setting: rule.setting,
        unit: if first.is_empty() {
            format!("the app given with --app, behind {zone}")
        } else {
            format!("the Django settings in {first}, behind {zone}")
        },
        unit_at: settings_place(&first, 1),
        outcome: unknown(""),
        reported_by: None,
    };
    if first.is_empty() {
        assessed.outcome = unknown(
            "no Django settings module (`settings.py`, or a `settings` folder) was found in the folder given with \
             --app, so whether the app sends HSTS was not read",
        );
        return assessed;
    }
    let mut holds: Option<(String, Place)> = None;
    let mut not_known: Vec<String> = Vec::new();
    let zone_at = Place {
        file: zone.to_owned(),
        line: 1,
        layer: Layer::CloudflareZone,
    };

    match mode {
        Some("flexible") => {}
        Some(other) => {
            holds.get_or_insert((
                format!("{zone}'s SSL/TLS mode is `{other}`, not Flexible"),
                zone_at.clone(),
            ));
        }
        None => not_known.push(format!("{zone}'s SSL/TLS mode was not read")),
    }
    match behind {
        Behind::Servers(_) => {}
        Behind::Nothing => {
            holds.get_or_insert((
                format!("no proxied DNS record of {zone} sends requests on to a server, so there is no plain leg"),
                zone_at.clone(),
            ));
        }
        Behind::NotKnown(why) => not_known.push(format!(
            "whether {zone} sends requests on to a server: {why}"
        )),
    }
    let hsts = match one_assignment(folder, "SECURE_HSTS_SECONDS") {
        Err(why) => {
            not_known.push(why);
            None
        }
        Ok(None) => {
            holds.get_or_insert((
                "SECURE_HSTS_SECONDS is not set, so Django sends no HSTS".to_owned(),
                settings_place(&first, 1),
            ));
            None
        }
        Ok(Some((file, line, value))) => {
            match value.replace('_', "").parse::<u64>() {
                Ok(0) => {
                    holds.get_or_insert((
                    format!("SECURE_HSTS_SECONDS is 0 in {file} line {line}, so Django sends no HSTS"),
                    settings_place(file, line),
                ));
                    None
                }
                Ok(_) => Some((file, line, value)),
                Err(_) => {
                    not_known.push(format!(
                    "SECURE_HSTS_SECONDS is set in {file} line {line} to `{value}`, whose value is decided when the \
                     app starts"
                ));
                    None
                }
            }
        }
    };
    let proxy = match one_assignment(folder, "SECURE_PROXY_SSL_HEADER") {
        Err(why) => {
            not_known.push(why);
            None
        }
        Ok(None) => {
            holds.get_or_insert((
                "SECURE_PROXY_SSL_HEADER is not set, so Django sees Flexible's plain HTTP as plain and sends no HSTS"
                    .to_owned(),
                settings_place(&first, 1),
            ));
            None
        }
        Ok(Some((file, line, value))) if value == "None" => {
            holds.get_or_insert((
                format!(
                    "SECURE_PROXY_SSL_HEADER is None in {file} line {line}, so Django sees Flexible's plain HTTP as \
                     plain and sends no HSTS"
                ),
                settings_place(file, line),
            ));
            None
        }
        Ok(Some((file, line, value))) if value.starts_with('(') || value.starts_with('[') => {
            Some((file, line))
        }
        Ok(Some((file, line, value))) => {
            not_known.push(format!(
                "SECURE_PROXY_SSL_HEADER is set in {file} line {line} to `{value}`, whose value is decided when the \
                 app starts"
            ));
            None
        }
    };
    assessed.outcome = if let Some((said, at)) = holds {
        Outcome::JoinHolds { said, at }
    } else if !not_known.is_empty() {
        unknown(not_known.join("; "))
    } else if let (Some((hfile, hline, hvalue)), Some((pfile, pline)), Behind::Servers(n)) =
        (hsts, proxy, behind)
    {
        Outcome::Joined {
            found: format!(
                "{zone}'s SSL/TLS mode is Flexible, with {n} proxied DNS record{} to a server, and Django sends HSTS \
                 (SECURE_HSTS_SECONDS = {hvalue}, {hfile} line {hline}) because SECURE_PROXY_SSL_HEADER ({pfile} line \
                 {pline}) takes Cloudflare's `X-Forwarded-Proto: https` for an encrypted request",
                if *n == 1 { "" } else { "s" }
            ),
            at: settings_place(hfile, hline),
        }
    } else {
        unknown("the join's sides were not all read")
    };
    assessed
}

fn unknown(why: impl Into<String>) -> Outcome {
    Outcome::Unknown { why: why.into() }
}

fn settings_place(file: &str, line: usize) -> Place {
    Place {
        file: file.to_owned(),
        line,
        layer: Layer::DjangoSettings,
    }
}

fn compose_place(u: &Unit, line: usize) -> Place {
    Place {
        file: u.file.clone(),
        line,
        layer: Layer::Compose,
    }
}

/// The compose services built from a context that holds this settings file: the services that run its code.
fn running<'a>(folder: &'a Folder, settings_file: &str) -> Vec<&'a Unit> {
    folder
        .units
        .iter()
        .filter(|u| u.layer == Layer::Compose)
        .filter(|u| {
            u.build.as_ref().is_some_and(|b| {
                b.context.is_empty() || settings_file.starts_with(&format!("{}/", b.context))
            })
        })
        .collect()
}

/// The one assignment of `name` across the settings, or why there is not one to judge: none (`Ok(None)`), or several
/// that differ, of which the one the app runs with is chosen by `DJANGO_SETTINGS_MODULE` when it starts.
fn one_assignment<'a>(
    folder: &'a Folder,
    name: &str,
) -> Result<Option<(&'a str, usize, String)>, String> {
    let found = assignments(folder, name);
    match found.as_slice() {
        [] => Ok(None),
        [(file, line, value), rest @ ..] if rest.iter().all(|(_, _, v)| v == value) => {
            Ok(Some((file, *line, value.clone())))
        }
        _ => Err(format!(
            "{name} is set {} times across the settings, to different values, and which of them the app runs with \
             is chosen when it starts",
            found.len()
        )),
    }
}

fn not_tied(rule: &'static Rule, file: &str, line: usize) -> Vec<Assessed> {
    vec![Assessed {
        rule_id: rule.id,
        setting: rule.setting,
        unit: format!("the Django settings in {file}"),
        unit_at: settings_place(file, line),
        outcome: unknown(
            "no compose service read here is built from the folder that holds these settings, so how the app is \
             run, and what is in front of it, was not read",
        ),
        reported_by: None,
    }]
}

fn for_service(rule: &'static Rule, u: &Unit, outcome: Outcome) -> Assessed {
    Assessed {
        rule_id: rule.id,
        setting: rule.setting,
        unit: u.describe(),
        unit_at: compose_place(u, u.line),
        outcome,
        reported_by: None,
    }
}

/// Join 1. Nothing to join where Django trusts no header: `SECURE_PROXY_SSL_HEADER` unset, or `None`.
pub fn proxy_header_open_port(folder: &Folder) -> Vec<Assessed> {
    let rule = &PROXY_HEADER_OPEN_PORT;
    let (file, line, value) = match one_assignment(folder, rule.setting) {
        Ok(Some(found)) => found,
        Ok(None) => return Vec::new(),
        Err(why) => {
            let Some((file, _)) = folder.django_settings.first() else {
                return Vec::new();
            };
            return vec![Assessed {
                rule_id: rule.id,
                setting: rule.setting,
                unit: format!("the Django settings in {file}"),
                unit_at: settings_place(file, 1),
                outcome: unknown(why),
                reported_by: None,
            }];
        }
    };
    if value == "None" {
        return Vec::new();
    }
    let services = running(folder, file);
    if services.is_empty() {
        return not_tied(rule, file, line);
    }
    let trusted = value.starts_with('(') || value.starts_with('[');
    services
        .into_iter()
        .map(|u| {
            let outcome = if !trusted {
                unknown(format!(
                    "SECURE_PROXY_SSL_HEADER is set in {file} line {line} to `{value}`, whose value is decided when \
                     the app starts"
                ))
            } else if u.host_network.is_some() {
                unknown(
                    "it shares the host's network (`network_mode: host`), so whether its port is open to others \
                     depends on the address the app listens on, which cv does not read",
                )
            } else if let Some(p) = u
                .published
                .iter()
                .find(|p| matches!(p.address, HostAddress::All | HostAddress::Named(_)))
            {
                Outcome::Joined {
                    found: format!(
                        "SECURE_PROXY_SSL_HEADER set in {file} line {line}, and `ports: {}` published on {}",
                        p.written,
                        match &p.address {
                            HostAddress::Named(ip) => format!("the host's address {ip}"),
                            _ => "every address the host has".to_owned(),
                        }
                    ),
                    at: compose_place(u, p.line),
                }
            } else if let Some(p) = u
                .published
                .iter()
                .find(|p| matches!(p.address, HostAddress::Unread(_)))
            {
                unknown(format!(
                    "its port `{}` is written with a variable, so the address it is published on is decided when \
                     compose runs",
                    p.written
                ))
            } else {
                Outcome::JoinHolds {
                    said: if u.published.is_empty() {
                        "no port published on the host".to_owned()
                    } else {
                        "its ports published only on the host itself".to_owned()
                    },
                    at: compose_place(u, u.line),
                }
            };
            for_service(rule, u, outcome)
        })
        .collect()
}

/// Join 4 (backlog 0821). Nothing to join where `stackvet.toml` names no header a proxy signs people in with.
///
/// Two things are said. The first is each compose service built from the folder, which is what ties a service to
/// the app here: with one, a port open to more than the host itself is a finding; with several, `cv` cannot tell
/// which of them reads the header, so an open port is named and not assessed. The second is always not assessed:
/// the proxy itself, which no rule here reads, and which for some (Tailscale Serve) is in no file at all.
pub fn identity_header_open_port(folder: &Folder) -> Vec<Assessed> {
    let rule = &IDENTITY_HEADER_OPEN_PORT;
    let Some(declared) = &folder.declared.identity_header else {
        return Vec::new();
    };
    let (file, header) = (&declared.file, &declared.header);
    let manifest = Place {
        file: file.clone(),
        line: 1,
        layer: Layer::Manifest,
    };
    let built: Vec<&Unit> = folder
        .units
        .iter()
        .filter(|u| u.layer == Layer::Compose && u.build.is_some())
        .collect();
    let mut out: Vec<Assessed> = Vec::new();
    if built.is_empty() {
        out.push(Assessed {
            rule_id: rule.id,
            setting: rule.setting,
            unit: format!("the app {file} describes"),
            unit_at: manifest.clone(),
            outcome: unknown(
                "no compose service read here is built from this folder, so which ports the app is published on \
                 was not read",
            ),
            reported_by: None,
        });
    }
    let several = built.len() > 1;
    for u in &built {
        let open = u
            .published
            .iter()
            .find(|p| matches!(p.address, HostAddress::All | HostAddress::Named(_)));
        let outcome = if u.host_network.is_some() {
            unknown(
                "it shares the host's network (`network_mode: host`), so whether its port is open to others \
                 depends on the address the app listens on, which cv does not read",
            )
        } else if let Some(p) = open {
            let on = match &p.address {
                HostAddress::Named(ip) => format!("the host's address {ip}"),
                _ => "every address the host has".to_owned(),
            };
            if several {
                unknown(format!(
                    "{} compose services are built from this folder, and cv cannot tell which of them reads \
                     `{header}`. This one publishes `ports: {}` on {on}: if it is the one, a client that reaches \
                     that port goes around the proxy and writes the header itself",
                    built.len(),
                    p.written
                ))
            } else {
                Outcome::Joined {
                    found: format!(
                        "{file} says a proxy names who is signed in, in `{header}`, and `ports: {}` is published \
                         on {on}",
                        p.written
                    ),
                    at: compose_place(u, p.line),
                }
            }
        } else if let Some(p) = u
            .published
            .iter()
            .find(|p| matches!(p.address, HostAddress::Unread(_)))
        {
            unknown(format!(
                "its port `{}` is written with a variable, so the address it is published on is decided when \
                 compose runs",
                p.written
            ))
        } else {
            Outcome::JoinHolds {
                said: if u.published.is_empty() {
                    "no port published on the host".to_owned()
                } else {
                    "its ports published only on the host itself".to_owned()
                },
                at: compose_place(u, u.line),
            }
        };
        out.push(for_service(rule, u, outcome));
    }
    out.push(Assessed {
        rule_id: rule.id,
        setting: rule.setting,
        unit: "the proxy in front of the app".to_owned(),
        unit_at: manifest,
        outcome: unknown(proxy_not_read(folder, file, header)),
        reported_by: None,
    });
    out
}

/// Why the proxy itself is not assessed, naming what `cv` did read of one. A compose file shows one way to the app.
/// It does not show the others (another program on the host, the host's own network), nor what the proxy does with
/// a header of that name a client sends, and both decide whether the header can be forged.
fn proxy_not_read(folder: &Folder, file: &str, header: &str) -> String {
    let read: Vec<&str> = folder
        .read
        .iter()
        .filter(|(layer, _)| matches!(layer, Layer::Nginx | Layer::Caddyfile))
        .map(|(_, f)| f.as_str())
        .collect();
    let of_the_proxy = if read.is_empty() {
        "What that proxy is, and how it is set up, is in no file cv read".to_owned()
    } else {
        format!(
            "cv read {}, and says on a line of its own what that does with the header",
            read.join(", ")
        )
    };
    let what_it_does = if read.is_empty() {
        format!("the proxy takes out a `{header}` a client sends before it adds its own")
    } else {
        format!("anything else in front of the app takes out a `{header}` a client sends")
    };
    // Tailscale Serve adds headers of this name, and its setup is the state of a command, which is why this was
    // asked for (backlog 0821). Only where to look is said: what Serve does with the header is Tailscale's to say.
    let where_to_look = if header.to_ascii_lowercase().starts_with("tailscale-") {
        " Tailscale Serve keeps its setup as the state of a command, not in a file: `tailscale serve status` prints it."
    } else {
        ""
    };
    format!(
        "{file} says a proxy in front of the app names who is signed in, in `{header}`. {of_the_proxy}, so two \
         things were not examined: whether anything but that proxy can reach the app by a way the compose file does \
         not show, and whether {what_it_does}.{where_to_look}"
    )
}

/// `os.environ.get("NAME", "fallback")` or `os.getenv("NAME", "fallback")`, with both written as plain string
/// literals: the variable's name, and whether the fallback is a value (an empty one is not: Django refuses to start
/// with an empty key). Any other form is not this join.
pub fn fallback_read(value: &str) -> Option<String> {
    let args = ["os.environ.get(", "environ.get(", "os.getenv(", "getenv("]
        .iter()
        .find_map(|p| value.strip_prefix(p))?;
    let (name, rest) = string_literal(args.trim_start())?;
    let rest = rest.trim_start().strip_prefix(',')?.trim_start();
    let (fallback, rest) = string_literal(rest)?;
    rest.trim_start().starts_with(')').then_some(())?;
    (!fallback.is_empty() && !name.is_empty()).then_some(name)
}

fn string_literal(text: &str) -> Option<(String, &str)> {
    let quote = text.chars().next().filter(|c| *c == '"' || *c == '\'')?;
    let (inner, after) = text.strip_prefix(quote)?.split_once(quote)?;
    (!inner.contains('\\')).then(|| (inner.to_owned(), after))
}

/// Join 2. Nothing to join where `SECRET_KEY` has no fallback written in the settings: the app then refuses to start
/// without the variable, or the key is written there outright, which `sv`'s secret checks find.
pub fn secret_key_fallback(folder: &Folder) -> Vec<Assessed> {
    let rule = &SECRET_KEY_FALLBACK;
    let Ok(Some((file, line, value))) = one_assignment(folder, rule.setting) else {
        return Vec::new();
    };
    let Some(name) = fallback_read(&value) else {
        return Vec::new();
    };
    let services = running(folder, file);
    if services.is_empty() {
        return not_tied(rule, file, line);
    }
    services
        .into_iter()
        .map(|u| {
            let outcome = match u.env(&name) {
                Some(var) => match &var.value {
                    Some(v) if !v.contains('$') => Outcome::JoinHolds {
                        said: format!("{name} set in the compose service"),
                        at: compose_place(u, var.line),
                    },
                    Some(_) => unknown(format!(
                        "{name} is set from a variable compose fills in from the shell, so whether it has a value \
                         is decided when compose runs"
                    )),
                    None => unknown(format!(
                        "{name} is passed through from the shell compose runs in, so whether it has a value is \
                         decided there"
                    )),
                },
                None => match (&u.env_elsewhere, u.build.as_ref()) {
                    (Some(elsewhere), _) => unknown(format!(
                        "{name} may come from {elsewhere}, which cv does not read"
                    )),
                    (None, Some(build)) => match folder.dockerfile(&build.dockerfile) {
                        None => unknown(format!(
                            "it is built from {}, which cv could not read, so whether it sets {name} is not known",
                            build.dockerfile
                        )),
                        Some(d) => match crate::dockerfile::effective(&d.stages).env(&name) {
                            Some((setting, _)) => Outcome::JoinHolds {
                                said: format!("{name} set by `ENV` in {}", d.file),
                                at: Place {
                                    file: d.file.clone(),
                                    line: setting.line,
                                    layer: Layer::Dockerfile,
                                },
                            },
                            None => Outcome::Joined {
                                found: format!(
                                    "{name} set by no layer that runs it, so the value written in {file} line \
                                     {line} is used"
                                ),
                                at: settings_place(file, line),
                            },
                        },
                    },
                    (None, None) => unknown("it names no build"),
                },
            };
            for_service(rule, u, outcome)
        })
        .collect()
}
