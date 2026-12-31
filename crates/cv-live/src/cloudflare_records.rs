//! What a zone's DNS records say about mail sent in its name and certificates made for it (backlog 0901; ADR-157,
//! Later, 31 December 2026): DMARC, SPF, DKIM, CAA, and DNSSEC.
//!
//! Each is read by the standard that defines it: RFC 9989 (DMARC), RFC 7208 (SPF), RFC 6376 and RFC 8301 (DKIM), and
//! RFC 8659 (CAA). ConfigVet reads the zone's own records only and asks no DNS server, so a record that points at
//! another name (a CNAME, an SPF `include:` or `redirect=`) is said to be kept elsewhere, never followed.
//!
//! What is kept is what a record says, in ConfigVet's words: no record's name, address, or text.

use cv_rules::outcome::Rule;
use serde::Serialize;
use serde_json::Value;
use sv_core::Severity;

// No requirement of ASVS 5.0, AISVS 1.0, or the Secure by Design checklist speaks of any of these six (each was
// searched on 31 December 2026), so none is cited.

pub const DMARC: Rule = Rule {
    id: "cv.cloudflare-dmarc-not-enforced",
    setting: "dmarc",
    requirement_ids: &[],
    cwe: &["CWE-290"],
    severity: Severity::Medium,
    title: "Mail that forges this domain is not refused",
    impact: "Anyone can send mail that shows an address at this domain as its sender, such as a password reset or an \
             invoice, and the receiving mail service is not told to refuse it.",
    fix: "Add a TXT record named `_dmarc` (Cloudflare, DNS, Records). If the domain sends no mail, use \
          `v=DMARC1; p=reject`. If it does, start with `p=none` and a `rua=` address for reports, check that your own \
          mail passes, and then change `p` to `quarantine` or `reject`.",
    scope: "What mail services are told to do with mail that forges",
};

pub const SPF_OPEN: Rule = Rule {
    id: "cv.cloudflare-spf-allows-anyone",
    setting: "spf-open",
    requirement_ids: &[],
    cwe: &["CWE-290"],
    severity: Severity::Medium,
    title: "The SPF record lets anyone send mail as this domain",
    impact: "SPF lists the servers that may send mail for the domain. This one takes in far more than any one sender \
             has, so forged mail passes the check, and passes a DMARC policy with it.",
    fix: "List only the services that send your mail, and end the record with `~all` or `-all` (Cloudflare, DNS, \
          Records).",
    scope: "Whether the SPF record lets anyone send mail as",
};

pub const SPF: Rule = Rule {
    id: "cv.cloudflare-spf-missing",
    setting: "spf",
    requirement_ids: &[],
    cwe: &["CWE-290"],
    severity: Severity::Low,
    title: "The domain does not say which servers may send its mail",
    impact: "Without a working SPF record, a receiving mail service has one check fewer to tell the domain's own mail \
             from forged mail.",
    fix: "Add one TXT record on the domain itself (Cloudflare, DNS, Records): `v=spf1 -all` if it sends no mail, or \
          the record your mail service gives you, ending in `~all` or `-all`.",
    scope: "Whether an SPF record says which servers may send mail as",
};

pub const DKIM: Rule = Rule {
    id: "cv.cloudflare-dkim-weak",
    setting: "dkim",
    requirement_ids: &[],
    cwe: &["CWE-326"],
    severity: Severity::Low,
    title: "A key that signs the domain's mail does not count",
    impact: "Mail services ignore a signature made with a key shorter than 1,024 bits or marked as a test, so the \
             domain's own mail is treated as unsigned. A key that short can also be broken and used to sign forged mail.",
    fix: "Have your mail service make a new key of 2,048 bits, publish it, and remove the old record; take `t=y` out \
          once signing works (Cloudflare, DNS, Records).",
    scope: "The keys that sign mail for",
};

