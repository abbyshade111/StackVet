//! A report's findings under two published lists of weaknesses, the OWASP Top 10 and the CWE Top 25, as one page
//! (ADR-193, backlog 1093). Written only when asked (`sv export --weaknesses`), from a `report.json`.
//!
//! A finding is under a heading when one of its CWE numbers is on that heading's own list, and never by judgment. An
//! empty heading reads as a pass, and is not one, so beside what was found the page says how many of the heading's
//! weaknesses `sv` has a rule for reading code for, and names what did not run. It credits nothing.

use crate::markdown::{cell, code, inert};
use anyhow::{Context, Result};
use serde_json::Value;
use std::collections::BTreeSet;

/// One of `sv`'s rules for reading code, with the weaknesses it looks for.
pub struct CodeRule {
    pub id: String,
    pub cwe: Vec<String>,
}

/// The page for `report`, a `report.json`. `lists` is `data/weakness-lists.json`; `rules` are the rules `sv` keeps as
/// data; `sv` is the version writing this, whose rules those are.
pub fn page(report: &Value, lists: &Value, rules: &[CodeRule], sv: &str) -> Result<String> {
    let findings = report["findings"]
        .as_array()
        .context("the report has no list of findings")?;
    let rows: Vec<Row> = findings
        .iter()
        .map(|f| Row::of(f, report))
        .collect::<Result<_>>()?;
    let lists: Vec<List> = lists["lists"]
        .as_array()
        .context("data/weakness-lists.json holds no lists")?
        .iter()
        .map(List::of)
        .collect::<Result<_>>()?;

    let mut out = format!(
        "# Weakness lists: {}\n\n",
        inert(text(&report["app_name"])).replace(['\n', '\r'], " ")
    );
    let made_by = crate::MadeBy {
        version: text(&report["sv"]["version"]).to_owned(),
        commit: text(&report["sv"]["commit"]).to_owned(),
        uncommitted_changes: false,
    }
    .describe();
    out.push_str(&format!(
        "From the report `sv` {} wrote{}.",
        inert(&made_by),
        match text(&report["generated"]) {
            "" => String::new(),
            when => format!(" on {}", inert(when)),
        }
    ));
    if made_by != sv {
        out.push_str(&format!(
            " This page was written by `sv` {sv}, and the rules it counts are that version's."
        ));
    }
    out.push_str("\n\n");

    let to_fix = rows.iter().filter(|r| r.listed == TO_FIX).count();
    let names = lists
        .iter()
        .map(List::title)
        .collect::<Vec<_>>()
        .join(", and the ");
    let apart = rows.len() - to_fix;
    out.push_str(&format!(
        "This page puts the report's findings under the {names}. The report has **{} to fix**{}.\n\n",
        things(to_fix),
        if apart == 0 {
            String::new()
        } else {
            format!(", and lists {apart} more apart, such as those in test code and those only worth knowing")
        },
    ));
    out.push_str(
        "**A row with nothing in it is not a pass.** These are lists of common weaknesses, not standards, so an app cannot \
         meet one or pass it. What applies to this app, and what is known of each requirement, is in `compliance.md`.\n\n\
         **The last column counts one kind of check:** StackVet's rules that read code, each only in the languages it was \
         written for. The checks of the running app and of its settings, the comparison with known vulnerabilities, and the \
         outside tools find weaknesses on these lists too, and StackVet has no list of which. So \"no\" there means that no \
         rule reads code for it, and not that nothing could find it.\n\n\
         A finding is under a heading when one of its CWE numbers (MITRE's numbers for kinds of weakness) is on that \
         heading's own list. One with several numbers can be under more than one, so the rows can add up to more than \
         there is.\n\n",
    );

    for list in &lists {
        list.write(&mut out, &rows, rules, report);
    }
    on_no_list(&mut out, &rows, &lists);
    set_aside(&mut out, report, &lists);
    not_examined(&mut out, report);
    out.push_str("## Where the lists come from\n\n");
    for list in &lists {
        out.push_str(&format!(
            "- **{}**, read on {} from <{}>. {}\n",
            list.title(),
            list.read_on,
            list.url,
            list.license
        ));
    }
    Ok(out)
}

