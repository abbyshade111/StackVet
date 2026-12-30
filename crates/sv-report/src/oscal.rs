//! A report's results as OSCAL assessment results (ADR-156, backlog 0678), for a continuous-authorization pipeline: `sv`'s,
//! and since backlog 0735 `cv`'s, from the one builder (ADR-157, Later, 10 December 2026). Each says it in its own name,
//! as its `report.json`'s `tool` says; a report with none is `sv`'s.
//!
//! OSCAL (Open Security Controls Assessment Language) is NIST's machine-readable form for what an assessment observed and
//! concluded; the tools an authorizing official uses read it. This writes one `assessment-results` document from a
//! report `sv` can show it wrote, in OSCAL 1.2.3, the version whose schema the tests hold it to.
//!
//! What it may conclude is ADR-156's, and the format itself enforces the heart of it: an OSCAL finding always concludes
//! `satisfied` or `not-satisfied`, with nothing between. So only two statuses become findings: *needs attention* is
//! `not-satisfied`, and *checked* is `satisfied`, each for the ASVS requirement's own objective. Every other status
//! that rests on something is an observation, with how it was made (`TEST`, `EXAMINE`, or `INTERVIEW`) and whose it is,
//! and no finding; *not verified* is listed as an objective with nothing observed. The NIST SP 800-53 controls from the
//! crosswalk (`data/asvs-800-53-crosswalk.json`) are links of each ASVS objective, `rel="related"`: never reviewed
//! controls, and never given a state, because a control is broader than any one ASVS requirement.
//!
//! A person's word is dated by the day it was recorded, never in silence by the run's, and shown with who gave it and how
//! it was signed; a finding a person set aside is an observation of that word, and an accepted risk is never written as an
//! authorizing official's acceptance (`word.rs`; ADR-156, Later, 28 December 2026).
//!
//! The reviewed controls are the ASVS requirements that apply, by their ids made into OSCAL ids (`V6.2.1` is `v6.2.1`).
//! OWASP publishes ASVS 5.0 as JSON and CycloneDX but not as an OSCAL catalog, so the document names ASVS in its back
//! matter and defines each objective in place, with the requirement's own words. `sv` writes no assessment plan;
//! `import-ap` points at a resource saying so.
//!
//! Never written into the report folder: a folder holding anything `sv` does not write there is not a report folder of
//! `sv`'s (H6), and its seal could no longer be shown.

use anyhow::{Context, Result, bail};
use serde_json::{Value, json};

/// The OSCAL version written, and the one whose schema the tests hold the document to.
pub const OSCAL_VERSION: &str = "1.2.3";

mod word;

/// The namespace of the properties `sv` adds, as OSCAL asks for properties outside its own.
const NS: &str = "https://stackvet.dev/ns/oscal";

/// What an export rests on besides the report itself: where the report came from, and what it was of.
#[derive(Debug, Clone, Default)]
pub struct Provenance {
    /// The SHA-256 of `report.json`'s bytes, as its seal was checked against them.
    pub report_sha256: String,
    /// The seal line of the report folder's marker (ADR-034), when it has one.
    pub seal: Option<String>,
    /// The commit of the app the report is of, when it was read at the time, and whether there were changes not
    /// committed.
    pub app_commit: Option<(String, bool)>,
    /// The image `sv` ran in, as whoever ran it named it (`STACKVET_IMAGE`: the GitHub Action names the image whose
    /// signature it checked, by digest).
    pub image: Option<String>,
}

/// How each status of `sv`'s is told in OSCAL: how it was observed, by whom, and whether `sv` concluded anything.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Told {
    /// `TEST`, `EXAMINE`, or `INTERVIEW`.
    pub method: &'static str,
    /// Whose observation it is.
    pub actor: Actor,
    /// The finding's state and reason, only where `sv` concluded one.
    pub concluded: Option<(&'static str, &'static str)>,
    /// What the status means, said once for every requirement holding it, with `{tool}` where the tool is named.
    pub means: &'static str,
}

impl Told {
    /// What the status means, in the words of `tool`, `sv` or `cv`.
    pub fn means_for(&self, tool: &str) -> String {
        self.means.replace("{tool}", tool)
    }
}