pub const CAA: Rule = Rule {
    id: "cv.cloudflare-caa-missing",
    setting: "caa",
    requirement_ids: &[],
    cwe: &[],
    severity: Severity::Low,
    title: "Any certificate authority may make a certificate for this domain",
    impact: "Every public certificate authority may issue for the domain, so a mistake at any one of them is enough to \
             give somebody else a certificate browsers trust for it.",
    fix: "Add a CAA record with the tag `issue` for each certificate authority you use (Cloudflare, DNS, Records). \
          Check first which ones your hosting uses, or its next renewal will be refused.",
    scope: "Which certificate authorities may issue for",
};

pub const DNSSEC: Rule = Rule {
    id: "cv.cloudflare-dnssec-off",
    setting: "dnssec",
    requirement_ids: &[],
    cwe: &[],
    severity: Severity::Low,
    title: "The domain's DNS answers are not signed",
    impact: "Without DNSSEC, nobody can tell a true answer about where the domain's site and mail live from a forged \
             one.",
    fix: "Turn on DNSSEC (Cloudflare, DNS, Settings), then add the DS record it shows you where the domain is \
          registered. It is not in force until both are done.",
    scope: "Whether DNSSEC is in force for",
};

/// Every rule here, in the order they are reported.
pub const RULES: [&Rule; 6] = [&DMARC, &SPF_OPEN, &SPF, &DKIM, &CAA, &DNSSEC];

/// What the zone's records say about one of the rules above.
#[must_use = "what a record says is worked out to be reported"]
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "is", content = "says", rename_all = "kebab-case")]
pub enum Says {
    Safe(String),
    Unsafe(String),
    NotKnown(String),
}

/// One record as Cloudflare lists it. Read, judged, and dropped: never kept in a report.
#[derive(Debug, Clone)]
pub struct Record {
    pub kind: String,
    /// In lower case, with no dot at the end.
    pub name: String,
    pub content: String,
    pub data: Value,
}

/// The records at the names asked about, and whether the one answer held them all.
#[derive(Debug, Clone, Default)]
pub struct Listed {
    pub records: Vec<Record>,
    pub all_read: bool,
}

impl Listed {
    /// The records of a list answer whose name `wanted` accepts: whatever a filter in the request did, a record under
    /// another name is never read as this one's.
    pub fn from(answer: &Value, wanted: impl Fn(&str) -> bool) -> Listed {
        let Some(listed) = answer["result"].as_array() else {
            return Listed::default();
        };
        let info = &answer["result_info"];
        let more_pages = info["total_pages"].as_u64().is_some_and(|n| n > 1);
        let more_counted = info["total_count"]
            .as_u64()
            .is_some_and(|n| n > listed.len() as u64);
        let text = |r: &Value, field: &str| r[field].as_str().unwrap_or("").to_owned();
        Listed {
            records: listed
                .iter()
                .map(|r| Record {
                    kind: text(r, "type").to_ascii_uppercase(),
                    name: text(r, "name").trim_end_matches('.').to_ascii_lowercase(),
                    content: text(r, "content"),
                    data: r["data"].clone(),
                })
                .filter(|r| wanted(&r.name))
                .collect(),
            all_read: !more_pages && !more_counted,
        }
    }

    fn texts(&self) -> impl Iterator<Item = String> + '_ {
        self.records
            .iter()
            .filter(|r| r.kind == "TXT")
            .map(|r| joined(&r.content))
    }

    fn has(&self, kinds: &[&str]) -> bool {
        self.records
            .iter()
            .any(|r| kinds.contains(&r.kind.as_str()))
    }
}

/// A TXT record's text. Cloudflare gives it as it was typed: plain, or as quoted pieces, which are read as one with
/// nothing between them.
pub fn joined(content: &str) -> String {
    let content = content.trim();
    if !content.starts_with('"') {
        return content.to_owned();
    }
    let (mut out, mut inside, mut chars) = (String::new(), false, content.chars());
    while let Some(c) = chars.next() {
        match c {
            '"' => inside = !inside,
            '\\' if inside => out.extend(chars.next()),
            c if inside => out.push(c),
            _ => {}
        }
    }
    out
}

const PARTIAL: &str = "there are more records under this name than one answer held";

/// Whether the zone sits below another domain, or may, so a record of that domain's can answer for it. A name of two
/// parts does not; one of three may be a domain of its own (`example.co.uk`) or part of one (`app.example.com`), which
/// cannot be told from the name.
fn may_have_a_parent(zone: &str) -> bool {
    zone.split('.').count() > 2
}

