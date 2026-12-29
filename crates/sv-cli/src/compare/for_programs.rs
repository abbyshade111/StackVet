//! `sv compare --json`: the same comparison for a program to read (backlog 0999, ADR-083), so a pipeline can open a
//! review of a system security plan when a change is one the plan speaks of.
//!
//! It says what the app now is that it was not (a way to sign in, a kind of data, an outside service), which requirements
//! began or stopped applying and which moved, and the NIST SP 800-53 controls those relate to. A control is named to be
//! read again, never as met or unmet, and nothing here says a change is significant: that is a person's to decide.

use super::{Side, cautions, evidence_moved, findings_moved, requirement, run_of};
use anyhow::Result;
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use sv_report::dashboard::Run;

/// The number a program checks before it reads the rest: raised when a field is renamed, removed, or means another thing.
pub const FORMAT: u32 = 1;

const WHAT_IT_IS: &str = "What differs between two sv reports. It checks nothing itself and decides nothing: a control under read_again is one \
     whose part of a system security plan speaks of something that changed, and is not said to be met or unmet, and whether a \
     change is significant is for a person to say.";

/// The crosswalk from ASVS to NIST SP 800-53 (ADR-156).
pub fn crosswalk() -> Result<Value> {
    sv_frameworks::data::read_json(&sv_frameworks::data::file("asvs-800-53-crosswalk.json"))
}

pub fn json(older: &Side, newer: &Side, crosswalk: &Value) -> Value {
    let (then, now) = (run_of(&older.json), run_of(&newer.json));
    let mut not_known = Vec::new();
    let app = what_the_app_is(older, newer, &mut not_known);
    let requirements = requirements(older, newer, &then, &now, crosswalk, &mut not_known);
    let (new, gone) = findings_moved(&then, &now);
    let finding = |f: &sv_report::dashboard::KeptFinding| {
        json!({
            "fingerprint": f.fingerprint, "rule_id": f.rule_id, "severity": f.severity, "title": f.title,
        })
    };
    json!({
        "kind": "compare",
        "compare_format": FORMAT,
        "what_this_is": WHAT_IT_IS,
        "older": side(older, &then),
        "newer": side(newer, &now),
        "alike": now.not_comparable_with(&then).is_none(),
        "cautions": cautions(older, newer, &then, &now),
        "what_the_app_is": app,
        "read_again": read_again(&requirements, crosswalk),
        "requirements": requirements,
        "findings": {
            "new": new.into_iter().map(finding).collect::<Vec<_>>(),
            "gone": gone.into_iter().map(|f| {
                let mut said = finding(f);
                said["looked_for"] = looked_for(&newer.json, &f.rule_id);
                said
            }).collect::<Vec<_>>(),
        },
        "not_known": not_known,
    })
}

fn side(side: &Side, run: &Run) -> Value {
    json!({
        "folder": side.folder.display().to_string(),
        "app_name": run.app_name,
        "started": (!run.started.is_empty()).then_some(&run.started),
        "sv": run.sv,
        "sv_can_show_it_wrote_it": side.sealed.is_ok(),
        "level": run.target_level,
    })
}

/// What differs in what the app is said, or seen, to be.
fn what_the_app_is(older: &Side, newer: &Side, not_known: &mut Vec<String>) -> Value {
    let answers = match (answers(&older.json), answers(&newer.json)) {
        (Some(then), Some(now)) => {
            let names: BTreeSet<&String> = then.keys().chain(now.keys()).collect();
            let moved = names.into_iter().filter(|n| then.get(*n) != now.get(*n));
            json!(
                moved
                    .map(|n| json!({ "name": n, "then": then.get(n), "now": now.get(n) }))
                    .collect::<Vec<_>>()
            )
        }
        _ => {
            not_known.push(
                "what stackvet.toml now answers that it did not: one report does not keep the answers".to_owned(),
            );
            Value::Null
        }
    };
    let not_named = newer.json["declared"]["outside_services_not_named"]
        .as_u64()
        .unwrap_or(0)
        + older.json["declared"]["outside_services_not_named"]
            .as_u64()
            .unwrap_or(0);
    if not_named > 0 {
        not_known.push(format!(
            "{not_named} of the entries under external-apis in the two reports' stackvet.toml: not an outside host name, so not compared"
        ));
    }
    json!({
        "answers": answers,
        "data_categories": listed(older, newer, "data_categories", "the kinds of data the app holds", not_known),
        "outside_services": listed(older, newer, "outside_services", "the outside services the app calls, by name", not_known),
    })
}

