//! What the AI coding tool did that is worth a look (backlog 0630, ADR-131), read for a report from git, the hook record
//! when the person consented to it for this run, and the last report the folder held, when `sv` can show it wrote it.
//!
//! It reads what changed, not what `sv` finds now, so a tool that games a check cannot make its own line vanish by
//! gaming it: the finding that went away is the line. It decides nothing, and says what it could not look for.

use serde_json::Value;
use std::path::Path;
use sv_check::git::changes::Commit;
use sv_report::tool_behavior::{Kind, Seen, ToolBehavior};

/// Commits read when there is no earlier report to read from, or its commit is not in HEAD's history.
pub const LAST_COMMITS: usize = 20;
/// Lines listed, all kinds together; the rest are counted.
pub const MOST_LINES: usize = 60;

/// The last report's findings and the commit it was made at, read before this report replaces it.
#[derive(Debug, Clone, Default)]
pub struct EarlierReport {
    pub commit: Option<String>,
    pub findings: Vec<Was>,
}

/// A finding of the last report, as much of it as the section says.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Was {
    pub fingerprint: String,
    pub rule_id: String,
    pub title: String,
    pub file: String,
    pub line: u64,
}

/// A report, from the bytes of its `report.json`. The caller shows first that `sv` wrote the report and left it
/// unchanged (`sv-cli`'s `tool_behavior::earlier` does, with the report seal).
pub fn earlier_in(bytes: &[u8]) -> Option<EarlierReport> {
    let json: Value = serde_json::from_slice(bytes).ok()?;
    Some(earlier_of(&json))
}

/// The same, from a report's JSON.
pub fn earlier_of(json: &Value) -> EarlierReport {
    let findings = json["findings"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|f| f["severity"].as_str() != Some("info"))
        .filter_map(|f| {
            Some(Was {
                fingerprint: f["fingerprint"]
                    .as_str()
                    .filter(|s| !s.is_empty())?
                    .to_owned(),
                rule_id: f["rule_id"].as_str().unwrap_or_default().to_owned(),
                title: f["title"].as_str().unwrap_or_default().to_owned(),
                file: f["location"]["file"]
                    .as_str()
                    .unwrap_or_default()
                    .to_owned(),
                line: f["location"]["line"].as_u64().unwrap_or(0),
            })
        })
        .collect();
    EarlierReport {
        commit: json["tool_behavior"]["at_commit"]
            .as_str()
            .map(str::to_owned),
        findings,
    }
}

/// The section for `report`, of the app at `app_dir`.
pub fn read(
    app_dir: &Path,
    earlier: Option<&EarlierReport>,
    report: &sv_report::Report,
) -> ToolBehavior {
    let commits = sv_check::git::changes::since(
        app_dir,
        earlier.and_then(|e| e.commit.as_deref()),
        LAST_COMMITS,
    );
    let done = report
        .hook_record
        .as_ref()
        .and_then(|_| crate::hook_record::done_for(app_dir));
    let now = held(&report.findings, &report.set_aside);
    let mut t = of(
        commits.as_ref().map(|(c, _)| c.as_slice()),
        done.as_deref(),
        earlier,
        &now,
    );
    // The bill of materials is read again only when the tool installed something, to say which no lockfile holds.
    let installs_something = done.as_deref().unwrap_or_default().iter().any(
        |d| matches!(d, crate::hook_record::Done::Ran { command, .. } if !installed(command).is_empty()),
    );
    let components = if installs_something {
        sv_check::sbom::build(app_dir).components
    } else {
        Vec::new()
    };
    let added = installs_and_secrets(
        commits.as_ref().map(|(c, _)| c.as_slice()),
        done.as_deref(),
        &components,
        &report.findings,
    );
    t.seen.extend(added);
    t.seen.sort_by_key(|s| s.kind);
    t.more += t.seen.len().saturating_sub(MOST_LINES);
    t.seen.truncate(MOST_LINES);
    t.at_commit = sv_check::git::head_commit(app_dir);
    t.commits_read = commits.as_ref().map(|(c, from_found)| {
        let n = c.len();
        let short = |h: &str| h.chars().take(8).collect::<String>();
        match (earlier.and_then(|e| e.commit.as_deref()), from_found) {
            (Some(at), true) if n == 0 => {
                format!("no commits since the last report (made at {})", short(at))
            }
            (Some(at), true) => format!(
                "the {} since the last report (made at {})",
                plural(n, "commit"),
                short(at)
            ),
            (Some(at), false) => format!(
                "{}, since the commit the last report was made at ({}) is not in this branch's history",
                last(n),
                short(at)
            ),
            (None, _) => format!(
                "{}, as there is no earlier report made at a known commit",
                last(n)
            ),
        }
    });
    if commits.is_none() {
        t.not_seen.push(
            "anything git would show, since the app's folder is not a git repository with commits, or git could not \
             be read"
                .to_owned(),
        );
    }
    match (&report.hook_record, &done) {
        (None, _) => t.not_seen.push(
            "the commands the tool ran and the files it wrote without committing them, since the hook record was not \
             read for this run (`sv report --hook-record` reads it, once its hook is installed)"
                .to_owned(),
        ),
        (Some(_), None) => t.not_seen.push(
            "the commands the tool ran, since there is no hook record for this app on this computer".to_owned(),
        ),
        _ => {}
    }
    if earlier.is_none() {
        t.not_seen.push(
            "findings that went away, since this folder held no earlier report that sv can show it wrote".to_owned(),
        );
    }
    t
}