/// `name=value` pairs between semicolons, as DMARC and DKIM write them; `None` for a piece that is not one.
fn tags(text: &str) -> Vec<Option<(String, String)>> {
    text.split(';')
        .map(str::trim)
        .filter(|t| !t.is_empty())
        .map(|t| {
            let (name, value) = t.split_once('=')?;
            Some((name.trim().to_ascii_lowercase(), value.trim().to_owned()))
        })
        .collect()
}

/// The first value given to `name`.
fn tag<'a>(tags: &'a [Option<(String, String)>], name: &str) -> Option<&'a str> {
    tags.iter()
        .flatten()
        .find(|(n, _)| n == name)
        .map(|(_, v)| v.as_str())
}

/// Whether `text` is a DMARC record: `v=DMARC1` first, the value in capitals (RFC 9989, section 4.8).
fn is_dmarc(text: &str) -> bool {
    matches!(tags(text).first(), Some(Some((n, v))) if n == "v" && v == "DMARC1")
}

/// DMARC, from the records at `_dmarc.<zone>` and the zone's wildcard records (`None` when those were not read).
pub fn dmarc(zone: &str, at: &Listed, wildcard: Option<&Listed>) -> Says {
    let records: Vec<String> = at.texts().filter(|t| is_dmarc(t)).collect();
    if records.len() > 1 {
        return Says::Unsafe(format!(
            "it has {} DMARC records, and a mail service that finds more than one ignores them all",
            records.len()
        ));
    }
    if !at.all_read {
        return Says::NotKnown(PARTIAL.to_owned());
    }
    if let Some(record) = records.first() {
        return dmarc_policy(record);
    }
    if at.has(&["CNAME", "NS"]) {
        return Says::NotKnown(
            "the DMARC record is kept under another name, which cv does not look up".to_owned(),
        );
    }
    if at.records.is_empty() {
        match wildcard {
            Some(w) if w.all_read && !w.has(&["TXT", "CNAME", "NS"]) => {}
            Some(_) => {
                return Says::NotKnown(
                    "it has no DMARC record of its own, and a wildcard record may answer in its place"
                        .to_owned(),
                );
            }
            None => {
                return Says::NotKnown(
                    "it has no DMARC record of its own, and whether a wildcard record answers in its place was not read"
                        .to_owned(),
                );
            }
        }
    }
    if may_have_a_parent(zone) {
        return Says::NotKnown(
            "it has no DMARC record of its own; if it is part of a larger domain, that domain's record covers it"
                .to_owned(),
        );
    }
    Says::Unsafe("it has no DMARC record".to_owned())
}

/// What one DMARC record asks for. A record with a policy nobody can read asks for nothing (RFC 9989, section 4.10.1).
fn dmarc_policy(record: &str) -> Says {
    let tags = tags(record);
    let policy = |name: &str| tag(&tags, name).map(str::to_ascii_lowercase);
    let known = |p: &str| matches!(p, "none" | "quarantine" | "reject");
    for name in ["p", "sp", "np"] {
        let given = tags.iter().flatten().filter(|(n, _)| n == name).count();
        if given > 1 {
            return Says::NotKnown(format!("its DMARC record sets `{name}` more than once"));
        }
        match policy(name) {
            None if name == "p" => {
                return Says::Unsafe(
                    "its DMARC record sets no policy (`p`), which is read as asking for nothing"
                        .to_owned(),
                );
            }
            Some(p) if !known(&p) => {
                return Says::Unsafe(format!(
                    "its DMARC record's `{name}` is not a policy mail services know, so the record is read as asking \
                     for nothing"
                ));
            }
            _ => {}
        }
    }
    let p = policy("p").unwrap_or_default();
    if p == "none" {
        return Says::Unsafe(
            "its DMARC policy is `p=none`, which asks for reports and lets forged mail through"
                .to_owned(),
        );
    }
    if tag(&tags, "t").is_some_and(|t| t.eq_ignore_ascii_case("y")) {
        return Says::Unsafe(format!(
            "its DMARC policy is `p={p}` but is marked as a test (`t=y`), so it is not applied as written"
        ));
    }
    // `pct` went with RFC 9989, but a mail service that follows the older RFC 7489 still applies it.
    if let Some(pct) = tag(&tags, "pct").and_then(|v| v.parse::<u32>().ok())
        && pct < 100
    {
        return Says::Unsafe(format!(
            "its DMARC policy is `p={p}` with `pct={pct}`, so a mail service that follows the older standard applies it \
             to only {pct}% of forged mail"
        ));
    }
    for (name, who) in [
        ("sp", "every subdomain"),
        ("np", "subdomains that do not exist"),
    ] {
        if policy(name).as_deref() == Some("none") {
            return Says::Unsafe(format!(
                "its DMARC policy is `p={p}`, but `{name}=none` leaves out {who}, so mail that forges one is let through"
            ));
        }
    }
    Says::Safe(format!("its DMARC policy is `p={p}`"))
}

