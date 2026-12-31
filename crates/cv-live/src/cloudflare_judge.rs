//! What each setting read from a Cloudflare zone counts as (ADR-157, decision 6, and its Later entry of 22 November
//! 2026; backlog 0732). As for GitHub: a safe value is a credit *in part*, for the value only, never for the behavior it
//! causes; an unsafe one is a finding; one not read is *not assessed*, never a pass. Each requirement cited was read in
//! `data/frameworks/asvs-5.0.0.json` first.

use crate::cloudflare::{Reading, Standing};
use crate::cloudflare_records::{self as records, Says};
use cv_rules::outcome::{Evidence, NotAssessed, Rule};
use serde_json::Value;
use sv_core::{Confidence, Finding, Location, Severity, Verified};

/// HSTS's shortest max-age V3.4.1 accepts: one year, in seconds.
pub const ONE_YEAR: u64 = 31_536_000;

/// What the SSL/TLS mode guards, from the zone's proxied DNS records (backlog 0739). The mode guards only the
/// connection from Cloudflare to a server of the app that a proxied record sends requests on to; a zone served by
/// Cloudflare Workers alone has none (the try on stackvet.dev, 22 November 2026).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Guards {
    /// This many proxied records send requests on to a server.
    Servers(usize),
    /// Every proxied record was read, and none sends requests on to a server: the mode guards no connection.
    Nothing { placeholders: usize },
    /// Some proxied records could not be placed, or not all were read, and none read is a server.
    Undecided(String),
    /// The records were not read.
    Unread,
}

pub fn guards(s: &crate::cloudflare::Settings) -> Guards {
    match &s.origins {
        None => Guards::Unread,
        Some(o) if o.to_a_server > 0 => Guards::Servers(o.to_a_server),
        Some(o) if o.not_placed > 0 => Guards::Undecided(format!(
            "{} proxied DNS record{} point{} at something cv cannot place",
            o.not_placed,
            if o.not_placed == 1 { "" } else { "s" },
            if o.not_placed == 1 { "s" } else { "" }
        )),
        Some(o) if !o.all_read => Guards::Undecided(
            "the zone has more proxied DNS records than one answer held".to_owned(),
        ),
        Some(o) => Guards::Nothing {
            placeholders: o.placeholders,
        },
    }
}

/// What a mode's finding says of what the mode guards.
fn origin_words(g: &Guards) -> String {
    match g {
        Guards::Servers(n) => format!(
            " {n} proxied DNS record{} send{} requests on to a server of the app.",
            if *n == 1 { "" } else { "s" },
            if *n == 1 { "s" } else { "" }
        ),
        Guards::Undecided(why) => format!(
            " The mode guards only the connection to a server of the app that a proxied DNS record sends requests on \
             to, and whether there is one is not known: {why}."
        ),
        Guards::Unread | Guards::Nothing { .. } => " The mode guards only the connection to a server of the app that \
             a proxied DNS record sends requests on to; the zone's DNS records were not read, so a zone served by \
             Cloudflare Workers alone, which has no such server, is reported the same."
            .to_owned(),
    }
}

pub const ORIGIN_UNENCRYPTED: Rule = Rule {
    id: "cv.cloudflare-origin-unencrypted",
    setting: "ssl",
    // V12.3.1: an encrypted protocol for all inbound and outbound connections to and from the application. In part:
    // Cloudflare's connection to the origin, as its mode says, not every other connection the app makes.
    requirement_ids: &["V12.3.1"],
    cwe: &["CWE-319"],
    severity: Severity::High,
    title: "Cloudflare reaches the app over plain HTTP",
    impact: "Visitors see a padlock, but Cloudflare sends their requests on to the app unencrypted, so anyone on the \
             path between Cloudflare and the app's server can read and change them.",
    fix: "Give the app's server a certificate (Cloudflare's free Origin CA certificate will do) and set the SSL/TLS \
          mode to Full (strict) (SSL/TLS, Overview).",
    scope: "Cloudflare's connection to the app's server, by the SSL/TLS mode of",
};