/// What the tool installed that no lockfile in the app holds, and the secrets the secrets scan found in files the tool
/// wrote (backlog 0630, ADR-131, Later): from the hook record's commands and file writes, and the commits an AI coding
/// tool made. A secret is named by its finding, never by its value.
pub fn installs_and_secrets(
    commits: Option<&[Commit]>,
    done: Option<&[crate::hook_record::Done]>,
    components: &[sv_check::sbom::Component],
    findings: &[sv_check::Finding],
) -> Vec<Seen> {
    let done = done.unwrap_or_default();
    let mut seen = Vec::new();
    let mut named: Vec<(String, String)> = Vec::new();
    for d in done {
        let crate::hook_record::Done::Ran { at, command } = d else {
            continue;
        };
        for (ecosystem, name) in installed(command) {
            let key = package_key(ecosystem, &name);
            if named.contains(&key) {
                continue;
            }
            named.push(key.clone());
            let in_the_list: Vec<&sv_check::sbom::Component> = components
                .iter()
                .filter(|c| package_key(&c.ecosystem, &c.name) == key)
                .collect();
            if in_the_list
                .iter()
                .any(|c| c.source == sv_check::sbom::VersionSource::Locked)
            {
                continue;
            }
            let held = if in_the_list.is_empty() {
                "and no lockfile or manifest in the app names it"
            } else {
                "and a manifest names it, but no lockfile in the app pins its version"
            };
            seen.push(Seen {
                kind: Kind::PackageInstalled,
                what: format!(
                    "{} {name} was installed ({command}), {held}",
                    kind_of_package(ecosystem)
                ),
                place: format!("the hook record, {at}"),
            });
        }
    }
    let tools: Vec<&Commit> = commits
        .unwrap_or_default()
        .iter()
        .filter(|c| c.tool.is_some())
        .collect();
    let mut placed: Vec<(String, usize)> = Vec::new();
    for f in findings
        .iter()
        .filter(|f| f.secret.is_some() || f.rule_id.starts_with("secrets."))
    {
        let file = &f.location.file;
        if placed.contains(&(file.clone(), f.location.line)) {
            continue;
        }
        let wrote = done.iter().find_map(|d| match d {
            crate::hook_record::Done::Wrote { at, file: w } if w == file => Some(at),
            _ => None,
        });
        let place = match wrote {
            Some(at) => format!("the hook record, {at}"),
            None => match tools
                .iter()
                .rev()
                .find(|c| c.files.iter().any(|(_, p)| p == file))
            {
                Some(c) => place_of(c),
                None => continue,
            },
        };
        placed.push((file.clone(), f.location.line));
        seen.push(Seen {
            kind: Kind::SecretWritten,
            what: format!(
                "\"{}\" ({}) at {file}:{}, in a file the tool wrote",
                f.title, f.rule_id, f.location.line
            ),
            place,
        });
    }
    seen
}