/// Whether `text` is an SPF record: `v=spf1`, then a space or the end (RFC 7208, section 4.5).
fn is_spf(text: &str) -> bool {
    text.get(..6)
        .is_some_and(|v| v.eq_ignore_ascii_case("v=spf1"))
        && matches!(text.as_bytes().get(6), None | Some(b' '))
}

/// The shortest IPv4 range one sender could own: a `/8` is the largest ever given to anybody.
const WIDEST_V4: u32 = 8;
/// As [`WIDEST_V4`], for IPv6, well above what any one network is given.
const WIDEST_V6: u32 = 16;

/// The length after a range's `/`, when it is shorter than `widest`: `Some(None)` for a range one sender could own, or
/// for none given (one address), and `None` for a length nobody can read.
fn wider(length: Option<&str>, widest: u32) -> Option<Option<u32>> {
    let Some(length) = length else {
        return Some(None);
    };
    let n: u32 = length.parse().ok()?;
    Some((n < widest).then_some(n))
}

/// SPF, from the records on the zone's own name: whether it lets anyone send, and whether it settles who may.
pub fn spf(at: &Listed) -> (Says, Says) {
    let both = |s: Says| (s.clone(), s);
    let records: Vec<String> = at.texts().filter(|t| is_spf(t)).collect();
    let nothing = "there is no one SPF record to read this from";
    if records.len() > 1 {
        return (
            Says::NotKnown(nothing.to_owned()),
            Says::Unsafe(format!(
                "it has {} SPF records, and a mail service that finds more than one treats them as an error",
                records.len()
            )),
        );
    }
    if !at.all_read {
        return both(Says::NotKnown(PARTIAL.to_owned()));
    }
    let Some(record) = records.first() else {
        return (
            Says::NotKnown(nothing.to_owned()),
            Says::Unsafe("it has no SPF record".to_owned()),
        );
    };
    // The terms up to the first `all`, which always matches: nothing after it counts (section 5.1), but a term
    // nobody can read makes the whole record an error wherever it stands (section 4.6).
    let (mut end, mut wide, mut unsaid) = (None, None, None);
    let mut once: Vec<String> = Vec::new();
    let (mut elsewhere, mut redirect, mut all_or_none) = (false, false, false);
    for term in record.split(' ').skip(1).filter(|t| !t.is_empty()) {
        let (qualifier, rest) = match term.chars().next() {
            Some(q @ ('+' | '-' | '~' | '?')) => (q, &term[1..]),
            _ => ('+', term),
        };
        let rest = rest.to_ascii_lowercase();
        let name = rest.split([':', '/', '=']).next().unwrap_or("");
        if rest[name.len()..].starts_with('=') {
            // A modifier: `redirect` hands the whole question to another domain, and any other changes no result.
            // Either of the two the standard names, given twice, is an error (section 6).
            if once.iter().any(|n| n == name) {
                return both(Says::NotKnown(format!(
                    "its SPF record gives `{name}=` more than once, which is an error"
                )));
            }
            if matches!(name, "redirect" | "exp") {
                once.push(name.to_owned());
            }
            redirect |= name == "redirect";
            continue;
        }
        let is_wide = match name {
            "all" if rest == "all" => {
                end = end.or(Some(qualifier));
                continue;
            }
            "ip4" => wider(rest.split_once('/').map(|(_, n)| n), WIDEST_V4),
            "ip6" => wider(rest.split_once('/').map(|(_, n)| n), WIDEST_V6),
            // `a/24//64`: a length for IPv4 addresses, and after `//` one for IPv6.
            "a" | "mx" => {
                let (v4, v6) = match rest.split_once("//") {
                    Some((before, v6)) => (before, Some(v6)),
                    None => (rest.as_str(), None),
                };
                let v4 = wider(v4.split_once('/').map(|(_, n)| n), WIDEST_V4);
                match (v4, wider(v6, WIDEST_V6)) {
                    (Some(v4), Some(v6)) => Some(v4.or(v6)),
                    _ => None,
                }
            }
            "include" | "ptr" => {
                elsewhere |= name == "include" && end.is_none();
                Some(None)
            }
            // With nothing of the sender in it (`%{`), it matches every server or none, by whether a name exists.
            "exists" => {
                all_or_none |= qualifier == '+' && end.is_none() && !rest.contains("%{");
                Some(None)
            }
            _ => None,
        };
        match is_wide {
            None => {
                return both(Says::NotKnown(
                    "its SPF record holds a term cv does not know how to read".to_owned(),
                ));
            }
            Some(length) if qualifier == '+' && end.is_none() => wide = wide.or(length),
            Some(length) if qualifier == '?' && end.is_none() => unsaid = unsaid.or(length),
            Some(_) => {}
        }
    }
    let settled = match end {
        Some('-' | '~') if unsaid.is_some() => Says::Unsafe(format!(
            "its SPF record marks a range as wide as `/{}` with `?`, which says nothing about a server in it",
            unsaid.unwrap_or_default()
        )),
        Some(q @ ('-' | '~')) => Says::Safe(format!("its SPF record ends in `{q}all`")),
        // `+all` settles it too, as badly as can be: that is the other rule's finding.
        Some('+') => Says::NotKnown(
            "its SPF record lets every server send, which is reported on its own".to_owned(),
        ),
        Some(_) => Says::Unsafe(
            "its SPF record ends in `?all`, which says nothing about a server that is not listed".to_owned(),
        ),
        None if redirect => Says::NotKnown(
            "its SPF record hands the question to another domain's, which cv does not look up".to_owned(),
        ),
        None => Says::Unsafe(
            "its SPF record has no `all` at its end, so it says nothing about a server that is not listed".to_owned(),
        ),
    };
    let open = match (end, wide) {
        (_, Some(length)) => Says::Unsafe(format!(
            "its SPF record lets a range of addresses as wide as `/{length}` send, far more than any one sender has"
        )),
        (Some('+'), None) => Says::Unsafe(
            "its SPF record ends in `+all` (or `all` alone), which lets every server in the world send".to_owned(),
        ),
        (_, None) if all_or_none => Says::NotKnown(
            "its SPF record has an `exists:` term that lets in every server or none, by whether a name exists, which cv \
             does not look up"
                .to_owned(),
        ),
        (None, None) if redirect => Says::NotKnown(
            "its SPF record hands the question to another domain's, which cv does not look up".to_owned(),
        ),
        (_, None) => Says::Safe(format!(
            "nothing in its SPF record lets everyone send{}",
            if elsewhere {
                "; the records it includes from other domains were not read"
            } else {
                ""
            }
        )),
    };
    (open, settled)
}