const TO_FIX: &str = "to-fix";

fn text(value: &Value) -> &str {
    value.as_str().unwrap_or("")
}

fn strings(value: &Value) -> Vec<String> {
    value
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .map(str::to_owned)
        .collect()
}

fn things(n: usize) -> String {
    format!("{n} thing{}", if n == 1 { "" } else { "s" })
}

/// One finding of the report's, as a line shows it.
struct Row {
    title: String,
    severity: String,
    place: String,
    listed: String,
    cwe: BTreeSet<String>,
    /// The other problems on the same line of code, each with its own numbers: the finding names all of theirs too.
    beside: Vec<(String, BTreeSet<String>)>,
    /// Who accepted it as a risk, and when.
    accepted: Option<String>,
}

impl Row {
    fn of(f: &Value, report: &Value) -> Result<Self> {
        let listed = f["listed"].as_str().context(
            "this report does not say which of its findings are things to fix, because an older `sv` wrote it; write \
             the report again with `sv report`",
        )?;
        let accepted = report["set_aside"]
            .as_array()
            .into_iter()
            .flatten()
            .find(|s| {
                s["verdict"] == sv_check::review::ACCEPTED_RISK
                    && !text(&f["fingerprint"]).is_empty()
                    && s["finding"]["fingerprint"] == f["fingerprint"]
                    && s["finding"]["rule_id"] == f["rule_id"]
            })
            .map(|s| format!("{} on {}", text(&s["by"]), text(&s["on"])));
        Ok(Row {
            title: text(&f["title"]).to_owned(),
            severity: text(&f["severity"]).to_owned(),
            place: place(f),
            listed: listed.to_owned(),
            cwe: strings(&f["cwe"]).into_iter().collect(),
            beside: f["also_on_this_line"]
                .as_array()
                .into_iter()
                .flatten()
                .map(|o| {
                    (
                        text(&o["title"]).to_owned(),
                        strings(&o["cwe"]).into_iter().collect(),
                    )
                })
                .collect(),
            accepted,
        })
    }

    /// The finding as one line, naming those of its numbers that are in `of`, or all of them when it is `None`.
    ///
    /// A finding names the numbers of every problem on its line of code. When the ones asked about are all another
    /// problem's, that problem leads: its words are what the heading is about.
    fn line(&self, of: Option<&BTreeSet<String>>) -> String {
        let shared = |cwe: &BTreeSet<String>| -> BTreeSet<String> {
            cwe.iter()
                .filter(|c| of.is_none_or(|of| of.contains(*c)))
                .cloned()
                .collect()
        };
        let named = |title: &str, numbers: &BTreeSet<String>| {
            if numbers.is_empty() {
                return inert(title);
            }
            let numbers: Vec<&str> = numbers.iter().map(String::as_str).collect();
            format!("{} ({})", inert(title), inert(&numbers.join(", ")))
        };
        let all = shared(&self.cwe);
        let beside: Vec<(&str, BTreeSet<String>)> = self
            .beside
            .iter()
            .map(|(title, cwe)| (title.as_str(), shared(cwe)))
            .filter(|(_, theirs)| !theirs.is_empty())
            .collect();
        let theirs: BTreeSet<String> = beside.iter().flat_map(|(_, c)| c.clone()).collect();
        let others: Vec<String> = beside.iter().map(|(t, c)| named(t, c)).collect();
        let mut out = format!("- [{}] ", inert(&self.severity));
        if of.is_some() && !others.is_empty() && all == theirs {
            out.push_str(&format!(
                "{}, {}, on the same line as: {}",
                others.join("; "),
                self.place,
                inert(&self.title)
            ));
        } else {
            out.push_str(&format!("{}, {}", named(&self.title, &all), self.place));
            if !others.is_empty() {
                out.push_str(&format!("; on the same line: {}", others.join("; ")));
            }
        }
        if self.listed != TO_FIX {
            out.push_str("; listed apart");
        }
        if let Some(who) = &self.accepted {
            out.push_str(&format!("; accepted as a risk by {}", inert(who)));
        }
        out.replace(['\n', '\r'], " ") + "\n"
    }
}

