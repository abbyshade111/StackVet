//! A person's word in the OSCAL export (ADR-156, Later, 28 December 2026): when it was given, by whom, what they wrote, how
//! it was signed, and when it stops counting; and each finding a person set aside (backlog 0995 and 0996).
//!
//! Two rules. The day of the run is never given in silence as the day of somebody's word: where the report does not have
//! the day, the observation says so. And a risk the app's owner accepts is never written as an authorizing official's
//! acceptance, which under NIST's Risk Management Framework is the only one there is for a system.

use super::{Named, finding_props, prop};
use anyhow::{Result, bail};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use sv_check::advisories::Day;
use sv_check::review::{ACCEPTED_RISK, FALSE_ALARM};

/// The credits of `row` that its `status` rests on, when that is a person's word or the AI coding tool's.
pub(super) fn behind<'a>(row: &'a Value, status: &str) -> Vec<&'a Value> {
    let (field, the_tools) = match status {
        "documented" => ("documented_by", false),
        "by-hand" => ("by_hand", false),
        "attested" => ("attested_by", false),
        "stated" => ("attested_by", true),
        _ => return Vec::new(),
    };
    row[field]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|c| (c["whose"] == "the AI coding tool") == the_tools)
        .collect()
}

/// Who gave the words in the document: the owner, always, and each other person by the name the entry gives.
#[derive(Default)]
pub(super) struct People {
    named: BTreeSet<String>,
    /// Somebody `sv review` recorded without a name.
    unnamed: bool,
}

/// Who gave `word`, as the document names them.
enum Who {
    Owner,
    Named(String),
    Unnamed,
}

fn who(word: &Value) -> Who {
    match word["by"].as_str().map(plain) {
        Some(by) if by.eq_ignore_ascii_case(sv_check::design::OWNER) => Who::Owner,
        Some(by) if !by.is_empty() => Who::Named(by),
        // A report from before words were fields does not say; its statuses are the owner's, as they were exported.
        _ if word.is_null() => Who::Owner,
        _ => Who::Unnamed,
    }
}

impl People {
    /// Those whose words `credits` are, each once.
    pub(super) fn actors(&mut self, credits: &[&Value], id: &dyn Fn(&str) -> String) -> Vec<Value> {
        let mut uuids: Vec<String> = Vec::new();
        for credit in credits {
            let uuid = self.party(&credit["word"], id);
            if !uuids.contains(&uuid) {
                uuids.push(uuid);
            }
        }
        if uuids.is_empty() {
            uuids.push(id("party/owner"));
        }
        uuids
            .into_iter()
            .map(|uuid| json!({ "type": "party", "actor-uuid": uuid }))
            .collect()
    }

    fn party(&mut self, word: &Value, id: &dyn Fn(&str) -> String) -> String {
        match who(word) {
            Who::Owner => id("party/owner"),
            Who::Named(name) => {
                let uuid = id(&format!("party/named/{name}"));
                self.named.insert(name);
                uuid
            }
            Who::Unnamed => {
                self.unnamed = true;
                id("party/unnamed")
            }
        }
    }

    pub(super) fn parties(&self, app: &str, id: &dyn Fn(&str) -> String) -> Vec<Value> {
        let person = |uuid, name: String| json!({ "uuid": uuid, "type": "person", "name": name });
        let mut all = vec![person(id("party/owner"), format!("The owner of {app}"))];
        for name in &self.named {
            all.push(person(id(&format!("party/named/{name}")), name.clone()));
        }
        if self.unnamed {
            all.push(person(
                id("party/unnamed"),
                "A person the report does not name".to_owned(),
            ));
        }
        all
    }
}

/// `text` on one line, with characters that cannot be seen written out: what an OSCAL property may hold.
pub(super) fn plain(text: &str) -> String {
    let line = text.split_whitespace().collect::<Vec<_>>().join(" ");
    crate::visible(&line).into_owned()
}

/// The same for OSCAL's descriptions, which are Markdown: somebody's words are shown as they wrote them, and are never a
/// link, a tag, or an insert in the tool that shows them.
pub(super) fn in_markup(text: &str) -> String {
    let mut out = String::new();
    for c in plain(text).chars() {
        if "\\`*_[]<>{}~^$!|".contains(c) {
            out.push('\\');
        }
        out.push(c);
    }
    out
}

fn day(word: &Value, key: &str) -> Option<Day> {
    word[key].as_str().and_then(Day::parse)
}