/// The shortest RSA key a mail service may accept (RFC 8301, section 3.2).
const SHORTEST_RSA: usize = 1024;

/// DKIM, from the records under `_domainkey.<zone>`. No key is no finding: whether the domain sends mail, and whether
/// its service signs with a name of its own, is not in the zone.
pub fn dkim(at: &Listed) -> Says {
    let (mut short, mut test, mut unread, mut lengths, mut other) = (0, 0, 0, Vec::new(), 0);
    for text in at.texts() {
        let tags = tags(&text);
        // A record with another version, or no key at all, is no DKIM key; an empty key is one withdrawn.
        if tag(&tags, "v").is_some_and(|v| v != "DKIM1") {
            continue;
        }
        let Some(key) = tag(&tags, "p") else { continue };
        let key: String = key.chars().filter(|c| !c.is_whitespace()).collect();
        if key.is_empty() {
            continue;
        }
        let testing = tag(&tags, "t")
            .is_some_and(|t| t.split(':').any(|f| f.trim().eq_ignore_ascii_case("y")));
        test += usize::from(testing);
        match tag(&tags, "k")
            .unwrap_or("rsa")
            .to_ascii_lowercase()
            .as_str()
        {
            "rsa" => match unbase64(&key).as_deref().and_then(rsa_bits) {
                Some(bits) => {
                    short += usize::from(bits < SHORTEST_RSA);
                    lengths.push(bits);
                }
                None => unread += 1,
            },
            "ed25519" if unbase64(&key).is_some_and(|k| k.len() == 32) => other += 1,
            _ => unread += 1,
        }
    }
    let shortest = lengths.iter().min().copied();
    let keys = lengths.len() + other + unread;
    let of = |n: usize| {
        format!(
            "{n} of its {keys} DKIM key{}",
            if keys == 1 { "" } else { "s" }
        )
    };
    if let (true, Some(bits)) = (short > 0, shortest) {
        return Says::Unsafe(format!(
            "{} {} shorter than {SHORTEST_RSA} bits (the shortest is {bits})",
            of(short),
            if short == 1 { "is" } else { "are" }
        ));
    }
    if test > 0 {
        return Says::Unsafe(format!(
            "{} {} marked as a test (`t=y`)",
            of(test),
            if test == 1 { "is" } else { "are" }
        ));
    }
    let elsewhere = at
        .records
        .iter()
        .filter(|r| matches!(r.kind.as_str(), "CNAME" | "NS"))
        .count();
    if !at.all_read {
        return Says::NotKnown(PARTIAL.to_owned());
    }
    if unread > 0 {
        return Says::NotKnown(format!("cv could not read {}", of(unread)));
    }
    if keys == 0 {
        return Says::NotKnown(if elsewhere > 0 {
            "its DKIM keys are kept under other names, by the services that send its mail, which cv does not look up"
                .to_owned()
        } else {
            "it publishes no DKIM key; whether it sends mail that should be signed is not in the zone".to_owned()
        });
    }
    Says::Safe(format!(
        "none of its {keys} DKIM key{} is too short or marked as a test{}{}",
        if keys == 1 { "" } else { "s" },
        shortest.map_or(String::new(), |b| format!(
            "; the shortest RSA key has {b} bits"
        )),
        if elsewhere > 0 {
            "; others are kept under other names and were not read"
        } else {
            ""
        }
    ))
}