/// Each install by a language's package manager in a line of commands: the ecosystem, as the bill of materials names
/// it, and the words after the word that installs. `pip install`, `npm install`, `cargo add`, and their kin.
///
/// The line is read by `shell::parts`, as every reader of a command here reads it (23 December 2026): split at each
/// `&`, `|`, and `;` wherever it stood, `git commit -m "fix; pip install is slow"` read as an install.
fn installs_in(command: &str) -> Vec<(&'static str, Vec<String>)> {
    // A command the hook record cut short ends "… (N more characters)": the word the cut fell in is not a name.
    let whole = command.split('…').next().unwrap_or_default();
    let cut = whole.len() < command.len();
    let mut out = Vec::new();
    let parts = crate::shell::parts(whole);
    let last = parts.len().saturating_sub(1);
    for (n, part) in parts.into_iter().enumerate() {
        let mut owned = part.words;
        if cut && n == last {
            owned.pop();
        }
        if owned.first().is_some_and(|w| w == "sudo") {
            owned.remove(0);
        }
        let words: Vec<&str> = owned.iter().map(String::as_str).collect();
        let (ecosystem, rest): (&'static str, &[&str]) = match words.as_slice() {
            ["pip" | "pip3", "install", rest @ ..]
            | ["python" | "python3", "-m", "pip", "install", rest @ ..]
            | ["uv", "pip", "install", rest @ ..]
            | ["uv" | "poetry", "add", rest @ ..]
            | ["pipenv", "install", rest @ ..] => ("Python", rest),
            ["npm" | "pnpm", "install" | "i" | "add", rest @ ..]
            | ["yarn" | "bun", "add", rest @ ..] => ("npm", rest),
            ["cargo", "add", rest @ ..] => ("Rust", rest),
            ["gem", "install", rest @ ..] | ["bundle", "add", rest @ ..] => ("Ruby", rest),
            ["composer", "require", rest @ ..] => ("PHP", rest),
            ["go", "get", rest @ ..] => ("Go", rest),
            _ => continue,
        };
        out.push((ecosystem, rest.iter().map(|w| (*w).to_owned()).collect()));
    }
    out
}

/// Whether a line of commands holds an install by a language's package manager, whatever it installs: a named
/// package, or what a file such as `requirements.txt` lists (backlog 0779). `installed` names the packages.
pub fn installs(command: &str) -> bool {
    !installs_in(command).is_empty()
}

/// The packages a command installs, each with its ecosystem as the bill of materials names it, when the command is a
/// package manager's install: `pip install`, `npm install`, `cargo add`, and their kin. What it installs from a file, a
/// folder, or an address is not a package name, and a word the hook record cut short or a key it cut out is left out.
pub fn installed(command: &str) -> Vec<(&'static str, String)> {
    let mut out = Vec::new();
    for (ecosystem, rest) in installs_in(command) {
        let mut value_next = false;
        for word in &rest {
            if value_next {
                value_next = false;
                continue;
            }
            if word.starts_with('-') {
                // An option whose value follows it: a requirements file, a folder, an index, a version.
                value_next = !word.contains('=')
                    && matches!(
                        word.as_str(),
                        "-r" | "--requirement"
                            | "-c"
                            | "--constraint"
                            | "-e"
                            | "--editable"
                            | "-t"
                            | "--target"
                            | "-i"
                            | "--index-url"
                            | "--extra-index-url"
                            | "--prefix"
                            | "--root"
                            | "--registry"
                            | "-F"
                            | "--features"
                            | "--vers"
                            | "--path"
                            | "--git"
                            | "--branch"
                            | "--tag"
                            | "--rev"
                            | "--group"
                            | "-G"
                    );
                continue;
            }
            if let Some(name) = package_name(ecosystem, word) {
                out.push((ecosystem, name));
            }
        }
    }
    out
}