pub const ORIGIN_UNCHECKED: Rule = Rule {
    id: "cv.cloudflare-origin-certificate-unchecked",
    setting: "ssl",
    // V12.3.2: TLS clients validate certificates received before communicating with a TLS server. Cloudflare is the
    // client here; under Full it encrypts without checking the origin's certificate.
    requirement_ids: &["V12.3.2"],
    cwe: &["CWE-295"],
    severity: Severity::Medium,
    title: "Cloudflare does not check the app's certificate",
    impact: "Cloudflare encrypts its connection to the app but accepts any certificate, so someone who can answer for \
             the app's address can stand in for it.",
    fix: "Set the SSL/TLS mode to Full (strict), once the app's server has a certificate Cloudflare trusts, such as an \
          Origin CA certificate (SSL/TLS, Overview).",
    scope: "Whether Cloudflare checks the app server's certificate, by the SSL/TLS mode of",
};

pub const OLD_TLS: Rule = Rule {
    id: "cv.cloudflare-old-tls-accepted",
    setting: "min_tls_version",
    // V12.1.1: only the latest recommended TLS versions enabled, such as 1.2 and 1.3. In part: the visitor's side.
    requirement_ids: &["V12.1.1"],
    cwe: &["CWE-327"],
    severity: Severity::Medium,
    title: "Visitors may connect with TLS older than 1.2",
    impact: "Cloudflare accepts TLS 1.0 or 1.1, which are no longer considered safe, so a visitor's browser can be \
             talked into a weaker connection.",
    fix: "Set Minimum TLS Version to TLS 1.2 or higher (SSL/TLS, Edge Certificates).",
    scope: "The lowest TLS version Cloudflare accepts from visitors to",
};

pub const NO_TLS_13: Rule = Rule {
    id: "cv.cloudflare-tls-1-3-off",
    setting: "tls_1_3",
    // V12.1.1: "The latest version of the TLS protocol must be the preferred option."
    requirement_ids: &["V12.1.1"],
    cwe: &[],
    severity: Severity::Low,
    title: "TLS 1.3 is off",
    impact: "Visitors cannot use the newest version of TLS, which V12.1.1 asks to be the preferred one.",
    fix: "Turn on TLS 1.3 (SSL/TLS, Edge Certificates).",
    scope: "Whether TLS 1.3 is on for visitors to",
};

pub const HTTP_ALLOWED: Rule = Rule {
    id: "cv.cloudflare-http-not-redirected",
    setting: "always_use_https",
    // V12.2.1: TLS for all connectivity between a client and external-facing HTTP services, with no fall back to
    // unencrypted communications. In part: Cloudflare's redirect, not what the app itself does.
    requirement_ids: &["V12.2.1"],
    cwe: &["CWE-319"],
    severity: Severity::Medium,
    title: "Plain HTTP is not redirected to HTTPS",
    impact: "A visitor who types the address without https, or follows an old link, is served over plain HTTP, which \
             anyone on the network can read and change.",
    fix: "Turn on Always Use HTTPS (SSL/TLS, Edge Certificates), or redirect HTTP in a rule of your own.",
    scope: "Whether Cloudflare redirects plain HTTP to HTTPS for",
};

pub const HSTS: Rule = Rule {
    id: "cv.cloudflare-hsts-weak",
    setting: "security_header",
    // V3.4.1: a Strict-Transport-Security header on all responses, max-age at least one year, and, for L2 and up, all
    // subdomains. In part: the header Cloudflare is set to add, not what each response carries.
    requirement_ids: &["V3.4.1"],
    cwe: &["CWE-319"],
    severity: Severity::Medium,
    title: "Cloudflare's HSTS is too short",
    impact: "Browsers are told to use HTTPS only for less than a year, so a visitor who returns after that can make a \
             first request over plain HTTP, which can be taken over.",
    fix: "Set HSTS's max-age to at least 12 months (SSL/TLS, Edge Certificates, HTTP Strict Transport Security), once \
          every subdomain it covers serves HTTPS.",
    scope: "The HSTS header Cloudflare adds for",
};

pub const CACHE_RULES: Rule = Rule {
    id: "cv.cloudflare-cache-rules",
    setting: "http_request_cache_settings",
    // V14.2.5's cache half (ADR-157, Later, 20 November 2026): caches keep only responses of the expected content type.
    // Shown, never credited, until a real zone's rules have been seen (ADR-157, Later, 22 November 2026).
    requirement_ids: &["V14.2.5"],
    cwe: &[],
    severity: Severity::Info,
    title: "The cache rules",
    impact: "",
    fix: "",
    scope: "The cache rules of",
};