/// CAA, from the records on the zone's own name (RFC 8659, sections 3 and 4).
pub fn caa(zone: &str, at: &Listed) -> Says {
    let records: Vec<(u64, String)> = at
        .records
        .iter()
        .filter(|r| r.kind == "CAA")
        .map(|r| {
            let mut parts = r.content.split_whitespace();
            let flags = r.data["flags"]
                .as_u64()
                .or_else(|| parts.next()?.parse().ok());
            let written = r.content.split_whitespace().nth(1);
            let tag = r.data["tag"].as_str().or(written).unwrap_or("");
            (flags.unwrap_or(0), tag.to_ascii_lowercase())
        })
        .collect();
    if records.iter().any(|(_, tag)| tag == "issue") {
        return Says::Safe(
            "its CAA records say which certificate authorities may issue; a subdomain's own CAA records, where it has \
             any, take their place there and were not read"
                .to_owned(),
        );
    }
    if !at.all_read {
        return Says::NotKnown(PARTIAL.to_owned());
    }
    // A tag marked critical (128) that an authority does not know forbids it to issue; which ones know it is not told.
    let known = [
        "issuewild",
        "iodef",
        "issuemail",
        "issuevmc",
        "contactemail",
        "contactphone",
    ];
    if records
        .iter()
        .any(|(flags, tag)| flags & 128 != 0 && !known.contains(&tag.as_str()))
    {
        return Says::NotKnown("a CAA record of its holds a tag cv does not know".to_owned());
    }
    if records.is_empty() && may_have_a_parent(zone) {
        return Says::NotKnown(
            "it has no CAA record of its own; if it is part of a larger domain, that domain's record covers it"
                .to_owned(),
        );
    }
    Says::Unsafe(if records.is_empty() {
        "it has no CAA record".to_owned()
    } else if records.iter().any(|(_, tag)| tag == "issuewild") {
        "its CAA records limit only wildcard certificates (`issuewild`), and any authority may issue an ordinary one"
            .to_owned()
    } else {
        "its CAA records name no authority (they have no `issue`), so they limit nothing".to_owned()
    })
}