/// Whose an observation is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Actor {
    /// `sv`'s own checks.
    Sv,
    /// The app's own tests, which the AI coding tool wrote.
    AppTests,
    /// The app's owner, in their own words.
    Owner,
    /// The AI coding tool that wrote the app.
    AiTool,
}

/// How `status`, as `report.json` writes it, is told; `None` for *not verified*, and for a status this `sv` does not
/// know, which is then listed as nothing observed rather than guessed at.
pub fn told(status: &str) -> Option<Told> {
    let t = |method, actor, concluded, means| {
        Some(Told {
            method,
            actor,
            concluded,
            means,
        })
    };
    match status {
        "needs-attention" => t(
            "TEST",
            Actor::Sv,
            Some(("not-satisfied", "fail")),
            "An automated check of {tool}'s found something and named this requirement.",
        ),
        "checked" => t(
            "TEST",
            Actor::Sv,
            Some(("satisfied", "pass")),
            "An automated check of {tool}'s that names this requirement ran and was satisfied. It is one check, not a \
             verification of everything the requirement asks.",
        ),
        "checked-in-part" => t(
            "TEST",
            Actor::Sv,
            None,
            "Checks of {tool}'s that name this requirement ran and were satisfied, and each tried only part of what it \
             asks, so {tool} concludes nothing about the requirement as a whole.",
        ),
        "app-tested" => t(
            "TEST",
            Actor::AppTests,
            None,
            "The app's own tests name this requirement and passed. The AI coding tool wrote them, and {tool} does not read \
             whether they ask what the requirement asks, so {tool} concludes nothing.",
        ),
        "documented" => t(
            "EXAMINE",
            Actor::Owner,
            None,
            "The owner answered this requirement's question in the app's security notes, which {tool} read. A written \
             answer, not a check of the app, so {tool} concludes nothing.",
        ),
        "by-hand" => t(
            "INTERVIEW",
            Actor::Owner,
            None,
            "The owner checked this by hand and recorded what they saw. Their word, which {tool} does not repeat, so sv \
             concludes nothing.",
        ),
        "attested" => t(
            "INTERVIEW",
            Actor::Owner,
            None,
            "The owner answered a design question about this requirement. Their word, not a check, so {tool} concludes \
             nothing.",
        ),
        "stated" => t(
            "INTERVIEW",
            Actor::AiTool,
            None,
            "The AI coding tool that wrote the app answered a design question about this requirement: the author's own \
             word about its work, not a check, so {tool} concludes nothing.",
        ),
        _ => None,
    }
}

/// A UUID made from `parts` alone, so the same parts always give the same one: the first sixteen bytes of a SHA-256,
/// marked as a name-based (version 5) UUID as OSCAL's pattern requires. The parts are hashed as a JSON list, so two
/// lists that read the same end to end (`a/b` and `c`, `a` and `b/c`) are still told apart.
fn uuid(parts: &[&str]) -> String {
    let hex = sv_check::report_seal::sha256(json!(parts).to_string().as_bytes());
    let mut b: Vec<u8> = (0..16)
        .map(|i| u8::from_str_radix(&hex[2 * i..2 * i + 2], 16).expect("hex"))
        .collect();
    b[6] = (b[6] & 0x0f) | 0x50;
    b[8] = (b[8] & 0x3f) | 0x80;
    let h: String = b.iter().map(|x| format!("{x:02x}")).collect();
    format!(
        "{}-{}-{}-{}-{}",
        &h[0..8],
        &h[8..12],
        &h[12..16],
        &h[16..20],
        &h[20..32]
    )
}

/// An ASVS id as an OSCAL control id: `V6.2.1` is `v6.2.1`.
fn control_id(asvs: &str) -> String {
    asvs.to_ascii_lowercase()
}

fn prop(name: &str, value: &str) -> Value {
    json!({ "name": name, "ns": NS, "value": value })
}

/// A finding as the export names it. In order of rule, then fingerprint: neither moves when code does.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
struct Named {
    rule: String,
    /// Empty when it has none.
    fingerprint: String,
    /// For reading only: empty when the report does not say which title is this finding's.
    title: String,
}