fn place(f: &Value) -> String {
    let file = text(&f["location"]["file"]);
    let location = sv_check::Location {
        file: file.to_owned(),
        line: 1,
    };
    if location.is_file() {
        code(&format!(
            "{file}:{}",
            f["location"]["line"].as_u64().unwrap_or(1)
        ))
    } else {
        file.to_owned()
    }
}

/// One heading of a list: a category of the Top 10, or an entry of the Top 25.
struct Heading {
    id: String,
    name: String,
    cwe: BTreeSet<String>,
}

struct List {
    name: String,
    edition: String,
    url: String,
    read_on: String,
    license: String,
    headings: Vec<Heading>,
}

impl List {
    fn of(list: &Value) -> Result<Self> {
        let must = |key: &str| {
            list[key]
                .as_str()
                .map(str::to_owned)
                .with_context(|| format!("a list in data/weakness-lists.json has no `{key}`"))
        };
        Ok(List {
            name: must("name")?,
            edition: must("edition")?,
            url: must("url")?,
            read_on: must("read_on")?,
            license: must("license")?,
            headings: list["headings"]
                .as_array()
                .context("a list in data/weakness-lists.json has no headings")?
                .iter()
                .map(|h| Heading {
                    id: text(&h["id"]).to_owned(),
                    name: text(&h["name"]).to_owned(),
                    cwe: strings(&h["cwe"]).into_iter().collect(),
                })
                .collect(),
        })
    }

    fn title(&self) -> String {
        format!("{}, {} edition", self.name, self.edition)
    }

    fn holds(&self, cwe: &BTreeSet<String>) -> bool {
        self.headings.iter().any(|h| !h.cwe.is_disjoint(cwe))
    }

    fn write(&self, out: &mut String, rows: &[Row], rules: &[CodeRule], report: &Value) {
        out.push_str(&format!("## {}\n\n", self.title()));
        // An entry of the Top 25 is one weakness, and says which; a category of the Top 10 is many.
        let one_each = self.headings.iter().all(|h| h.cwe.len() == 1);
        out.push_str(if one_each {
            "| | Weakness | To fix | Listed apart | Does a rule that reads code look for it? |\n|---|---|---|---|---|\n"
        } else {
            "| | Category | To fix | Listed apart | Of its weaknesses, those a rule that reads code looks for |\n|---|---|---|---|---|\n"
        });
        for h in &self.headings {
            let under: Vec<&Row> = rows.iter().filter(|r| !h.cwe.is_disjoint(&r.cwe)).collect();
            let to_fix = under.iter().filter(|r| r.listed == TO_FIX).count();
            let name = if one_each {
                format!("{} ({})", h.name, h.cwe.iter().next().map_or("", |c| c))
            } else {
                h.name.clone()
            };
            out.push_str(&format!(
                "| {} | {} | {to_fix} | {} | {} |\n",
                cell(&h.id),
                cell(&name),
                under.len() - to_fix,
                looked_for(h, rules, report, one_each)
            ));
        }
        out.push('\n');
        for h in &self.headings {
            let mut under: Vec<&Row> = rows.iter().filter(|r| !h.cwe.is_disjoint(&r.cwe)).collect();
            if under.is_empty() {
                continue;
            }
            // The things to fix first, each part in the report's own order, worst first.
            under.sort_by_key(|r| r.listed != TO_FIX);
            out.push_str(&format!("### {} {}\n\n", h.id, h.name));
            for row in under {
                out.push_str(&row.line(Some(&h.cwe)));
            }
            out.push('\n');
        }
    }
}