/// DNSSEC, by the status Cloudflare gives.
pub fn dnssec(status: Option<&str>) -> Says {
    match status {
        Some("active") => Says::Safe("it is active".to_owned()),
        Some("disabled") => Says::Unsafe("DNSSEC is off".to_owned()),
        Some("pending") => Says::Unsafe(
            "DNSSEC is turned on in Cloudflare but not in force yet: Cloudflare has not seen the DS record where the \
             domain is registered"
                .to_owned(),
        ),
        Some("pending-disabled") => Says::Unsafe("DNSSEC is being turned off".to_owned()),
        _ => Says::NotKnown("Cloudflare gave no status for DNSSEC that cv knows how to read".to_owned()),
    }
}

/// Standard base64, with or without its padding; `None` for anything else.
fn unbase64(text: &str) -> Option<Vec<u8>> {
    let text = text.trim_end_matches('=');
    if text.len() % 4 == 1 {
        return None;
    }
    let (mut out, mut held, mut bits) = (Vec::with_capacity(text.len() * 3 / 4), 0u32, 0);
    for c in text.bytes() {
        let six = match c {
            b'A'..=b'Z' => c - b'A',
            b'a'..=b'z' => c - b'a' + 26,
            b'0'..=b'9' => c - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            _ => return None,
        };
        held = (held << 6 | u32::from(six)) & 0xFFFF;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((held >> bits) as u8);
        }
    }
    Some(out)
}

/// One value of a DER text: its tag, what it holds, and what follows it.
fn der(bytes: &[u8]) -> Option<(u8, &[u8], &[u8])> {
    let (&tag, rest) = bytes.split_first()?;
    let (&first, rest) = rest.split_first()?;
    let (length, rest) = if first < 0x80 {
        (usize::from(first), rest)
    } else {
        // 0x81 to 0x83: the length in that many bytes, up to 16 MB, far past any key.
        let count = usize::from(first & 0x7F);
        if !(1..=3).contains(&count) || rest.len() < count {
            return None;
        }
        let (length, rest) = rest.split_at(count);
        (length.iter().fold(0, |n, b| n << 8 | usize::from(*b)), rest)
    };
    (rest.len() >= length).then(|| (tag, &rest[..length], &rest[length..]))
}

/// How many bits an RSA public key's modulus has. DKIM keys are published in either of two wrappings: the key alone,
/// as RFC 6376 says, or, as nearly everyone does, with what kind of key it is in front (a SubjectPublicKeyInfo).
fn rsa_bits(key: &[u8]) -> Option<usize> {
    const SEQUENCE: u8 = 0x30;
    const INTEGER: u8 = 0x02;
    const BIT_STRING: u8 = 0x03;
    let (SEQUENCE, inside, _) = der(key)? else {
        return None;
    };
    let modulus = match der(inside)? {
        (INTEGER, modulus, _) => modulus,
        (SEQUENCE, _, rest) => {
            let (BIT_STRING, held, _) = der(rest)? else {
                return None;
            };
            let (SEQUENCE, pair, _) = der(held.strip_prefix(&[0])?)? else {
                return None;
            };
            let (INTEGER, modulus, _) = der(pair)? else {
                return None;
            };
            modulus
        }
        _ => return None,
    };
    let start = modulus.iter().position(|b| *b != 0)?;
    let modulus = &modulus[start..];
    Some(modulus.len() * 8 - modulus[0].leading_zeros() as usize)
}

#[cfg(test)]
#[path = "cloudflare_records_tests.rs"]
pub(crate) mod cloudflare_records_tests;