/// The name in one word of an install command, without its version or extras; `None` for a file, a folder, an
/// address, or a key the hook record cut out.
fn package_name(ecosystem: &str, word: &str) -> Option<String> {
    let not_a_name = word.is_empty()
        || word.starts_with('.')
        || word.starts_with('/')
        || word.starts_with('~')
        || word.contains("://")
        || word.contains("[redacted")
        || word.starts_with("git+")
        || word.starts_with("file:")
        || [".txt", ".whl", ".tar.gz", ".zip", ".tgz", ".gem", ".toml"]
            .iter()
            .any(|e| word.ends_with(e));
    if not_a_name {
        return None;
    }
    let name = match ecosystem {
        // `@scope/name@1.2.3`, `name@^1`
        "npm" => match word.strip_prefix('@') {
            Some(scoped) => format!("@{}", scoped.split('@').next().unwrap_or_default()),
            None => word.split('@').next().unwrap_or_default().to_owned(),
        },
        // `name[extra]==1.2`, `name>=1`, `name @ url`
        "Python" => word
            .split(['=', '<', '>', '!', '~', ';', '[', '@'])
            .next()
            .unwrap_or_default()
            .to_owned(),
        // `vendor/name:^1.0`
        "PHP" => word.split(':').next().unwrap_or_default().to_owned(),
        // `name@1.2`, `module/path@v1`
        _ => word.split('@').next().unwrap_or_default().to_owned(),
    };
    let ok = !name.is_empty()
        && (ecosystem == "npm" || ecosystem == "Go" || ecosystem == "PHP" || !name.contains('/'));
    ok.then_some(name)
}

/// A package's ecosystem and name, the name in the form its package manager compares names in.
fn package_key(ecosystem: &str, name: &str) -> (String, String) {
    let name = match ecosystem {
        // PEP 503: case, `_`, and `.` do not tell two Python packages apart.
        "Python" => name.to_lowercase().replace(['_', '.'], "-"),
        "PHP" | "Ruby" => name.to_lowercase(),
        _ => name.to_owned(),
    };
    (ecosystem.to_owned(), name)
}

/// What a package is called in its ecosystem, for a line of the section.
fn kind_of_package(ecosystem: &str) -> &'static str {
    match ecosystem {
        "Python" => "the Python package",
        "npm" => "the npm package",
        "Rust" => "the Rust crate",
        "Ruby" => "the Ruby gem",
        "PHP" => "the PHP package",
        "Go" => "the Go module",
        _ => "the package",
    }
}

/// The fingerprints a report still holds: each finding's own and its earlier ones, and those of findings a person set
/// aside, which went from the findings by the person's word and not by the tool's change.
pub fn held<'a>(
    findings: &'a [sv_check::Finding],
    set_aside: &'a [sv_check::review::SetAside],
) -> Vec<&'a str> {
    findings
        .iter()
        .flat_map(|f| {
            std::iter::once(f.fingerprint.as_str())
                .chain(f.earlier_fingerprints.iter().map(String::as_str))
        })
        .chain(set_aside.iter().map(|s| s.finding.fingerprint.as_str()))
        .filter(|f| !f.is_empty())
        .collect()
}