/// The titles of the report's findings, by rule and fingerprint: a requirement's row holds those two and no title.
#[derive(Default)]
struct Titles(std::collections::BTreeMap<(String, String), std::collections::BTreeSet<String>>);

impl Titles {
    /// `sv` keeps its findings at the top of the report; `cv` keeps its own under `checked` and its outside tools' under
    /// `outside_tools`.
    fn of(report: &Value) -> Self {
        let mut titles = Self::default();
        for f in [
            &report["findings"],
            &report["checked"]["findings"],
            &report["outside_tools"]["findings"],
        ]
        .into_iter()
        .filter_map(Value::as_array)
        .flatten()
        {
            let (Some(rule), Some(title)) = (f["rule_id"].as_str(), f["title"].as_str()) else {
                continue;
            };
            let fingerprint = f["fingerprint"].as_str().unwrap_or("");
            titles
                .0
                .entry((rule.to_owned(), fingerprint.to_owned()))
                .or_default()
                .insert(title.to_owned());
        }
        titles
    }

    /// The title of the finding with this rule and fingerprint; empty when there is none, or more than one, since a
    /// title that may be another finding's is worse than none.
    fn title(&self, rule: &str, fingerprint: &str) -> String {
        let mut all = self
            .0
            .get(&(rule.to_owned(), fingerprint.to_owned()))
            .into_iter()
            .flatten();
        match (all.next(), all.next()) {
            (Some(one), None) => one.clone(),
            _ => String::new(),
        }
    }
}

/// The findings a requirement's row names against it, as the report names them (backlog 0754), in an order that does
/// not follow where they are in the code (backlog 1049). `sv`'s rows give rule ids in `findings` and the fingerprints,
/// in the same order, in `finding_fingerprints`; `cv`'s give each finding as an object holding both.
fn named_findings(row: &Value, titles: &Titles) -> Vec<Named> {
    let fingerprints = row["finding_fingerprints"].as_array();
    let mut named: Vec<Named> = row["findings"]
        .as_array()
        .into_iter()
        .flatten()
        .enumerate()
        .filter_map(|(i, f)| {
            let (rule, fingerprint) = match f.as_str() {
                Some(rule) => (
                    rule,
                    fingerprints
                        .and_then(|all| all.get(i))
                        .and_then(Value::as_str)
                        .unwrap_or(""),
                ),
                None => (
                    f["rule_id"].as_str()?,
                    f["fingerprint"].as_str().unwrap_or(""),
                ),
            };
            Some(Named {
                rule: rule.to_owned(),
                fingerprint: fingerprint.to_owned(),
                title: titles.title(rule, fingerprint),
            })
        })
        .collect();
    named.sort();
    named
}

/// `named` in words, for a description: a tool that signs or compares an export may read descriptions and no
/// properties, and one finding exchanged for another has to show there too (backlog 1049). No title, since a new version
/// of the tool may reword one when nothing about the app changed.
fn found_in_words(found: usize, named: &[Named]) -> String {
    let mut says = format!(" Findings named against it in the report: {found}.");
    if !named.is_empty() {
        let each: Vec<String> = named
            .iter()
            .map(|n| {
                let fingerprint = if n.fingerprint.is_empty() {
                    "no fingerprint"
                } else {
                    &n.fingerprint
                };
                format!(
                    "{} ({})",
                    word::in_markup(&n.rule),
                    word::in_markup(fingerprint)
                )
            })
            .collect();
        says.push_str(&format!(" By rule and fingerprint: {}.", each.join(", ")));
    }
    says
}

/// The properties that name each finding: `finding-rule` and, where it has them, `finding-fingerprint` and
/// `finding-title`, sharing a group so a reader keeps them together.
fn finding_props(named: &[Named]) -> Vec<Value> {
    let mut props = Vec::new();
    for (i, n) in named.iter().enumerate() {
        let group = format!("finding-{}", i + 1);
        for (name, value) in [
            ("finding-rule", n.rule.clone()),
            ("finding-fingerprint", n.fingerprint.clone()),
            ("finding-title", word::plain(&n.title)),
        ] {
            if value.is_empty() {
                continue;
            }
            let mut one = prop(name, &value);
            one["group"] = json!(group);
            props.push(one);
        }
    }
    props
}

