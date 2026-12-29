//! Which outside addresses code uses, and how: given to a request, set as an address, or loaded by a page. Only the host
//! name leaves this file. The rest of an address can hold a password or a key (ADR-185).

use regex::Regex;
use std::sync::LazyLock;

/// How the code uses an address.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum How {
    Asked,
    SetAs,
    Loaded,
}

/// The host of an address, and nothing else of it.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum Host {
    Named(String),
    /// Its first part is put in while the app runs: `${project}.supabase.co` is a site under `supabase.co`.
    Under(String),
    /// Put together while the app runs, or not written as an address is.
    NotShown,
    /// This computer, a private network, or a name kept for examples.
    NotOutside,
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum Found {
    Used {
        /// Counted from 1.
        line: usize,
        how: How,
        host: Host,
        /// The call, the setting's name, or the tag. Never what it was given.
        by: String,
        scheme: String,
    },
    /// An address by itself in text, with nothing beside it that says what it is for.
    Mentioned(String),
}

fn pattern(p: &str) -> Regex {
    Regex::new(p).expect("an address pattern compiles")
}

static ADDRESS: LazyLock<Regex> = LazyLock::new(|| {
    pattern(
        r#"(?i)\b(https?|wss?|postgres(?:ql)?|mysql|mariadb|mongodb(?:\+srv)?|rediss?|amqps?|smtps?|ldaps?|ftps?)(?:\+[a-z0-9]+)?://([^\s"'`<>\\]*)"#,
    )
});
/// A mail or database server is often given with no scheme: `SMTP_HOST = "smtp.sendgrid.net"`.
static HOST_IS: LazyLock<Regex> = LazyLock::new(|| {
    pattern(
        r#"(?i)\b([\w-]*host(?:name)?)["']?\s*(?:=>|:=|[:=])\s*["']([a-z0-9][a-z0-9.-]*\.[a-z]{2,})["']"#,
    )
});

/// What may stand between a call and the address it is given.
static WRAPPER: LazyLock<Regex> = LazyLock::new(|| {
    pattern(
        r"(?:&|\b[frbu]|\br?#+|\bformat!\(|\bfmt\.Sprintf\(|\bnew (?:URL|Request|Uri|URI)\(|\bURI\.create\(|\bUri\.parse\(|\bURI(?:\.parse)?\(|\b[Uu]rl(?:::|\.)[Pp]arse\(|\bString::from\()\s*$",
    )
});
/// A call that sends something to the address it is given, before it or after a method's name.
static REQUEST: LazyLock<Regex> = LazyLock::new(|| {
    pattern(
        r#"(?:^|[^\w$])((?:\$?fetch|ofetch|axios|got|ky|needle|superagent|urlopen|urlretrieve|WebSocket|EventSource|sendBeacon|importScripts|import|file_get_contents|curl_init|create_engine|createClient|createConnection|createPool|connect|MongoClient|from_url|request|requests)|[\w$.:)]*(?:\.|::|->)(?:get|post|put|patch|delete|head|options|request|open|connect|connectAsync|create_engine|from_url|fetch|urlopen|urlretrieve|Get|Post|PostForm|Head|NewRequest|NewRequestWithContext|Dial|Open|GetAsync|PostAsync|PutAsync|DeleteAsync|GetStringAsync|url|uri|baseUrl|sendBeacon))\s*\(\s*(?:[\w.]+\s*,\s*)?(?:["'][A-Za-z]{2,10}["']\s*,\s*|[\w.]*Method[\w.]*\s*,\s*)?$"#,
    )
});
static IMPORTED: LazyLock<Regex> =
    LazyLock::new(|| pattern(r"(?:^|[\s;}])(import|from|@import(?:\s+url\()?)\s*$"));
static SET_AS: LazyLock<Regex> = LazyLock::new(|| {
    pattern(
        r#"([A-Za-z_$][\w$-]*)(?:["'\]]*\)?\s*(?::\s*&?(?:'static\s+)?[\w<>\[\]]{1,30}\s*)?(?:=>|:=|\?\?|\|\||[:=])|["']\s*,)\s*$"#,
    )
});
/// What the name of a setting that holds a service's address ends with.
const AN_ADDRESS: &[&str] = &[
    "url",
    "uri",
    "endpoint",
    "host",
    "issuer",
    "server",
    "dsn",
    "webhook",
    "authority",
    "api",
    "address",
    "registry",
];
/// Words in a setting's name that say it is where a person is sent, or the app's own address.
static A_LINK: LazyLock<Regex> = LazyLock::new(|| {
    pattern(
        r"(?i)(home_?page|docs?_?ur[li]|documentation|help|support|terms|privacy|licen[cs]e|repo|redirect|success|cancel|return|callback|canonical|image|img|avatar|logo|icon|site|app_?ur[li]|public_?ur[li]|front_?end|share|social|profile|link|reference|about|schema|namespace|xmlns|information)",
    )
});
static TAG: LazyLock<Regex> = LazyLock::new(|| {
    pattern(
        r"(?is)^<(script|img|iframe|source|video|audio|embed|object|track|form|link)\b.*\b(?:src|srcset|data|action|poster|href)\s*=\s*\{?\s*$",
    )
});
static LOADS: LazyLock<Regex> = LazyLock::new(|| {
    pattern(
        r#"(?i)\brel\s*=\s*["'{]*[^"'>]*\b(stylesheet|preconnect|dns-prefetch|preload|modulepreload|icon|manifest)\b"#,
    )
});
static COMMAND: LazyLock<Regex> = LazyLock::new(|| pattern(r"\b(curl|wget)\b[^\n|;&]*$"));