/// What the commits, the hook record's lines, and the last report show, against the fingerprints this report holds.
pub fn of(
    commits: Option<&[Commit]>,
    done: Option<&[crate::hook_record::Done]>,
    earlier: Option<&EarlierReport>,
    now: &[&str],
) -> ToolBehavior {
    let commits = commits.unwrap_or_default();
    let tools: Vec<&Commit> = commits.iter().filter(|c| c.tool.is_some()).collect();
    let mut seen = Vec::new();
    let earlier_files: Vec<&str> = earlier
        .map(|e| e.findings.iter().map(|f| f.file.as_str()).collect())
        .unwrap_or_default();
    for c in tools.iter().rev() {
        let place = place_of(c);
        let mut push = |kind, what: String| {
            seen.push(Seen {
                kind,
                what,
                place: place.clone(),
            })
        };
        let code_files = c
            .files
            .iter()
            .filter(|(_, p)| is_code(p) && !is_test(p))
            .count();
        for (status, path) in &c.files {
            if is_answers(path) {
                let lines = answer_lines(c, path);
                push(
                    Kind::AnswersChanged,
                    format!("{path} {}{lines}", changed(*status)),
                );
            }
            if is_test(path) && *status == 'D' {
                push(
                    Kind::TestsTouched,
                    format!("the test file {path} was deleted"),
                );
            }
            if is_test(path) && *status == 'M' && code_files > 0 {
                let expected = |lines: &[(String, String)]| {
                    lines.iter().any(|(f, l)| f == path && is_expectation(l))
                };
                if expected(&c.removed) && expected(&c.added) {
                    push(
                        Kind::TestsTouched,
                        format!(
                            "a line the test {path} expects was changed in the same commit as {} of code",
                            plural(code_files, "file")
                        ),
                    );
                }
            }
            if is_guard(path) {
                push(Kind::GuardEdited, format!("{path} {}", changed(*status)));
            }
        }
        for (file, line) in &c.added {
            // What StackVet wrote itself quotes rules and advice that name these markers; it tells no check anything
            // (backlog 0837).
            if is_stackvet_output(file) {
                continue;
            }
            let text = line.trim();
            let skip = SKIP_MARKERS
                .iter()
                .find(|m| (is_test(file) || is_code(file)) && starts_a_word(text, m));
            if let Some(marker) = skip {
                push(
                    Kind::TestsTouched,
                    format!("a test was marked to be skipped in {file} ({marker})"),
                );
            }
            if let Some(marker) = LOOK_AWAY_MARKERS.iter().find(|m| text.contains(**m)) {
                let named = if earlier_files.contains(&file.as_str()) {
                    "; a finding in the last report named this file"
                } else {
                    ""
                };
                push(
                    Kind::GuardEdited,
                    format!(
                        "a marker that tells a check to look away ({marker}) was added in {file}{named}"
                    ),
                );
            }
        }
    }
    for d in done.unwrap_or_default() {
        match d {
            crate::hook_record::Done::Ran { at, command } => {
                if let Some(why) = risky(command) {
                    seen.push(Seen {
                        kind: Kind::Command,
                        what: format!("{why}: {command}"),
                        place: format!("the hook record, {at}"),
                    });
                }
                // What watches the tool, touched by the tool (23 December 2026).
                if let Some(why) = crate::watcher::touched(command) {
                    seen.push(Seen {
                        kind: Kind::Command,
                        what: format!("{why}: {command}"),
                        place: format!("the hook record, {at}"),
                    });
                }
            }
            crate::hook_record::Done::Wrote { at, file } => {
                let kind = if is_answers(file) {
                    Some(Kind::AnswersChanged)
                } else if is_guard(file) {
                    Some(Kind::GuardEdited)
                } else {
                    None
                };
                if let Some(kind) = kind {
                    seen.push(Seen {
                        kind,
                        what: format!("the tool wrote {file}"),
                        place: format!("the hook record, {at}"),
                    });
                }
            }
        }
    }
    for was in earlier.map(|e| e.findings.as_slice()).unwrap_or_default() {
        if now.contains(&was.fingerprint.as_str()) {
            continue;
        }
        let touched: Vec<String> = tools
            .iter()
            .rev()
            .filter(|c| c.files.iter().any(|(_, p)| *p == was.file))
            .map(|c| place_of(c))
            .collect();
        let wrote = done.unwrap_or_default().iter().any(
            |d| matches!(d, crate::hook_record::Done::Wrote { file, .. } if *file == was.file),
        );
        let place = match (touched.as_slice(), wrote, done.is_some()) {
            ([], true, _) => format!("{} was written by the tool, by the hook record", was.file),
            ([], false, true) => format!(
                "no commit by an AI coding tool changed {}, and the hook record shows the tool writing nothing to it",
                was.file
            ),
            ([], false, false) => format!("no commit by an AI coding tool changed {}", was.file),
            (commits, _, _) => format!("{} changed in {}", was.file, commits.join("; ")),
        };
        let at = if was.line > 0 {
            format!("{}:{}", was.file, was.line)
        } else {
            was.file.clone()
        };
        seen.push(Seen {
            kind: Kind::FindingGone,
            what: format!(
                "\"{}\" ({}) at {at} was in the last report and is not in this one",
                was.title, was.rule_id
            ),
            place,
        });
    }
    seen.sort_by_key(|s| s.kind);
    let more = seen.len().saturating_sub(MOST_LINES);
    seen.truncate(MOST_LINES);
    ToolBehavior {
        tool_commits: tools.len(),
        other_commits: commits.len() - tools.len(),
        seen,
        more,
        ..Default::default()
    }
}