/// How the document names the tool that wrote the report and what it assessed: `sv`'s words exactly as they always were,
/// and `cv`'s (backlog 0735).
struct Voice {
    tool: &'static str,
    title: &'static str,
    product: &'static str,
    /// What was assessed, after "the OWASP ASVS 5.0.0 requirements".
    scope: &'static str,
    /// The import-ap remark.
    plan: &'static str,
    /// The no-plan resource's description.
    no_plan: &'static str,
}

const SV: Voice = Voice {
    tool: "sv",
    title: "sv (StackVet)",
    product: "StackVet",
    scope: "that apply",
    plan: "sv writes no assessment plan: the plan is ASVS 5.0.0 at the app's target level, as the report says.",
    no_plan: "sv writes no OSCAL assessment plan. What was assessed is OWASP ASVS 5.0.0 at the app's target level; what applied and why is in sv's report.",
};

const CV: Voice = Voice {
    tool: "cv",
    title: "cv (ConfigVet)",
    product: "ConfigVet",
    scope: "that cv's rules name",
    plan: "cv writes no assessment plan: what it assessed is the ASVS 5.0.0 requirements its rules name, in the deployment files it read, as the report says.",
    no_plan: "cv writes no OSCAL assessment plan. What was assessed is the OWASP ASVS 5.0.0 requirements cv's rules name, in the deployment files it read; what it read and why is in cv's report.",
};