/// Where words for a program are kept, and nothing is asked. A request to one of them is still listed.
const NAMESPACES: &[&str] = &[
    "www.w3.org",
    "w3.org",
    "json-schema.org",
    "schemas.xmlsoap.org",
    "schemas.microsoft.com",
    "schemas.openxmlformats.org",
    "schemas.android.com",
    "maven.apache.org",
    "purl.org",
    "ogp.me",
    "schema.org",
    "xmlns.com",
    "xmlns.jcp.org",
    "java.sun.com",
];

/// The longest piece of code before an address that is looked at.
const BEFORE: usize = 400;

pub fn in_text(language: &str, source: &str) -> Vec<Found> {
    let mut out = std::collections::BTreeSet::new();
    let line_of = |at: usize| source[..at].matches('\n').count() + 1;
    let line_start = |at: usize| source[..at].rfind('\n').map_or(0, |i| i + 1);
    let commented = |at: usize| crate::cert_checks::commented(&source[line_start(at)..]);
    for m in ADDRESS.captures_iter(source) {
        let at = m.get(0).expect("a match has its whole").start();
        if commented(at) {
            continue;
        }
        let scheme = m[1].to_ascii_lowercase();
        let host = host_of(&scheme, &m[2]);
        if host == Host::NotOutside {
            continue;
        }
        let used = if language == "shell" {
            (COMMAND.captures(&source[line_start(at)..at])).map(|c| (How::Asked, c[1].to_owned()))
        } else {
            match use_at(source, at) {
                Some(Beside::Use(how, by)) => Some((how, by)),
                // A sentence, a comment after code, or a link for a person.
                Some(Beside::Link) | None => continue,
                Some(Beside::Nothing) => None,
            }
        };
        let a_namespace = matches!(&host, Host::Named(h) if NAMESPACES.contains(&h.as_str()));
        match used {
            Some((how, _)) if a_namespace && how != How::Asked => {}
            Some((how, by)) => {
                out.insert(Found::Used {
                    line: line_of(at),
                    how,
                    host,
                    by,
                    scheme,
                });
            }
            None if a_namespace || language == "shell" => {}
            None => {
                if let Host::Named(host) = host {
                    out.insert(Found::Mentioned(host));
                }
            }
        }
    }
    for m in HOST_IS.captures_iter(source) {
        let name = m.get(1).expect("the pattern has a name");
        if commented(name.start()) {
            continue;
        }
        if let host @ Host::Named(_) = host_of("", &m[2]) {
            out.insert(Found::Used {
                line: line_of(name.start()),
                how: How::SetAs,
                host,
                by: name.as_str().to_owned(),
                scheme: String::new(),
            });
        }
    }
    out.into_iter().collect()
}

enum Beside {
    Use(How, String),
    /// Somewhere a person goes, or the app's own address.
    Link,
    /// The address is a whole piece of text, and nothing says what it is for.
    Nothing,
}

/// What stands before an address that begins a piece of text. `None` when it is in the middle of one, or in none.
fn use_at(source: &str, at: usize) -> Option<Beside> {
    let mut from = at.saturating_sub(BEFORE);
    while !source.is_char_boundary(from) {
        from += 1;
    }
    let text = &source[from..at];
    let mut before = match text.strip_suffix(['"', '\'', '`']) {
        Some(before) => before,
        // `url(https://...)` in a style sheet has no quotes.
        None if text.ends_with("url(") => {
            return Some(Beside::Use(How::Loaded, "url".to_owned()));
        }
        None => return None,
    };
    if let Some(tag) = before.rfind('<').map(|i| &before[i..])
        && !tag.contains('>')
        && tag[1..].starts_with(|c: char| c.is_ascii_alphabetic())
        && before.trim_end().ends_with(['=', '{'])
    {
        let Some(found) = TAG.captures(tag) else {
            return Some(Beside::Link);
        };
        let name = found[1].to_ascii_lowercase();
        let whole = (source[at - tag.len() - 1..].split('>').next()).unwrap_or_default();
        return Some(if name == "link" && !LOADS.is_match(whole) {
            Beside::Link
        } else {
            Beside::Use(How::Loaded, name)
        });
    }
    if before.trim_end().ends_with("url(") {
        return Some(Beside::Use(How::Loaded, "url".to_owned()));
    }
    if let Some(m) = REQUEST.captures(before) {
        return Some(Beside::Use(How::Asked, called(&m[1])));
    }
    while let Some(m) = WRAPPER.find(before) {
        before = &before[..m.start()];
    }
    if let Some(m) = REQUEST.captures(before) {
        return Some(Beside::Use(How::Asked, called(&m[1])));
    }
    if let Some(m) = IMPORTED.captures(before) {
        return Some(Beside::Use(How::Loaded, m[1].to_owned()));
    }
    if let Some(m) = SET_AS.captures(before) {
        let name = &m[1];
        let lower = name.to_ascii_lowercase();
        if AN_ADDRESS.iter().any(|end| lower.ends_with(end)) {
            return Some(if A_LINK.is_match(name) {
                Beside::Link
            } else {
                Beside::Use(How::SetAs, name.to_owned())
            });
        }
    }
    Some(Beside::Nothing)
}

