//! The address of a page about one record (backlog 1089, ADR-192). `/topic/<int:id>/edit` has a part to fill in, and the
//! person's own setup names a record that is really there, `records = ["/topic/1"]`: every page that begins the same way
//! is asked for at that record.
//!
//! A value that is new at every start is written `{seed:NAME}` and stays written so in an address until the setup step
//! has printed it (`filled`). Beside each address stands the same one for a record that is not there, for the comparison
//! `weaken::made_up` makes.

use regex::Regex;
use std::collections::BTreeMap;
use std::sync::LazyLock;

/// `{seed:NAME}`, or `{made-up:NAME}` for a value unlike it, in an address this file made.
static CITED: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"\{(seed|made-up):([A-Za-z_][A-Za-z0-9_]*)\}").expect("a fixed pattern")
});

/// One line of `records`, checked.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Record {
    pub written: String,
    parts: Vec<String>,
}

/// What may stand between two slashes of an address: RFC 3986's unreserved characters, so nothing in it could name
/// another host, end the request's line, or reach the report as anything but itself.
fn plain(part: &str) -> bool {
    !matches!(part, "" | "." | "..")
        && part
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || "-._~".contains(c))
}

impl Record {
    /// The line as it is used, or why it cannot be.
    pub fn read(written: &str) -> Result<Record, String> {
        let Some(path) = written.strip_prefix('/') else {
            return Err("it does not begin with `/`".to_owned());
        };
        let parts: Vec<String> = path
            .strip_suffix('/')
            .unwrap_or(path)
            .split('/')
            .map(str::to_owned)
            .collect();
        for part in &parts {
            let without = CITED.replace_all(part, |c: &regex::Captures| {
                if &c[1] == "seed" { "x" } else { "{" }.to_owned()
            });
            if !plain(&without) {
                return Err(format!(
                    "between two slashes it may have letters, digits, `-._~`, and `{{seed:NAME}}`, and it has {part:?}"
                ));
            }
        }
        Ok(Record {
            written: written.to_owned(),
            parts,
        })
    }

    /// The values it needs the setup step to print.
    pub fn cites(&self) -> Vec<String> {
        CITED
            .captures_iter(&self.written)
            .map(|c| c[2].to_owned())
            .collect()
    }
}

/// A page's address at a record, and the same at one that is not there. Both may still cite a value of the setup step's.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AtARecord {
    pub address: String,
    pub made_up: String,
}

/// One part of a page's path, between two slashes.
enum Part {
    Word(String),
    /// What may stand there.
    ToFillIn(Regex),
}

/// The parts of a path as Flask, Django, and Express write one, `None` for one that says more than this reads: a regular
/// expression, or a part that takes slashes too.
fn parts(path: &str) -> Option<Vec<Part>> {
    static TO_FILL_IN: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"<([^<>]*)>|:[A-Za-z_][A-Za-z0-9_]*(\([^()]*\))?").expect("a fixed pattern")
    });
    path.split('/')
        .filter(|p| !p.is_empty())
        .map(|written| {
            let mut pattern = String::from("^");
            let mut from = 0;
            for found in TO_FILL_IN.captures_iter(written) {
                let whole = found.get(0)?;
                let words = &written[from..whole.start()];
                if !words.is_empty() && !plain(words) {
                    return None;
                }
                pattern.push_str(&regex::escape(words));
                // `<int:id>`, `<int(min=1):id>`, and `<id>`, which takes any text.
                // Express's `:id`, and `:id(\\d+)`, with its backslash written twice as in a string.
                let kind = match (found.get(1), found.get(2)) {
                    (Some(inside), _) => inside.as_str().split_once(':').map_or("", |(kind, _)| kind),
                    (None, Some(only)) => match only.as_str() {
                        r"(\\d+)" | r"(\d+)" | "([0-9]+)" => "int",
                        _ => "",
                    },
                    (None, None) => "",
                };
                pattern.push_str(match kind.split('(').next().unwrap_or("").trim() {
                    "path" => return None,
                    "int" => r"[0-9]+",
                    "float" => r"[0-9]+\.[0-9]+",
                    "uuid" => "[0-9a-fA-F]{8}-[0-9a-fA-F]{4}-[0-9a-fA-F]{4}-[0-9a-fA-F]{4}-[0-9a-fA-F]{12}",
                    _ => "[^/]+",
                });
                from = whole.end();
            }
            let rest = &written[from..];
            if from == 0 {
                return plain(rest).then(|| Part::Word(rest.to_owned()));
            }
            if !rest.is_empty() && !plain(rest) {
                return None;
            }
            pattern.push_str(&regex::escape(rest));
            pattern.push('$');
            Regex::new(&pattern).ok().map(Part::ToFillIn)
        })
        .collect()
}