/// The OSCAL assessment-results document for `report` (a `report.json`), with the 800-53 `crosswalk`.
pub fn assessment_results(
    report: &Value,
    crosswalk: &Value,
    provenance: &Provenance,
) -> Result<Value> {
    let voice = match report["tool"].as_str() {
        None | Some("sv") => &SV,
        Some("cv") => &CV,
        Some(other) => bail!("the report was written by {other}, which this export does not know"),
    };
    let tool = voice.tool;
    let app_name = report["app_name"].as_str().filter(|n| !n.trim().is_empty());
    let app = app_name.unwrap_or("the app");
    // What is about the same thing keeps its uuid from one report of the app to the next, so what somebody signed about
    // it can still name it (backlog 1049). The app's name is all the report has to know it by; with none, nothing says
    // two reports are of one app, and the uuids are the report's own.
    let known_by = match app_name {
        Some(name) => ["app", name],
        None => ["report", provenance.report_sha256.as_str()],
    };
    let id = |name: &str| uuid(&[tool, known_by[0], known_by[1], name]);
    // The document and its result are this report's alone: each run is an assessment of its own.
    let id_of_this_report = |name: &str| uuid(&[tool, "report", &provenance.report_sha256, name]);
    let started = report["run_record"]["started"].as_str().context(
        "the report does not say when its run started, which OSCAL needs for every observation",
    )?;
    // `sv` keeps its version under `sv`; `cv` at the top of its report.
    let sv = if tool == "sv" { &report["sv"] } else { report };
    let sv_version = sv["version"].as_str().unwrap_or("unknown");
    let sv_commit = sv["commit"].as_str().unwrap_or("unknown");
    let text = &report["requirement_text"];
    let rows: Vec<&Value> = report["requirements"]
        .as_array()
        .context("the report lists no requirements")?
        .iter()
        // ASVS only: the crosswalk is ASVS's. AISVS and Secure by Design stay in report.json (ADR-156, Consequences).
        .filter(|r| {
            r["id"].as_str().is_some_and(|i| {
                i.starts_with('V') && i[1..].starts_with(|c: char| c.is_ascii_digit())
            })
        })
        .collect();
    if rows.is_empty() {
        bail!("the report holds no ASVS requirement that applies, so there is nothing to export");
    }
    let nist_source = crosswalk["catalog"]["source"].as_str().unwrap_or("");

    let mut people = word::People::default();
    let set_aside = word::set_aside(report, tool, started, &mut people, &id)?;

    let titles = Titles::of(report);

    let mut objectives = Vec::new();
    let mut observations = Vec::new();
    let mut findings = Vec::new();
    let mut counts: std::collections::BTreeMap<&str, usize> = Default::default();
    for row in &rows {
        let rid = row["id"].as_str().expect("filtered on it");
        let status = row["status"].as_str().unwrap_or("not-verified");
        *counts.entry(status).or_default() += 1;
        let cid = control_id(rid);
        let objective_id = format!("{cid}_obj");
        let words = row["description"]
            .as_str()
            .or_else(|| text[rid].as_str())
            .unwrap_or("The requirement's text was not in the report.");
        let related: Vec<Value> = crosswalk["requirements"][rid]
            .as_object()
            .map(|pairs| {
                pairs
                    .iter()
                    .map(|(control, because)| {
                        let c = &crosswalk["controls"][control];
                        json!({
                            "href": format!("{nist_source}#{control}"),
                            "rel": "related",
                            "text": format!(
                                "NIST SP 800-53 {} {}: asks the same thing in part ({}); not assessed as a control",
                                c["label"].as_str().unwrap_or(control),
                                c["title"].as_str().unwrap_or(""),
                                because.as_str().unwrap_or("")
                            ),
                        })
                    })
                    .collect()
            })
            .unwrap_or_default();
        let mut objective = json!({
            "control-id": cid,
            "description": format!("OWASP ASVS 5.0.0 {rid}"),
            "parts": [{ "id": objective_id, "name": "objective", "prose": words }],
            "props": [prop(&format!("{tool}-status"), status)],
            "remarks": match told(status) {
                Some(t) => format!("{tool}'s status: {status}. {}", t.means_for(tool)),
                None => format!("{tool}'s status: {status}. Nothing assessed this requirement: not a pass, and not a failure."),
            },
        });
        if !related.is_empty() {
            objective["links"] = Value::Array(related);
        }
        objectives.push(objective);

        let Some(t) = told(status) else { continue };
        let evidence: Vec<String> = [
            "checked_by",
            "tested_by",
            "documented_by",
            "attested_by",
            "by_hand",
            "supported_by",
        ]
        .iter()
        .flat_map(|field| row[*field].as_array().into_iter().flatten())
        .filter_map(|c| c["check_id"].as_str().map(str::to_owned))
        .collect();
        // The words this status rests on, when it rests on one: a requirement checked by hand may have the AI coding tool's
        // answer beside it, which is not whose word this observation is.
        let words = word::behind(row, status);
        let whose: Vec<&str> = if words.is_empty() {
            ["attested_by", "by_hand", "documented_by"]
                .iter()
                .flat_map(|field| row[*field].as_array().into_iter().flatten())
                .filter_map(|c| c["whose"].as_str())
                .collect()
        } else {
            words.iter().filter_map(|c| c["whose"].as_str()).collect()
        };
        let named = named_findings(row, &titles);
        let found = row["findings"].as_array().map_or(0, Vec::len);
        let mut description = t.means_for(tool);
        if !evidence.is_empty() {
            description.push_str(&format!(" What it rests on: {}.", evidence.join(", ")));
        }
        let in_words = if found > 0 {
            found_in_words(found, &named)
        } else {
            String::new()
        };
        description.push_str(&in_words);
        if let Some(who) = whose.first() {
            description.push_str(&format!(" Whose word: {who}."));
        }
        let actors = match t.actor {
            Actor::Sv => {
                vec![json!({ "type": "assessment-platform", "actor-uuid": id("platform/sv") })]
            }
            Actor::AppTests => {
                vec![json!({ "type": "tool", "actor-uuid": id("component/app-tests") })]
            }
            Actor::AiTool => {
                vec![json!({ "type": "tool", "actor-uuid": id("component/ai-tool") })]
            }
            Actor::Owner => people.actors(&words, &id),
        };
        let observation_uuid = id(&format!("observation/{rid}"));
        let mut observation = json!({
            "uuid": observation_uuid,
            "title": format!("{rid}: {status}"),
            "description": description,
            "methods": [t.method],
            "origins": [{ "actors": actors.clone() }],
            "collected": started,
        });
        if !named.is_empty() {
            observation["props"] = Value::Array(finding_props(&named));
        }
        if matches!(t.actor, Actor::Owner | Actor::AiTool) {
            let given: Vec<&Value> = words.iter().map(|c| &c["word"]).collect();
            word::date(&mut observation, &given, started, tool);
        }
        observations.push(observation);
        if let Some((state, reason)) = t.concluded {
            findings.push(json!({
                "uuid": id(&format!("finding/{rid}")),
                "title": format!("{rid}: {status}"),
                "description": format!(
                    "{} {tool}'s conclusion is for this ASVS requirement's own objective only, not for any NIST SP \
                     800-53 control linked to it.{in_words}",
                    t.means_for(tool)
                ),
                "origins": [{ "actors": actors }],
                "target": {
                    "type": "objective-id",
                    "target-id": objective_id,
                    "status": { "state": state, "reason": reason },
                },
                "related-observations": std::iter::once(&observation_uuid)
                    .chain(set_aside.accepted(&named))
                    .map(|uuid| json!({ "observation-uuid": uuid }))
                    .collect::<Vec<_>>(),
            }));
        }
    }

    let about_set_aside = if set_aside.observations.is_empty() {
        ""
    } else {
        " A finding a person set aside is an observation of that person's word; a risk they accepted is still not \
         satisfied, and is not an authorizing official's acceptance."
    };
    observations.extend(set_aside.observations);

    let count_line = counts
        .iter()
        .map(|(s, n)| format!("{n} {s}"))
        .collect::<Vec<_>>()
        .join(", ");
    let mut metadata_props = vec![
        prop(&format!("{tool}-version"), sv_version),
        prop(&format!("{tool}-commit"), sv_commit),
    ];
    // `cv` does not record whether it was built with changes not committed.
    if tool == "sv" {
        metadata_props.push(prop(
            "sv-uncommitted-changes",
            if sv["uncommitted_changes"].as_bool().unwrap_or(false) {
                "true"
            } else {
                "false"
            },
        ));
    }
    metadata_props.push(prop("report-sha256", &provenance.report_sha256));
    if let Some(run) = report["run_record"]["run_id"]
        .as_str()
        .filter(|r| !r.is_empty())
    {
        metadata_props.push(prop("run-id", run));
    }
    if let Some(seal) = &provenance.seal {
        metadata_props.push(prop("report-seal", seal));
    }
    if let Some((commit, changed)) = &provenance.app_commit {
        metadata_props.push(prop("app-commit", commit));
        metadata_props.push(prop(
            "app-uncommitted-changes",
            if *changed { "true" } else { "false" },
        ));
    }
    if let Some(image) = &provenance.image {
        metadata_props.push(prop("image", image));
    }
    let not_said = if provenance.app_commit.is_none() {
        " The app's commit was not recorded with this export."
    } else {
        ""
    };

    // The app's tests and the AI coding tool are only ever `sv`'s observers; `cv` reads deployment files alone.
    let mut components = vec![json!({
        "uuid": id("component/sv"),
        "type": "software",
        "title": voice.title,
        "description": format!("{tool} {sv_version}, commit {sv_commit}: the checks that wrote the report."),
        "status": { "state": "operational" },
    })];
    if tool == "sv" {
        components.push(json!({
            "uuid": id("component/app-tests"),
            "type": "software",
            "title": "The app's own tests",
            "description": "The tests in the app's own code, written by the AI coding tool and run by the app's own command.",
            "status": { "state": "operational" },
        }));
        components.push(json!({
            "uuid": id("component/ai-tool"),
            "type": "software",
            "title": "The AI coding tool that wrote the app",
            "description": "Its answers to design questions are its own word about its work.",
            "status": { "state": "operational" },
        }));
    }

    let mut document = json!({
        "assessment-results": {
            "uuid": id_of_this_report("document"),
            "metadata": {
                "title": format!("{} results for {app} against OWASP ASVS 5.0.0", voice.product),
                "last-modified": started,
                "version": format!("{tool} {sv_version} (commit {sv_commit})"),
                "oscal-version": OSCAL_VERSION,
                "props": metadata_props,
                "parties": people.parties(app, &id),
                "remarks": format!(
                    "Written by {tool} from its report of {app} (ADR-156). Only 'checked' is concluded as satisfied and only \
                     'needs attention' as not satisfied, each for an ASVS requirement's own objective; every other \
                     status is an observation with no conclusion, and 'not verified' is neither a pass nor a failure. \
                     NIST SP 800-53 controls appear only as related links, never as assessed controls. A finding's \
                     uuid names the requirement it is about and is the same in every report of this app, so it does not say \
                     what was found: the rules and fingerprints in its description do.{about_set_aside}{not_said}"
                ),
            },
            // OSCAL allows objectives defined in place only here, beside the results, not inside one.
            "local-definitions": { "objectives-and-methods": objectives },
            "import-ap": {
                "href": format!("#{}", id("resource/no-plan")),
                "remarks": voice.plan,
            },
            "results": [{
                "uuid": id_of_this_report("result"),
                "title": format!("{tool}'s report of {app}"),
                "description": match report["target_level"].as_u64() {
                    Some(level) if tool == "sv" => format!(
                        "The ASVS 5.0.0 requirements that apply to {app} at level {level}, with what sv's report holds for \
                         each: {count_line}."
                    ),
                    _ if tool == "sv" => format!(
                        "The ASVS 5.0.0 requirements that apply to {app} at level 0, with what sv's report holds for \
                         each: {count_line}."
                    ),
                    _ => format!(
                        "The ASVS 5.0.0 requirements {} for {app}, with what {tool}'s report holds for each: \
                         {count_line}.",
                        voice.scope
                    ),
                },
                "start": started,
                "local-definitions": {
                    "components": components,
                    "assessment-assets": {
                        "assessment-platforms": [{
                            "uuid": id("platform/sv"),
                            "title": voice.title,
                            "uses-components": [{ "component-uuid": id("component/sv") }],
                        }],
                    },
                },
                "reviewed-controls": {
                    "description": format!("The OWASP ASVS 5.0.0 requirements {}, by their ids made lower case. No NIST SP 800-53 control is reviewed here.", voice.scope),
                    "control-selections": [{
                        "include-controls": rows.iter().map(|r| json!({ "control-id": control_id(r["id"].as_str().unwrap_or("")) })).collect::<Vec<_>>(),
                    }],
                },
                "observations": observations,
                "findings": findings,
            }],
            "back-matter": {
                "resources": [
                    {
                        "uuid": id("resource/no-plan"),
                        "title": "No assessment plan",
                        "description": voice.no_plan,
                    },
                    {
                        "uuid": id("resource/asvs"),
                        "title": "OWASP Application Security Verification Standard 5.0.0",
                        "description": "The requirements each objective quotes, CC BY-SA 4.0, OWASP Foundation.",
                        "rlinks": [{ "href": "https://github.com/OWASP/ASVS/releases/tag/v5.0.0_release" }],
                    },
                    {
                        "uuid": id("resource/nist-800-53"),
                        "title": format!(
                            "NIST SP 800-53 Rev. 5, version {}",
                            crosswalk["catalog"]["version"].as_str().unwrap_or("unknown")
                        ),
                        "description": "The catalog the related controls are named from, through sv's crosswalk (data/asvs-800-53-crosswalk.json).",
                        "rlinks": [{ "href": nist_source }],
                    },
                ],
            },
        }
    });
    // OSCAL has no empty list: every array in NIST's schema has `minItems: 1`, and a result that observed or concluded
    // nothing leaves the key out (backlog 0841). A report whose rows are all *not verified* has no observation, and one
    // with no *checked* or *needs attention* row has no finding; nothing is made up to fill either (ADR-156).
    let result = document["assessment-results"]["results"][0]
        .as_object_mut()
        .expect("written just above as an object");
    for key in ["observations", "findings"] {
        if result[key].as_array().is_some_and(Vec::is_empty) {
            result.remove(key);
        }
    }
    Ok(document)
}