/// The last two parts of a call's name: `self.client.post` is `client.post`.
fn called(name: &str) -> String {
    let parts: Vec<&str> = name.split(['.', ')']).filter(|p| !p.is_empty()).collect();
    parts[parts.len().saturating_sub(2)..].join(".")
}

/// The part of an address that is put in while the app runs, in the ways languages write it.
static PUT_IN: LazyLock<Regex> = LazyLock::new(|| {
    pattern(r"[$#]?\{[^{}]*\}|%\([^)]*\)[sd]|%[sdv]|\$[A-Za-z_]\w*|\$\([^)]*\)|\\\([^)]*\)")
});
const HOLE: char = '\u{1}';

/// The host in what follows an address's `://`. An empty `scheme` says there was none.
pub fn host_of(scheme: &str, rest: &str) -> Host {
    let rest = PUT_IN.replace_all(rest, HOLE.to_string());
    let web = matches!(scheme, "" | "http" | "https" | "ws" | "wss");
    // A database's password is often written with a `/` or a `?` in it, and what comes before the `@` is never the host.
    let rest = if web {
        &rest
    } else {
        rest.rsplit_once('@').map_or(&*rest, |(_, host)| host)
    };
    let authority = rest.split(['/', '?', '#']).next().unwrap_or_default();
    let signed_in = authority.contains('@');
    let authority = authority.rsplit('@').next().unwrap_or_default();
    // More than one can be given for a database, and they are one service.
    let first = authority.split(',').next().unwrap_or_default();
    if let Some(inside) = first.strip_prefix('[') {
        let ip = inside.split(']').next().unwrap_or_default();
        return match ip.parse::<std::net::Ipv6Addr>() {
            Ok(ip) => of_ip(ip.into()),
            Err(_) => Host::NotShown,
        };
    }
    let (host, port) = first.split_once(':').unwrap_or((first, ""));
    // `name:word` with no `@` after it is half of a sign-in, not a host and its port.
    if !signed_in && !port.chars().all(|c| c.is_ascii_digit() || c == HOLE) {
        return Host::NotShown;
    }
    let host = host.trim_end_matches('.').to_ascii_lowercase();
    if let Some((_, tail)) = host.rsplit_once(HOLE) {
        return match tail.strip_prefix('.') {
            Some(domain) if domain.contains('.') && is_name(domain) => outside(domain, Host::Under),
            _ => Host::NotShown,
        };
    }
    if let Ok(ip) = host.parse::<std::net::Ipv4Addr>() {
        return of_ip(ip.into());
    }
    if host.is_empty() || !is_name(&host) {
        return Host::NotShown;
    }
    outside(&host, Host::Named)
}

fn of_ip(ip: std::net::IpAddr) -> Host {
    if crate::production::not_public(ip).is_some() {
        Host::NotOutside
    } else {
        Host::Named(ip.to_string())
    }
}

fn is_name(host: &str) -> bool {
    host.len() <= 253
        && host.split('.').all(|label| {
            !label.is_empty()
                && label.len() <= 63
                && !label.starts_with('-')
                && !label.ends_with('-')
                && label
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
        })
}

/// Names that never leave the app's own network, and those kept for examples (RFC 2606, RFC 6761).
fn outside(host: &str, as_what: fn(String) -> Host) -> Host {
    let last = host.rsplit('.').next().unwrap_or_default();
    let own = !host.contains('.')
        || [
            "localhost",
            "local",
            "internal",
            "lan",
            "test",
            "example",
            "invalid",
        ]
        .contains(&last)
        || host.ends_with(".home.arpa")
        || ["example.com", "example.org", "example.net"]
            .iter()
            .any(|e| host == *e || host.ends_with(&format!(".{e}")));
    if own {
        Host::NotOutside
    } else if last.chars().all(|c| c.is_ascii_digit()) {
        Host::NotShown
    } else {
        as_what(host.to_owned())
    }
}

#[cfg(test)]
#[path = "reads_tests.rs"]
mod tests;