/// How much of a heading `sv`'s rules for reading code look for, and whether they ran.
fn looked_for(h: &Heading, rules: &[CodeRule], report: &Value, one_each: bool) -> String {
    let with = |ran_only: bool| -> usize {
        h.cwe
            .iter()
            .filter(|c| {
                rules
                    .iter()
                    .any(|r| r.cwe.contains(c) && (!ran_only || ran(&r.id, report)))
            })
            .count()
    };
    let (have, looked) = (with(false), with(true));
    match (one_each, have) {
        (true, 0) => "no".to_owned(),
        (true, _) if looked == 0 => "yes, and it did not run".to_owned(),
        (true, _) => "yes".to_owned(),
        (false, 0) => format!("none of {}", h.cwe.len()),
        (false, _) if looked == have => format!("{have} of {}", h.cwe.len()),
        (false, _) => format!("{have} of {}; rules for {looked} ran", h.cwe.len()),
    }
}

/// Whether the report says the rule ran, by the longest entry of `examined` its id starts with, as that list says to
/// read it. A rule no entry speaks for was not looked for.
fn ran(rule: &str, report: &Value) -> bool {
    report["examined"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|e| {
            e["rules"]
                .as_str()
                .is_some_and(|p| !p.is_empty() && rule.starts_with(p))
        })
        .max_by_key(|e| text(&e["rules"]).len())
        .is_some_and(|e| matches!(text(&e["state"]), "ran" | "partly"))
}

fn on_no_list(out: &mut String, rows: &[Row], lists: &[List]) {
    let left: Vec<&Row> = rows
        .iter()
        .filter(|r| !lists.iter().any(|l| l.holds(&r.cwe)))
        .collect();
    if left.is_empty() {
        return;
    }
    out.push_str(&format!(
        "## On neither list: {}\n\nNone of these has a CWE number that either list holds, or it has no number at all. That says \
         nothing about how serious it is. A number close to one on a list, such as a narrower kind of the same weakness, \
         is not counted as being on it.\n\n",
        left.len()
    ));
    for row in left {
        out.push_str(&row.line(None));
    }
    out.push('\n');
}

/// What a person set aside as a false alarm: counted nowhere above, and named so that nobody takes it for not found.
fn set_aside(out: &mut String, report: &Value, lists: &[List]) {
    let aside: Vec<&Value> = report["set_aside"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|s| s["verdict"] == sv_check::review::FALSE_ALARM)
        .collect();
    if aside.is_empty() {
        return;
    }
    out.push_str(&format!(
        "## Set aside as false alarms: {}\n\nA check found each of these, and a person said it is not a problem. None is \
         counted above.\n\n",
        aside.len()
    ));
    for s in aside {
        let f = &s["finding"];
        let cwe: BTreeSet<String> = strings(&f["cwe"]).into_iter().collect();
        let under: Vec<String> = lists
            .iter()
            .flat_map(|l| l.headings.iter().map(move |h| (l, h)))
            .filter(|(_, h)| !h.cwe.is_disjoint(&cwe))
            .map(|(l, h)| format!("{} {}", l.name, h.id))
            .collect();
        let line = format!(
            "- {}, {}: set aside by {} on {}. {}{}",
            inert(text(&f["title"])),
            place(f),
            inert(text(&s["by"])),
            inert(text(&s["on"])),
            inert(text(&s["why"])),
            if under.is_empty() {
                String::new()
            } else {
                format!(" (It would be under {}.)", under.join(", "))
            }
        );
        out.push_str(&(line.replace(['\n', '\r'], " ") + "\n"));
    }
    out.push('\n');
}

/// What the report says was not examined, by name alone: the reasons are written to the app's owner, and can name a
/// folder of theirs, and this page is for handing on.
fn not_examined(out: &mut String, report: &Value) {
    let gaps: Vec<&Value> = report["gaps"].as_array().into_iter().flatten().collect();
    if gaps.is_empty() {
        return;
    }
    out.push_str(
        "## What was not examined\n\nWhy, for each, is in the report, in `not-examined.md`.\n\n",
    );
    for gap in gaps {
        let line = format!("- {}", inert(text(&gap["what"])));
        out.push_str(&(line.replace(['\n', '\r'], " ") + "\n"));
    }
    out.push('\n');
}

#[cfg(test)]
#[path = "weaknesses_tests.rs"]
mod tests;