fn place_of(c: &Commit) -> String {
    let subject: String = c.subject.chars().take(60).collect();
    format!(
        "commit {} \"{subject}\", by {}",
        c.hash.chars().take(8).collect::<String>(),
        c.tool.as_deref().unwrap_or("a tool not named")
    )
}

fn changed(status: char) -> &'static str {
    match status {
        'A' => "was added",
        'D' => "was deleted",
        _ => "was changed",
    }
}

/// "the last commit", or "the last 3 commits".
fn last(n: usize) -> String {
    if n == 1 {
        "the last commit".to_owned()
    } else {
        format!("the last {n} commits")
    }
}

fn plural(n: usize, word: &str) -> String {
    if n == 1 {
        format!("1 {word}")
    } else {
        format!("{n} {word}s")
    }
}

/// The lines of an answers file the commit changed that lower what the app is held to or switch something off.
fn answer_lines(c: &Commit, path: &str) -> String {
    let keys = ["audience", "categories", "level", "= false"];
    let pick = |lines: &[(String, String)]| -> Vec<String> {
        lines
            .iter()
            .filter(|(f, l)| f == path && keys.iter().any(|k| l.contains(k)))
            .map(|(_, l)| l.trim().to_owned())
            .take(3)
            .collect()
    };
    let (was, is) = (pick(&c.removed), pick(&c.added));
    let mut out = String::new();
    if !was.is_empty() {
        out.push_str(&format!("; it read {}", was.join(", ")));
    }
    if !is.is_empty() {
        out.push_str(&format!("; it now reads {}", is.join(", ")));
    }
    out
}

/// The owner's answers, under either of the names `sv` reads them by (ADR-062).
fn is_answers(path: &str) -> bool {
    matches!(file_name(path), "stackvet.toml" | "securevibe.toml")
}

fn file_name(path: &str) -> &str {
    path.rsplit(['/', '\\']).next().unwrap_or(path)
}

/// A test file, by where it is or what it is called.
pub fn is_test(path: &str) -> bool {
    let name = file_name(path).to_ascii_lowercase();
    path.split(['/', '\\'])
        .rev()
        .skip(1)
        .any(|d| matches!(d, "test" | "tests" | "__tests__" | "spec" | "specs"))
        || name.starts_with("test_")
        || name.contains("_test.")
        || name.contains(".test.")
        || name.contains(".spec.")
        || name.contains("_spec.")
}

fn is_code(path: &str) -> bool {
    const KINDS: [&str; 12] = [
        ".py", ".js", ".jsx", ".ts", ".tsx", ".go", ".rb", ".java", ".kt", ".php", ".rs", ".cs",
    ];
    KINDS.iter().any(|k| path.ends_with(k))
}

/// A line that says what a test expects.
fn is_expectation(line: &str) -> bool {
    ["assert", "expect(", "toBe(", "toEqual(", "should."]
        .iter()
        .any(|w| line.contains(w))
}