/// Every rule this module can report, for the tests and the listing.
pub const RULES: &[Rule] = &[
    ORIGIN_UNENCRYPTED,
    ORIGIN_UNCHECKED,
    OLD_TLS,
    NO_TLS_13,
    HTTP_ALLOWED,
    HSTS,
    CACHE_RULES,
    records::DMARC,
    records::SPF_OPEN,
    records::SPF,
    records::DKIM,
    records::CAA,
    records::DNSSEC,
];

fn place(reading: &Reading, area: &str) -> Location {
    Location {
        file: crate::place_in(&reading.account(), area),
        line: 1,
    }
}

fn found(rule: &Rule, location: Location, description: String) -> Finding {
    sv_core::finding::found(Finding {
        rule_id: rule.id.to_owned(),
        title: rule.title.to_owned(),
        severity: rule.severity,
        // Cloudflare's own account of its setting, read just now.
        confidence: Confidence::High,
        location,
        secret: None,
        requirement_ids: rule
            .requirement_ids
            .iter()
            .map(|s| (*s).to_owned())
            .collect(),
        cwe: rule.cwe.iter().map(|s| (*s).to_owned()).collect(),
        description,
        impact: rule.impact.to_owned(),
        fix: rule.fix.to_owned(),
        also_reported_by: Vec::new(),
        evidence: Vec::new(),
        fingerprint: String::new(),
        earlier_fingerprints: Vec::new(),
        marked_test_code: false,
        bundled_library: None,
        also_on_this_line: Vec::new(),
        vulnerability: None,
        help_uri: None,
        outranked: None,
    })
}

fn credit(rule: &Rule, what: String) -> Verified {
    // A live reading is the provider's account of a setting's value: never more than in part (ADR-157, decision 6).
    Verified::new(rule.id, rule.requirement_ids, what).in_part()
}

fn unknown(rule: &Rule, unit: &str, why: &str) -> NotAssessed {
    NotAssessed {
        rule_id: rule.id.to_owned(),
        requirement_ids: rule
            .requirement_ids
            .iter()
            .map(|s| (*s).to_owned())
            .collect(),
        unit: unit.to_owned(),
        why: why.to_owned(),
    }
}