/// Dates `observation` by the days `words` were recorded, and shows each as evidence. Where a day is not in the report the
/// run's start stands, as OSCAL needs a time, and the observation says that is what it is.
pub(super) fn date(observation: &mut Value, words: &[&Value], started: &str, tool: &str) {
    // A day after the run's own cannot be when it was recorded, whatever the signing computer's clock said, so it is not
    // given as one.
    let ran = started.get(..10).and_then(Day::parse);
    let words: Vec<Value> = words
        .iter()
        .map(|w| {
            let mut word = (*w).clone();
            if day(w, "on").is_some_and(|on| ran.is_some_and(|ran| on > ran)) {
                word["on"] = Value::Null;
            }
            word
        })
        .collect();
    // The oldest, and the first to lapse: the observation is as old as the oldest word it rests on.
    let first = words.iter().filter_map(|w| day(w, "on")).min();
    let missing = words.is_empty() || words.iter().any(|w| day(w, "on").is_none());
    let says = match first {
        Some(on) => {
            observation["collected"] = json!(format!("{}T00:00:00Z", on.show()));
            format!(
                " Recorded on {}: only the day is known, so the time is given as midnight UTC.{}",
                on.show(),
                if missing {
                    " Part of what it rests on has no day in the report, and may be older."
                } else {
                    ""
                }
            )
        }
        None => {
            observation["collected"] = json!(started);
            format!(
                " The report does not say on what day this was recorded. The time given as collected is when {tool}'s run \
                 started, and does not show how recent the word is."
            )
        }
    };
    let description = observation["description"].as_str().unwrap_or_default();
    observation["description"] = json!(format!("{description}{says}"));
    if let Some(until) = words.iter().filter_map(|w| day(w, "until")).min() {
        observation["expires"] = json!(format!("{}T23:59:59Z", until.show()));
    }
    let from = prop(
        "collected-from",
        if first.is_some() {
            "day-recorded"
        } else {
            "run-start"
        },
    );
    match observation["props"].as_array_mut() {
        Some(props) => props.push(from),
        None => observation["props"] = json!([from]),
    }
    let evidence: Vec<Value> = words
        .iter()
        .filter(|w| !w.is_null())
        .map(evidence)
        .collect();
    if !evidence.is_empty() {
        observation["relevant-evidence"] = Value::Array(evidence);
    }
}

/// One word, for a person to read and, as properties, for a program.
fn evidence(word: &Value) -> Value {
    let text = |k: &str| word[k].as_str().filter(|t| !t.trim().is_empty());
    let sealed = &word["sealed"];
    let who = match who(word) {
        _ if sealed.is_null() => "An entry nobody signed says".to_owned(),
        Who::Owner => "The app's owner recorded".to_owned(),
        Who::Named(name) => format!("{} recorded", in_markup(&name)),
        Who::Unnamed => "A person the report does not name recorded".to_owned(),
    };
    let on = day(word, "on").map(|d| d.show());
    let mut says = match &on {
        Some(on) => format!("{who}, on {on}"),
        None => format!("{who}, on a day the report does not give"),
    };
    says.push_str(&match (text("said"), text("place")) {
        (Some(said), None) => format!(": \"{}\"", in_markup(said)),
        (Some(said), Some(place)) => {
            format!(": \"{}\" ({}).", in_markup(said), in_markup(place))
        }
        (None, Some(place)) => format!(
            ": the answer in {}. Its text is not in the report, so it is not here.",
            in_markup(place)
        ),
        (None, None) => ".".to_owned(),
    });
    let mut props = vec![prop(
        "recorded-on",
        on.as_deref().unwrap_or("not-in-the-report"),
    )];
    let signed = &sealed["signed"];
    if let Some(key) = signed["key"].as_str() {
        let (passphrase, about) = match signed["lock"].as_str() {
            Some("passphrase") => ("yes", "a key with a passphrase"),
            Some("no-passphrase") => (
                "no",
                "a key with no passphrase, so anything that could run as its owner, an AI coding tool included, could have \
                 signed it",
            ),
            _ => (
                "not-known",
                "a key that was not on the computer that checked it, so whether it has a passphrase is not known",
            ),
        };
        says.push_str(&format!(" Signed with {} ({about}).", in_markup(key)));
        props.push(prop("sealed", "signature"));
        props.push(prop("signing-key", &plain(key)));
        props.push(prop("signing-key-passphrase", passphrase));
    } else if sealed == "here" {
        says.push_str(" Sealed with a key kept on the computer that checked it.");
        props.push(prop("sealed", "local-key"));
    } else {
        says.push_str(" No signature, so it counts as the AI coding tool's word.");
        props.push(prop("sealed", "no"));
    }
    if let Some(until) = day(word, "until") {
        says.push_str(&format!(" It counts until {}.", until.show()));
        props.push(prop("counts-until", &until.show()));
    }
    json!({ "description": says, "props": props })
}