/// Each question about the app, with what stackvet.toml answers and what the code shows.
fn answers(report: &Value) -> Option<BTreeMap<String, Value>> {
    let claims = report["claims"].as_array()?;
    let one = |c: &Value| {
        let name = c["name"].as_str()?.to_owned();
        Some((
            name,
            json!({ "stackvet_toml": c["claimed"], "code": c["found_in_code"] }),
        ))
    };
    Some(claims.iter().filter_map(one).collect())
}

/// One list `stackvet.toml` fills in, or null when either report was written by an `sv` that did not keep it: that is not
/// known, where a list nobody filled in is known to be that, and is null on its own side.
fn listed(
    older: &Side,
    newer: &Side,
    field: &str,
    what: &str,
    not_known: &mut Vec<String>,
) -> Value {
    if !older.json["declared"].is_object() || !newer.json["declared"].is_object() {
        not_known.push(format!(
            "whether {what} changed: one report was written by an sv that did not keep them"
        ));
        return Value::Null;
    }
    let of = |side: &Side| -> Option<Vec<String>> {
        let all = side.json["declared"][field].as_array()?;
        Some(
            all.iter()
                .filter_map(|v| v.as_str().map(str::to_owned))
                .collect(),
        )
    };
    let (then, now) = (of(older), of(newer));
    let same = |a: &str, b: &str| a.trim().eq_ignore_ascii_case(b.trim());
    let only_in = |a: &Option<Vec<String>>, b: &Option<Vec<String>>| -> Vec<String> {
        let b = b.as_deref().unwrap_or_default();
        (a.iter().flatten())
            .filter(|x| !b.iter().any(|y| same(x, y)))
            .cloned()
            .collect()
    };
    json!({
        "then": then, "now": now, "new": only_in(&now, &then), "gone": only_in(&then, &now),
    })
}

/// Each requirement that began or stopped applying, or moved, with the controls it relates to. Null when it cannot be said.
fn requirements(
    older: &Side,
    newer: &Side,
    then: &Run,
    now: &Run,
    crosswalk: &Value,
    not_known: &mut Vec<String>,
) -> Value {
    if then.requirements.is_empty() || now.requirements.is_empty() {
        not_known.push("which requirements moved: one report lists none".to_owned());
        return Value::Null;
    }
    let mut no_controls = 0;
    let all: Vec<Value> = (now.moved_since(then).into_iter())
        .map(|(id, was, is)| {
            let controls = crosswalk["requirements"][&id]
                .as_object()
                .map(|c| c.keys().cloned().collect::<Vec<_>>());
            no_controls += usize::from(controls.is_none());
            json!({
                "id": id,
                "change": match (was, is) {
                    (None, _) => "began-to-apply",
                    (_, None) => "stopped-applying",
                    _ => "moved",
                },
                "then": was,
                "now": is,
                "evidence": evidence_moved(requirement(&older.json, &id), requirement(&newer.json, &id)),
                "nist_800_53": controls,
            })
        })
        .collect();
    if no_controls > 0 {
        not_known.push(format!(
            "the NIST SP 800-53 controls {no_controls} of the requirements relate to: sv's crosswalk covers ASVS alone, and their \
             nist_800_53 is null. An empty list is a requirement read against the catalog, with no control that asks the same"
        ));
    }
    json!(all)
}

/// The controls to read the plan's part on again, each with the requirements that are why. Null when the requirements are.
fn read_again(requirements: &Value, crosswalk: &Value) -> Value {
    let Some(all) = requirements.as_array() else {
        return Value::Null;
    };
    let mut why: BTreeMap<&str, Vec<&Value>> = BTreeMap::new();
    for r in all {
        for control in r["nist_800_53"].as_array().into_iter().flatten() {
            why.entry(control.as_str().unwrap_or_default())
                .or_default()
                .push(&r["id"]);
        }
    }
    let one = |(id, because): (&str, Vec<&Value>)| {
        let control = &crosswalk["controls"][id];
        json!({ "control": id, "label": control["label"], "title": control["title"], "because": because })
    };
    json!(why.into_iter().map(one).collect::<Vec<_>>())
}

/// Whether the newer run looked for findings of this rule, as its `examined` list says: a finding that is gone was fixed
/// only if it did. The longest entry the rule starts with decides; with none, it was not looked for. Null when the report
/// has no such list.
fn looked_for(newer: &Value, rule_id: &str) -> Value {
    let Some(all) = newer["examined"].as_array() else {
        return Value::Null;
    };
    let speaks =
        |e: &&Value| (e["rules"].as_str()).is_some_and(|r| !r.is_empty() && rule_id.starts_with(r));
    (all.iter().filter(speaks))
        .max_by_key(|e| e["rules"].as_str().map_or(0, str::len))
        .map_or_else(|| json!("not-run"), |e| e["state"].clone())
}

#[cfg(test)]
#[path = "for_programs_tests.rs"]
mod tests;