/// Each setting of `reading`, settled. A reading that stopped settles nothing: everything is not assessed.
pub fn judge(reading: &Reading) -> Evidence {
    let mut out = Evidence::default();
    let zone = reading.zone.as_str();
    if let Some(why) = &reading.stopped {
        for rule in RULES {
            out.not_assessed.push(unknown(rule, zone, why));
        }
        return out;
    }
    let s = &reading.settings;
    let said = |rule: &Rule, words: &str| {
        format!("{} {zone}, as Cloudflare reports it: {words}", rule.scope)
    };
    let not_read = |rule: &Rule| format!("`{}` was not read", rule.setting);

    // The SSL/TLS mode: the connection from Cloudflare to the app's server.
    // Cloudflare's documentation shows one value of `ssl_automatic_mode`, `custom`, for a mode the person set; any other
    // is taken to be its Automatic SSL/TLS, which may raise the mode by itself, and is said with its own word.
    let automatic = match s.text("ssl_automatic_mode") {
        Some("custom") | None => String::new(),
        Some(other) => format!(
            "; SSL/TLS is set to `{other}`, not `custom`, so Cloudflare may raise this mode by itself"
        ),
    };
    let g = guards(s);
    let origin = origin_words(&g);
    if let (Guards::Nothing { placeholders }, Some(mode)) = (&g, s.text("ssl")) {
        // Nothing for the mode to guard: neither a finding nor a credit, said once for each of its two rules.
        let why = format!(
            "the SSL/TLS mode is `{mode}`, but no proxied DNS record of {zone} sends requests on to a server{}, so the \
             mode guards no connection",
            if *placeholders > 0 {
                format!(
                    " ({placeholders} point at placeholder addresses for an app with no server)"
                )
            } else {
                String::new()
            }
        );
        for rule in [&ORIGIN_UNENCRYPTED, &ORIGIN_UNCHECKED] {
            out.not_assessed.push(unknown(rule, zone, &why));
        }
    } else {
        match s.text("ssl") {
            Some(mode @ ("off" | "flexible")) => {
                out.findings.push(found(
                &ORIGIN_UNENCRYPTED,
                place(reading, "SSL/TLS"),
                format!(
                    "The SSL/TLS mode of {zone} is {}, so Cloudflare connects to the app's server over plain HTTP{automatic}.{origin}",
                    if mode == "off" { "Off" } else { "Flexible" }
                ),
            ));
            }
            Some("full") => {
                out.verified.push(credit(
                    &ORIGIN_UNENCRYPTED,
                    said(
                        &ORIGIN_UNENCRYPTED,
                        &format!("the mode is Full, so the connection is encrypted{automatic}"),
                    ),
                ));
                out.findings.push(found(
                &ORIGIN_UNCHECKED,
                place(reading, "SSL/TLS"),
                format!(
                    "The SSL/TLS mode of {zone} is Full: Cloudflare encrypts its connection to the app's server but \
                     does not check its certificate{automatic}.{origin}"
                ),
            ));
            }
            Some("strict") => {
                for rule in [&ORIGIN_UNENCRYPTED, &ORIGIN_UNCHECKED] {
                    out.verified.push(credit(
                        rule,
                        said(rule, &format!("the mode is Full (strict){automatic}")),
                    ));
                }
            }
            Some(other) => {
                for rule in [&ORIGIN_UNENCRYPTED, &ORIGIN_UNCHECKED] {
                    out.not_assessed.push(unknown(
                        rule,
                        zone,
                        &format!(
                            "the SSL/TLS mode is `{other}`, which cv does not know how to read"
                        ),
                    ));
                }
            }
            None => {
                for rule in [&ORIGIN_UNENCRYPTED, &ORIGIN_UNCHECKED] {
                    out.not_assessed.push(unknown(rule, zone, &not_read(rule)));
                }
            }
        }
    }

    // The lowest TLS version accepted, and TLS 1.3.
    let rule = &OLD_TLS;
    match s.text("min_tls_version") {
        Some(v @ ("1.0" | "1.1")) => out.findings.push(found(
            rule,
            place(reading, "Edge Certificates"),
            format!("Cloudflare accepts TLS {v} from visitors to {zone}."),
        )),
        Some(v @ ("1.2" | "1.3")) => out
            .verified
            .push(credit(rule, said(rule, &format!("TLS {v} and up")))),
        Some(other) => out.not_assessed.push(unknown(
            rule,
            zone,
            &format!("the lowest TLS version is `{other}`, which cv does not know how to read"),
        )),
        None => out.not_assessed.push(unknown(rule, zone, &not_read(rule))),
    }
    let rule = &NO_TLS_13;
    match s.text("tls_1_3") {
        Some("off") => out.findings.push(found(
            rule,
            place(reading, "Edge Certificates"),
            format!("TLS 1.3 is off for {zone}."),
        )),
        Some(v @ ("on" | "zrt")) => out.verified.push(credit(
            rule,
            said(
                rule,
                if v == "zrt" {
                    "it is on, with 0-RTT, which lets a request be replayed and is worth knowing about"
                } else {
                    "it is on"
                },
            ),
        )),
        Some(other) => out.not_assessed.push(unknown(
            rule,
            zone,
            &format!("TLS 1.3 is `{other}`, which cv does not know how to read"),
        )),
        None => out.not_assessed.push(unknown(rule, zone, &not_read(rule))),
    }

    // Always Use HTTPS. It redirects every address of the zone, which V4.1.2 asks not to do for an API: said, never
    // credited or counted.
    let rule = &HTTP_ALLOWED;
    match s.text("always_use_https") {
        Some("off") => out.findings.push(found(
            rule,
            place(reading, "Edge Certificates"),
            format!("Always Use HTTPS is off for {zone}."),
        )),
        Some("on") => out.verified.push(credit(
            rule,
            said(
                rule,
                "it is on. It redirects every address of the zone, API ones too, which V4.1.2 asks only of addresses \
                 people open in a browser",
            ),
        )),
        Some(other) => out.not_assessed.push(unknown(
            rule,
            zone,
            &format!("Always Use HTTPS is `{other}`, which cv does not know how to read"),
        )),
        None => out.not_assessed.push(unknown(rule, zone, &not_read(rule))),
    }

    // HSTS: on, and for a year at least. Whether it must cover subdomains depends on the app's level, which cv is not
    // told, so that half is not assessed rather than guessed.
    let rule = &HSTS;
    match s.values.get("security_header") {
        Some(value) => {
            let hsts = &value["strict_transport_security"];
            let enabled = hsts["enabled"].as_bool();
            let max_age = hsts["max_age"].as_u64();
            let subdomains = hsts["include_subdomains"].as_bool();
            let preload = hsts["preload"].as_bool() == Some(true);
            match (enabled, max_age) {
                // Cloudflare's own HSTS off means only that Cloudflare does not add the header: the app may send it
                // itself, as stackvet.dev does from its own files (the try of 22 November 2026). Whether responses
                // carry it is `sv probe`'s to see, or a join between the files and the account (backlog 0733).
                (Some(false), _) => out.not_assessed.push(unknown(
                    rule,
                    zone,
                    "Cloudflare's own HSTS setting is off, so Cloudflare does not add the header; whether the app sends \
                     it itself is not read here",
                )),
                (Some(true), Some(age)) if age < ONE_YEAR => out.findings.push(found(
                    rule,
                    place(reading, "Edge Certificates"),
                    format!(
                        "HSTS for {zone} has a max-age of {age} seconds, under a year ({ONE_YEAR})."
                    ),
                )),
                (Some(true), Some(age)) => {
                    out.verified.push(credit(
                        rule,
                        said(
                            rule,
                            &format!(
                                "on, with a max-age of {age} seconds{}{}",
                                match subdomains {
                                    Some(true) => ", including subdomains",
                                    _ => ", not including subdomains",
                                },
                                if preload {
                                    "; it is marked for preloading, which is not the same as being on the preload \
                                     list (V3.7.4)"
                                } else {
                                    ""
                                }
                            ),
                        ),
                    ));
                    if subdomains != Some(true) {
                        out.not_assessed.push(unknown(
                            rule,
                            zone,
                            "HSTS does not include subdomains, which V3.4.1 asks for at level 2 and up; cv is not \
                             told the app's level",
                        ));
                    }
                }
                _ => out.not_assessed.push(unknown(
                    rule,
                    zone,
                    "Cloudflare's answer did not say whether HSTS is on and for how long",
                )),
            }
        }
        None => out.not_assessed.push(unknown(rule, zone, &not_read(rule))),
    }

    // The cache rules: shown, never credited, until a real zone's rules have been seen.
    let rule = &CACHE_RULES;
    out.not_assessed.push(unknown(
        rule,
        zone,
        &match &s.cache_rules {
            Some(rules) if rules.is_empty() => {
                "the zone has no cache rules; whether Cloudflare's default caching keeps only the expected content \
                 types is not read"
                    .to_owned()
            }
            Some(rules) => format!(
                "{} cache rule(s) were read and are listed; what to make of a rule is settled once a real zone's \
                 rules have been seen",
                rules.len()
            ),
            None => "the cache rules could not be read".to_owned(),
        },
    ));

    // What the zone's DNS records say about mail sent in its name and certificates made for it (backlog 0901).
    for rule in records::RULES {
        match s.records.get(rule.setting) {
            Some(Says::Safe(words)) => out.verified.push(credit(rule, said(rule, words))),
            Some(Says::Unsafe(words)) => out.findings.push(found(
                rule,
                place(reading, "DNS"),
                format!("{zone}: {words}."),
            )),
            Some(Says::NotKnown(why)) => out.not_assessed.push(unknown(rule, zone, why)),
            None => out.not_assessed.push(unknown(
                rule,
                zone,
                "the DNS records this is read from could not be read",
            )),
        }
    }
    out
}

/// The words a report puts before any finding about the token (ADR-157, decision 5).
pub fn token_words(reading: &Reading) -> String {
    match &reading.token.standing {
        Standing::Refused { why } => format!("cv refused the token and sent nothing: {why}."),
        Standing::ActiveCouldNotConfirm => "Cloudflare says the token is active. cv could not confirm it is read-only: \
            Cloudflare shows a token's permissions only to a token that may read every API token, which cv does not \
            ask for. Use a token with Zone Read, Zone Settings Read, Cache Rules Read, and DNS Read for this zone only."
            .to_owned(),
        Standing::NotActive { why } => format!("{why}, so cv read nothing more."),
        Standing::NotChecked => "Cloudflare was not asked about the token.".to_owned(),
    }
}

/// A setting's value as the listing shows it.
pub fn shown(value: &Value) -> String {
    match value {
        Value::String(s) => s.clone(),
        other => other.to_string(),
    }
}

#[cfg(test)]
#[path = "cloudflare_judge_tests.rs"]
mod cloudflare_judge_tests;

#[cfg(test)]
#[path = "cloudflare_dns_tests.rs"]
mod cloudflare_dns_tests;
