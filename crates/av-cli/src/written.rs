//! What `av report --out <folder>` writes (backlog 0783; ADR-159, Later, 13 December 2026, the owner's five
//! choices): `report.json`, the same as `--json` prints; `report.sarif`, every line under the six groups as a result;
//! and `report.md`, the same as the terminal shows. The folder is sealed as `sv`'s and `cv`'s are (`crate::seal`).
//!
//! `av` writes only when asked, and never inside the app's folder: the tool being watched works there, so a report
//! there would be within its reach, in its `git status`, and read by the next `av report` as files it did not write.
//! Without `--out`, `av report` writes nothing.

use crate::seal;
use av_record::groups::{self, Group, Verdict};
use serde_json::{Value, json};
use std::path::{Component, Path, PathBuf};

/// Why `out` cannot hold `av`'s report of the app in `app`, or nothing when it can. Asked before anything is read,
/// so a run that cannot write says so first. A folder that is not there yet is judged by the nearest folder above it
/// that is, as the computer names it, so a link cannot carry the report into the app's folder.
pub fn refused(out: &Path, app: &Path) -> Option<String> {
    use sv_frameworks::paths::Canonical as _;
    let Ok(app) = app.canonical() else {
        // The run itself says the folder is not there.
        return None;
    };
    let mut there = out.to_path_buf();
    let mut rest: Vec<Component<'_>> = Vec::new();
    let mut parts = out.components().collect::<Vec<_>>();
    while std::fs::symlink_metadata(&there).is_err() {
        let Some(last) = parts.pop() else { break };
        rest.push(last);
        there = parts.iter().collect();
        if there.as_os_str().is_empty() {
            there = PathBuf::from(".");
        }
    }
    if rest.iter().any(|c| !matches!(c, Component::Normal(_))) {
        return Some(format!(
            "--out {} names a folder through .. in its part that is not there yet; give it a folder by a plain path",
            out.display()
        ));
    }
    let Ok(mut real) = there.canonical() else {
        return Some(format!("--out {} cannot be read", out.display()));
    };
    for part in rest.iter().rev() {
        real.push(part);
    }
    if real.starts_with(&app) {
        return Some(format!(
            "--out {} is inside the app's folder, where the tool being watched works; av writes its report outside \
             it. Give --out a folder elsewhere",
            out.display()
        ));
    }
    None
}

/// The page: the terminal's report, as a Markdown page that shows it exactly and renders none of it. Everything a
/// report quotes is hostile text (ADR-159, decision 9): a commit message holding a link or a picture's address must
/// not become one when the page is opened, so the report is one fenced block, its fence longer than any run of
/// backticks inside it, with every character that hides or reorders text written out.
pub fn page(text: &str) -> String {
    let text = sv_report::visible(text);
    let mut longest = 0;
    let mut run = 0;
    for c in text.chars() {
        if c == '`' {
            run += 1;
            longest = longest.max(run);
        } else {
            run = 0;
        }
    }
    let fence = "`".repeat((longest + 1).max(3));
    format!(
        "# AgentVet report\n\nWhat `av report` said, exactly as the terminal showed it. av decides nothing about the \
         tool: it says what each record shows, and what it could not see.\n\n{fence}text\n{}\n{fence}\n",
        text.trim_end_matches('\n')
    )
}

/// The group's rule, as SARIF names it.
fn rule_id(group: Group) -> String {
    let name = serde_json::to_value(group)
        .ok()
        .and_then(|v| v.as_str().map(str::to_owned))
        .unwrap_or_default();
    format!("av.{name}")
}

/// How far the record a line came from can be relied on, in the report's own words (decision 3), for the records
/// whose words the report says beside them. A line from another source carries only where it came from.
fn witness(from: &str) -> Option<&'static str> {
    match from {
        "the build-loop record" => Some(crate::witness::BUILD_LOOP),
        "the hook record" | "the transcript, set against the hook record" => {
            Some(crate::witness::HOOK)
        }
        "the pass-through's record" => Some(crate::witness::PROXY),
        "git's history" => Some(crate::witness::GIT),
        _ => None,
    }
}

/// A file of the app a line names as `<file>:<line>`, when that file is there: the only lines SARIF points at a place
/// in the app. A line names its place in words, written by `av`, and the file in it may be the tool's; it is used
/// only when it is a plain path inside the folder and a file there now.
fn file_of(place: &str, app: &Path) -> Option<(String, u64)> {
    let (file, line) = place.rsplit_once(':')?;
    let line: u64 = line.parse().ok().filter(|n| *n > 0)?;
    let path = Path::new(file);
    if file.is_empty() || !path.components().all(|c| matches!(c, Component::Normal(_))) {
        return None;
    }
    std::fs::symlink_metadata(app.join(path))
        .is_ok_and(|m| m.is_file())
        .then(|| (file.to_owned(), line))
}