/// The findings a person set aside, as observations.
pub(super) struct SetAside {
    pub(super) observations: Vec<Value>,
    /// The observation of each accepted risk, by its finding's rule and fingerprint.
    accepted: BTreeMap<(String, String), String>,
}

impl SetAside {
    /// The observations of the accepted risks among `named`, a requirement's own findings.
    pub(super) fn accepted<'a>(&'a self, named: &'a [Named]) -> impl Iterator<Item = &'a String> {
        named
            .iter()
            .filter_map(|n| self.accepted.get(&(n.rule.clone(), n.fingerprint.clone())))
    }
}

/// An observation for each finding in the report's `set_aside`: whose word, on which finding, why, and until when.
pub(super) fn set_aside(
    report: &Value,
    tool: &str,
    started: &str,
    people: &mut People,
    id: &dyn Fn(&str) -> String,
) -> Result<SetAside> {
    let mut out = SetAside {
        observations: Vec::new(),
        accepted: BTreeMap::new(),
    };
    let mut alike: BTreeMap<String, usize> = BTreeMap::new();
    for entry in report["set_aside"].as_array().into_iter().flatten() {
        let finding = &entry["finding"];
        let rule = finding["rule_id"].as_str().unwrap_or("unknown");
        let fingerprint = finding["fingerprint"].as_str().unwrap_or("");
        let verdict = entry["verdict"].as_str().unwrap_or("");
        let (title, means) = match verdict {
            ACCEPTED_RISK => (
                "Risk accepted by a person for the app, not by an authorizing official",
                format!(
                    "Somebody who answers for the app accepted the risk of this finding for now, and gave a reason. This is \
                     not an authorizing official's acceptance of risk: under NIST's Risk Management Framework only that \
                     official accepts risk for a system. The finding still counts against every requirement it names, and \
                     {tool} concludes nothing from the acceptance."
                ),
            ),
            FALSE_ALARM => (
                "Finding set aside by a person as a false alarm",
                format!(
                    "Somebody who answers for the app read what this finding is about and recorded it as a false alarm, so \
                     the report no longer counts it. This is their word, which {tool} does not check, and it does not show \
                     that any requirement is met."
                ),
            ),
            other => bail!(
                "the report holds a finding set aside as \"{other}\", which this export does not know how to tell"
            ),
        };
        let names: Vec<&str> = finding["requirement_ids"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .collect();
        let line = finding["location"]["line"].as_u64().unwrap_or(0) as usize;
        let until =
            day(entry, "on").and_then(|on| sv_check::lapses::of_a_verdict(verdict, rule, line, on));
        let word = json!({
            "by": entry["by"],
            "on": entry["on"],
            "until": until.map(|d| d.show()),
            "said": entry["why"],
            "sealed": entry["sealed"],
        });
        let mut description = means;
        if !names.is_empty() {
            description.push_str(&format!(" The finding names: {}.", names.join(", ")));
        }
        if until.is_none() {
            description.push_str(" It counts until the flagged line changes.");
        }
        let mut props = finding_props(&[Named {
            rule: rule.to_owned(),
            fingerprint: fingerprint.to_owned(),
            title: finding["title"].as_str().unwrap_or("").to_owned(),
        }]);
        props.push(prop("set-aside", verdict));
        if verdict == ACCEPTED_RISK {
            props.push(prop("accepted-by-authorizing-official", "no"));
        }
        // Known by what it is and not by its place in the list, which moves when another is added; entries alike in all
        // three are counted, since no two observations may share a uuid.
        let what = format!("{verdict}/{fingerprint}/{rule}");
        let nth = alike.entry(what.clone()).or_default();
        *nth += 1;
        let uuid = id(&format!("observation/set-aside/{nth}/{what}"));
        let party = people.party(&word, id);
        let mut observation = json!({
            "uuid": uuid,
            "title": format!("{title}: {rule}"),
            "description": description,
            "props": props,
            "methods": ["INTERVIEW"],
            "origins": [{ "actors": [{ "type": "party", "actor-uuid": party }] }],
        });
        date(&mut observation, &[&word], started, tool);
        out.observations.push(observation);
        if verdict == ACCEPTED_RISK && !fingerprint.is_empty() {
            out.accepted
                .insert((rule.to_owned(), fingerprint.to_owned()), uuid);
        }
    }
    Ok(out)
}