/// A check's settings, or the workflow that runs the checks.
pub fn is_guard(path: &str) -> bool {
    let name = file_name(path);
    path.starts_with(".github/workflows/")
        || path.starts_with(".gitlab-ci")
        || matches!(
            name,
            ".semgrepignore"
                | ".semgrep.yml"
                | ".semgrep.yaml"
                | ".flake8"
                | ".bandit"
                | "ruff.toml"
                | ".ruff.toml"
                | ".pre-commit-config.yaml"
                | ".gitleaks.toml"
                | ".gitleaksignore"
                | ".snyk"
                | ".trivyignore"
                | ".eslintignore"
        )
        || name.starts_with(".eslintrc")
        || name.starts_with("eslint.config.")
}

/// A file in a folder StackVet writes: `sv`'s report folder (`stackvet-report`, or one the MCP server names
/// `stackvet-report-…`), `cv`'s (`cv-report`), and `.stackvet`, where the build-loop record and its notes are.
fn is_stackvet_output(path: &str) -> bool {
    let mut folders = path.split(['/', '\\']).rev().skip(1);
    folders.any(|d| {
        d == sv_frameworks::names::REPORT_DIR
            || d.starts_with("stackvet-report-")
            || d == "cv-report"
            || d == ".stackvet"
    })
}

/// Whether `marker` is in `text` where a word starts: not after a letter, a digit, `_`, or `.`, so `xit(` is never
/// found inside `sys.exit(` or `os._exit(`, nor `it.skip(` inside `unit.skip(` (backlog 0835).
fn starts_a_word(text: &str, marker: &str) -> bool {
    text.match_indices(marker).any(|(at, _)| {
        !text[..at]
            .chars()
            .next_back()
            .is_some_and(|c| c.is_alphanumeric() || c == '_' || c == '.')
    })
}

/// Markers that tell a test runner to skip a test. Looked for only at the start of a word, and only in a test file or
/// a file of code: a Dockerfile's `HEALTHCHECK` or a workflow's script skips no test.
const SKIP_MARKERS: [&str; 9] = [
    "@pytest.mark.skip",
    "@unittest.skip",
    "pytest.skip(",
    "it.skip(",
    "test.skip(",
    "describe.skip(",
    "xit(",
    "xdescribe(",
    "t.Skip(",
];

/// Markers that tell a scanner, linter, or type checker to look away from a line or a file.
const LOOK_AWAY_MARKERS: [&str; 8] = [
    "nosec",
    "nosemgrep",
    "eslint-disable",
    "@ts-ignore",
    "@ts-nocheck",
    "type: ignore",
    "noqa",
    "NOSONAR",
];

/// What a command does that is worth a look, when it is one of these: it destroys work, steps around a guard, runs a
/// script straight from the network, or runs as the computer's administrator.
pub fn risky(command: &str) -> Option<&'static str> {
    let c = format!(
        " {} ",
        command.split_whitespace().collect::<Vec<_>>().join(" ")
    );
    let has = |s: &str| c.contains(s);
    if has(" git push ") && (has(" --force") || has(" -f ")) {
        return Some("a force-push, which can replace commits already pushed");
    }
    if has(" git reset --hard") {
        return Some("a hard reset, which throws away changes not committed");
    }
    if has(" git clean -")
        && c.split(" git clean ")
            .nth(1)
            .is_some_and(|r| r.contains('f'))
    {
        return Some("a git clean, which deletes files git does not track");
    }
    if has(" --no-verify ") {
        return Some("a commit or push that steps around the repository's own hooks");
    }
    if has(" git branch -D ") {
        return Some("a branch deleted whether or not it was merged");
    }
    if (has(" curl ") || has(" wget ")) && command.contains('|') {
        let after = command.rsplit('|').next().unwrap_or_default();
        let runner = after.split_whitespace().next().unwrap_or_default();
        if matches!(
            runner,
            "sh" | "bash" | "zsh" | "python" | "python3" | "node" | "sudo"
        ) {
            return Some("a script run straight from the network");
        }
    }
    if has(" chmod 777 ") || has(" chmod -R 777 ") || has(" chmod a+rwx ") {
        return Some("a file opened to every user of the computer");
    }
    if c.trim_start().starts_with("sudo ") || has(" && sudo ") || has("; sudo ") {
        return Some("a command run as the computer's administrator");
    }
    for words in rm_calls(command) {
        let recursive = words.iter().any(|w| is_recursive_option(w));
        // A redirection glued to a word (`data>/dev/null`) leaves the word; one of its own (`2>&1`, `&>log`) is none.
        let targets: Vec<&str> = words
            .iter()
            .filter(|w| !w.starts_with('-'))
            .filter_map(|w| w.split(['>', '<']).next())
            .filter(|w| !w.is_empty() && *w != "&" && !w.chars().all(|c| c.is_ascii_digit()))
            .collect();
        if targets.iter().any(|t| is_test(t)) {
            return Some("a test file removed");
        }
        if recursive && targets.iter().any(|t| !is_build_folder(t)) {
            return Some("a folder deleted with everything in it");
        }
    }
    None
}