/// The page at `path`, at the first of `records` it begins like.
pub fn at_a_record(path: &str, records: &[Record]) -> Option<AtARecord> {
    let parts = parts(path)?;
    let end = if path.ends_with('/') { "/" } else { "" };
    records.iter().find_map(|record| {
        let rest = parts.get(record.parts.len()..)?;
        let fits = parts
            .iter()
            .zip(&record.parts)
            .all(|(part, given)| match part {
                Part::Word(word) => word == given,
                // What the setup step prints is not known yet, so it is taken at its word.
                Part::ToFillIn(takes) => CITED.is_match(given) || takes.is_match(given),
            });
        let mut words = Vec::new();
        for part in rest {
            match part {
                Part::Word(word) => words.push(word.as_str()),
                Part::ToFillIn(_) => return None,
            }
        }
        let filled_in = parts.len() > words.len()
            && parts
                .iter()
                .zip(&record.parts)
                .any(|(part, _)| matches!(part, Part::ToFillIn(_)));
        if !fits || !filled_in {
            return None;
        }
        let another: Vec<String> = parts
            .iter()
            .zip(&record.parts)
            .map(|(part, given)| match part {
                Part::Word(word) => word.clone(),
                Part::ToFillIn(_) if CITED.is_match(given) => {
                    CITED.replace_all(given, "{made-up:$2}").into_owned()
                }
                Part::ToFillIn(_) => made_up(given),
            })
            .collect();
        let address = |record: &[String]| {
            let all: Vec<&str> = record
                .iter()
                .map(String::as_str)
                .chain(words.iter().copied())
                .collect();
            format!("/{}{end}", all.join("/"))
        };
        Some(AtARecord {
            address: address(&record.parts),
            made_up: address(&another),
        })
    })
}

/// How the pages about one kind of record begin: `path` as far as its last part to fill in. `None` when no line could
/// name one.
pub fn kind(path: &str) -> Option<String> {
    let parts = parts(path)?;
    let last = parts.iter().rposition(|p| matches!(p, Part::ToFillIn(_)))?;
    let written: Vec<&str> = path.split('/').filter(|p| !p.is_empty()).collect();
    Some(format!("/{}", written[..=last].join("/")))
}

/// A value of the same shape as `value` and never the same: another number, and other letters for its letters, each of
/// `a` to `f` for one of those, so the code of a record stays one.
pub fn made_up(value: &str) -> String {
    if !value.is_empty() && value.chars().all(|c| c.is_ascii_digit()) {
        return if value == "987654" {
            "987655"
        } else {
            "987654"
        }
        .to_owned();
    }
    let turned = |c: char, first: char, many: u8| {
        char::from((c as u8 - first as u8 + 1) % many + first as u8)
    };
    value
        .chars()
        .map(|c| match c {
            '0'..='9' => turned(c, '0', 10),
            'a'..='f' => turned(c, 'a', 6),
            'g'..='z' => turned(c, 'g', 20),
            'A'..='F' => turned(c, 'A', 6),
            'G'..='Z' => turned(c, 'G', 20),
            other => other,
        })
        .collect()
}

/// `address` with what the setup step printed in place of each value it cites, or why that cannot be.
pub fn filled(address: &str, printed: &BTreeMap<String, String>) -> Result<String, String> {
    let mut why = None;
    let out = CITED.replace_all(address, |cited: &regex::Captures| {
        let name = &cited[2];
        match printed.get(name) {
            None => {
                why = Some(format!(
                    "`records` cites `{{seed:{name}}}`, and the setup step printed no `{name}=…` line"
                ));
                String::new()
            }
            // Never quoted: it may be a value nobody else should see.
            Some(value) if !plain(value) => {
                why = Some(format!(
                    "what the setup step printed for `{name}` cannot stand in an address, which takes letters, digits, and \
                     `-._~`"
                ));
                String::new()
            }
            Some(value) if &cited[1] == "made-up" => made_up(value),
            Some(value) => value.clone(),
        }
    });
    let out = out.into_owned();
    why.map_or(Ok(out), Err)
}

/// `requests`, each address `filled`.
pub fn filled_in(
    requests: &[crate::probes::ProbeRequest],
    printed: &BTreeMap<String, String>,
) -> Result<Vec<crate::probes::ProbeRequest>, String> {
    requests
        .iter()
        .map(|request| {
            Ok(crate::probes::ProbeRequest {
                path: filled(&request.path, printed)?,
                ..request.clone()
            })
        })
        .collect()
}

#[cfg(test)]
#[path = "records_tests.rs"]
mod tests;