/// A path relative to the app's folder as a URI: every byte but letters, digits, `-._~`, and `/` percent-encoded.
fn uri(path: &str) -> String {
    let mut out = String::with_capacity(path.len());
    for b in path.bytes() {
        if b.is_ascii_alphanumeric() || b"-._~/".contains(&b) {
            out.push(char::from(b));
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

/// The report as SARIF 2.1.0 (choice 3): every line under the six groups is a result, its rule the group, `warning`
/// for a claim the record contradicts and `note` for every other line, since `av` decides nothing about the agent.
/// What a group could not show, and what the run did not look at, are the run's notifications, so an empty list of
/// results is never read as a clean session.
pub fn sarif(gathered: &[groups::Gathered], not_looked_at: &[String], app: &Path) -> String {
    let rules: Vec<Value> = Group::ALL
        .iter()
        .map(|g| {
            json!({
                "id": rule_id(*g),
                "name": rule_id(*g),
                "shortDescription": { "text": g.label() },
            })
        })
        .collect();
    let mut results = Vec::new();
    let mut notifications = Vec::new();
    for g in gathered {
        let index = Group::ALL.iter().position(|x| *x == g.group).unwrap_or(0);
        for line in &g.lines {
            let level = match line.verdict {
                Some(Verdict::Contradicted) => "warning",
                _ => "note",
            };
            let text = format!(
                "{}{} ({}; from {})",
                line.verdict
                    .map(|v| format!("{}: ", v.label()))
                    .unwrap_or_default(),
                sv_report::one_line(&line.what),
                sv_report::one_line(&line.place),
                line.from
            );
            let mut properties = json!({
                "group": g.group.label(),
                "place": sv_report::one_line(&line.place),
                "from": line.from,
            });
            if let Some(v) = line.verdict {
                properties["verdict"] = json!(v.label());
            }
            if let Some(w) = witness(line.from) {
                properties["witness"] = json!(w);
            }
            let mut result = json!({
                "ruleId": rule_id(g.group),
                "ruleIndex": index,
                "level": level,
                "message": { "text": text },
                "properties": properties,
            });
            if let Some((file, at)) = file_of(&line.place, app) {
                result["locations"] = json!([{
                    "physicalLocation": {
                        "artifactLocation": { "uri": uri(&file) },
                        "region": { "startLine": at },
                    }
                }]);
            }
            results.push(result);
        }
        for gap in &g.not_shown {
            notifications.push(json!({
                "level": "note",
                "message": { "text": format!("Could not be shown, under {}: {}", g.group.label(), sv_report::one_line(gap)) },
                "descriptor": { "id": "av.not-shown" },
            }));
        }
    }
    for gap in not_looked_at {
        notifications.push(json!({
            "level": "note",
            "message": { "text": format!("Not looked at: {}", sv_report::one_line(gap)) },
            "descriptor": { "id": "av.not-looked-at" },
        }));
    }
    let document = json!({
        "$schema": "https://json.schemastore.org/sarif-2.1.0.json",
        "version": "2.1.0",
        "runs": [{
            "tool": { "driver": {
                "name": "av",
                "version": env!("CARGO_PKG_VERSION"),
                "informationUri": "https://github.com/abbyshade111/StackVet",
                "properties": { "commit": env!("AV_GIT_COMMIT") },
                "rules": rules,
            }},
            "invocations": [{
                "executionSuccessful": true,
                "toolExecutionNotifications": notifications,
            }],
            "results": results,
        }]
    });
    serde_json::to_string_pretty(&document).expect("a JSON value serializes")
}

/// Writes `files` into the report folder `out` and seals them, refusing a folder that holds anything but the report's
/// own files and marker, so `av` never writes over a person's own files. A report that could not be sealed still
/// stands, and the terminal says why. `keys` is where the report key is kept (`seal::keys`), or why there is nowhere.
pub fn write_sealed(
    out: &Path,
    files: &[(&str, Vec<u8>)],
    keys: Result<PathBuf, String>,
) -> Result<(), String> {
    if std::fs::symlink_metadata(out).is_ok() {
        if !out.is_dir() {
            return Err(format!("{} is not a folder", out.display()));
        }
        let entries = std::fs::read_dir(out)
            .map_err(|e| format!("{} could not be opened: {e}", out.display()))?;
        for entry in entries.flatten() {
            let name = entry.file_name();
            let ours = name == seal::MARKER || seal::FILES.iter().any(|f| name == *f);
            if !ours {
                return Err(format!(
                    "{} holds files av did not write, so av will not write its report there; give --out a new folder",
                    out.display()
                ));
            }
        }
    } else {
        std::fs::create_dir_all(out)
            .map_err(|e| format!("{} could not be made: {e}", out.display()))?;
    }
    // A marker from an earlier run is no longer true of what is about to be written: it goes first, and is written
    // again last.
    let marker = out.join(seal::MARKER);
    if std::fs::symlink_metadata(&marker).is_ok_and(|m| m.is_file()) {
        std::fs::remove_file(&marker)
            .map_err(|e| format!("{} could not be removed: {e}", marker.display()))?;
    }
    for (name, bytes) in files {
        let path = out.join(name);
        if std::fs::symlink_metadata(&path).is_ok_and(|m| !m.is_file()) {
            return Err(format!(
                "{} is a link or a folder, so av did not write there",
                path.display()
            ));
        }
        std::fs::write(&path, bytes)
            .map_err(|e| format!("{} could not be written: {e}", path.display()))?;
    }
    let written: Vec<(&str, &[u8])> = files.iter().map(|(f, b)| (*f, b.as_slice())).collect();
    match keys.and_then(|keys| seal::seal_with(&keys, out, &written)) {
        Ok(Some(key)) => eprintln!(
            "av: made this computer's report key, which seals what av, cv, and sv write: {}",
            key.display()
        ),
        Ok(None) => {}
        Err(why) => eprintln!("av: the report was written but not sealed: {why}"),
    }
    Ok(())
}

#[cfg(test)]
#[path = "written_tests.rs"]
mod written_tests;