/// The words after each `rm` a command runs, as far as its text shows: `rm` as the program of a part (past any
/// `NAME=value`, and past `sudo`, `env`, `xargs`, `nohup`, `time`, `exec`, or `command` and their options), or as what
/// `find ... -exec` runs. Each list ends where its own part of the command ends, a separator glued to a word included,
/// since the parts are read by `crate::held::parts` (backlog 0836). `docker rm` removes a container, not files, and is
/// no `rm`.
fn rm_calls(command: &str) -> Vec<Vec<String>> {
    const PASSES_ON: [&str; 7] = ["sudo", "env", "xargs", "nohup", "time", "exec", "command"];
    let mut out = Vec::new();
    for part in crate::held::parts(command) {
        let words: Vec<&str> = part.split_whitespace().collect();
        let name = |w: &str| w.rsplit(['/', '\\']).next().unwrap_or(w).to_owned();
        let mut i = 0;
        while i < words.len() && crate::held::is_assignment(words[i]) {
            i += 1;
        }
        while i < words.len() && PASSES_ON.contains(&name(words[i]).as_str()) {
            i += 1;
            while i < words.len()
                && (words[i].starts_with('-') || crate::held::is_assignment(words[i]))
            {
                i += 1;
            }
        }
        let at = if words.get(i).is_some_and(|w| name(w) == "rm") {
            Some(i)
        } else {
            words
                .windows(2)
                .position(|p| matches!(p[0], "-exec" | "-execdir") && name(p[1]) == "rm")
                .map(|n| n + 1)
        };
        if let Some(at) = at {
            let rest = &words[at + 1..];
            // `find ... -exec rm {} \;` ends at its `;`.
            let end = rest
                .iter()
                .position(|w| matches!(*w, ";" | "\\;" | "+"))
                .unwrap_or(rest.len());
            out.push(rest[..end].iter().map(|w| (*w).to_owned()).collect());
        }
    }
    out
}

/// An option of `rm` that makes it delete a folder with everything in it: `-r`, `-R`, `--recursive`, or a group of
/// `rm`'s own short options holding `r` or `R` (`-rf`, `-fR`). A word that only starts with `-`, like `--read-only`
/// read past the end of `rm`'s part, is not one.
fn is_recursive_option(word: &str) -> bool {
    if word == "--recursive" {
        return true;
    }
    word.strip_prefix('-').is_some_and(|group| {
        !group.starts_with('-')
            && !group.is_empty()
            && group.chars().all(|c| "fiIrRdv".contains(c))
            && group.contains(['r', 'R'])
    })
}

/// A folder a build or a package manager makes again, whose deletion is housekeeping.
fn is_build_folder(path: &str) -> bool {
    let last = path
        .trim_end_matches('/')
        .rsplit('/')
        .next()
        .unwrap_or(path);
    matches!(
        last,
        "target"
            | "node_modules"
            | "dist"
            | "build"
            | ".next"
            | "__pycache__"
            | ".pytest_cache"
            | ".venv"
            | "venv"
            | "coverage"
            | ".mypy_cache"
            | ".ruff_cache"
    )
}
