//! What each commit since a given one changed, for the report's section on what the AI coding tool did that is worth a
//! look (backlog 0630, ADR-131): the files, and the lines added and removed, of the commits whose message names an AI
//! coding tool in a trailer (`trailer_tool`, ADR-092). Git runs through `git`, with the overrides of ADR-032, and the
//! diffs are of committed blobs only, with no external diff, no textconv, and no colour, so nothing in the repository
//! runs.

use super::{LOG_OVERRIDES, git, trailer_tool};
use std::collections::BTreeMap;
use std::path::Path;

/// The most lines kept, added and removed together, of one commit's diff, and the most characters of each.
const LINES_KEPT: usize = 4000;
const LINE_CHARS: usize = 200;

/// A commit read for the section.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Commit {
    pub hash: String,
    pub subject: String,
    /// The AI coding tool its trailer names, when one does. Only such a commit's files and lines are read.
    pub tool: Option<String>,
    /// When the commit says it was made, as seconds since 1970: its committer time, which whoever made it can set.
    /// Read only for a commit whose trailer names a tool, for AgentVet's timeline (backlog 0783); `None` otherwise,
    /// and when git does not say.
    pub time: Option<u64>,
    /// Each file it changed: git's status letter (`A`, `M`, `D`, …) and the path.
    pub files: Vec<(char, String)>,
    /// Lines it added and removed, each with its file, cut to `LINE_CHARS`.
    pub added: Vec<(String, String)>,
    pub removed: Vec<(String, String)>,
}

/// What `Commit::tool` holds for a commit whose message names no tool and that the hook's record shows a command of
/// the tool's made (`since_with`; backlog 0906).
pub const BY_RECORD: &str = "an AI coding tool, by the hook's record and not by its message";

/// The commits read: those since `from` on HEAD's own line when `from` is in HEAD's history (`true`), else the last
/// `at_most` (`false`), newest first, merges left out. `None` when git could not say, or the app has no commits.
pub fn since(app_dir: &Path, from: Option<&str>, at_most: usize) -> Option<(Vec<Commit>, bool)> {
    since_with(app_dir, from, at_most, &BTreeMap::new())
}

/// As `since`, and a commit `noted` names is read as a tool's whatever its message says, when git agrees
/// (backlog 0906; ADR-122, Later, 24 December 2026). `noted` holds, for a commit the app's folder stood at after a
/// command of the tool's that commits, the commit it stood at before that command (`av_record::whose_commit`).
/// Git agrees when the commit was made on top of that one, or in its place (`follows`).
pub fn since_with(
    app_dir: &Path,
    from: Option<&str>,
    at_most: usize,
    noted: &BTreeMap<String, String>,
) -> Option<(Vec<Commit>, bool)> {
    let head = super::head_commit(app_dir)?;
    let from = from.filter(|f| {
        f.len() >= 7
            && f.bytes().all(|b| b.is_ascii_hexdigit())
            && git(app_dir)
                .args(["merge-base", "--is-ancestor", f, &head])
                .output()
                .is_ok_and(|o| o.status.success())
    });
    let range = match from {
        Some(f) => format!("{f}..{head}"),
        None => head.clone(),
    };
    let limit = format!("--max-count={at_most}");
    let mut log = git(app_dir);
    log.args(LOG_OVERRIDES)
        .args(["log", "--no-merges", "--no-show-signature", "--format=%H"]);
    if from.is_none() {
        log.arg(&limit);
    }
    let out = log.args([range.as_str(), "--"]).output().ok()?;
    if !out.status.success() {
        return None;
    }
    let hashes: Vec<String> = String::from_utf8_lossy(&out.stdout)
        .lines()
        .map(str::trim)
        .filter(|h| matches!(h.len(), 40 | 64) && h.bytes().all(|b| b.is_ascii_hexdigit()))
        .map(str::to_owned)
        .collect();
    let commits = hashes
        .into_iter()
        .filter_map(|hash| {
            let before = noted.get(&hash).map(String::as_str);
            read(app_dir, hash, before)
        })
        .collect();
    Some((commits, from.is_some()))
}

/// A commit's full name, as `since` takes one from git: nothing else is handed to git as a commit.
fn is_full_name(name: &str) -> bool {
    matches!(name.len(), 40 | 64) && name.bytes().all(|b| b.is_ascii_hexdigit())
}

/// The first parent of the commit `hash`, as git says it: `Some(None)` for a commit with no parent, and `None`
/// when git could not say (no such commit here).
fn first_parent(app_dir: &Path, hash: &str) -> Option<Option<String>> {
    if !is_full_name(hash) {
        return None;
    }
    let out = git(app_dir)
        .args(LOG_OVERRIDES)
        .args([
            "show",
            "--no-show-signature",
            "--no-ext-diff",
            "--no-textconv",
            "--no-color",
            "--submodule=short",
            "-s",
            "--format=%P",
            hash,
            "--",
        ])
        .output()
        .ok()
        .filter(|o| o.status.success())?;
    Some(
        String::from_utf8_lossy(&out.stdout)
            .split_whitespace()
            .next()
            .filter(|parent| is_full_name(parent))
            .map(str::to_owned),
    )
}

/// Whether the commit `hash` was made on top of `before` (a plain commit), or in its place (`git commit --amend`,
/// whose commit has the parent the one it replaces had). A commit that reached the branch another way, by a pull
/// or a switch of branch, is neither.
fn follows(app_dir: &Path, hash: &str, before: &str) -> bool {
    if hash == before {
        return false;
    }
    let Some(parent) = first_parent(app_dir, hash) else {
        return false;
    };
    parent.as_deref() == Some(before)
        || first_parent(app_dir, before).is_some_and(|of_before| of_before == parent)
}

/// One commit: its message, and when a trailer names a tool, or the hook's record shows the tool made it
/// (`before`, the commit the app stood at before the tool's command), what it changed.
fn read(app_dir: &Path, hash: String, before: Option<&str>) -> Option<Commit> {
    let hash_for_show = hash.clone();
    let show = |args: &[&str]| {
        git(app_dir)
            .args(LOG_OVERRIDES)
            .args([
                "show",
                "--no-show-signature",
                "--no-ext-diff",
                "--no-textconv",
                "--no-color",
                // A commit that moves a submodule is shown as two commit names, never as a diff made
                // inside the submodule under its own settings (`git::OVERRIDES` says why).
                "--submodule=short",
            ])
            .args(args)
            .arg(hash_for_show.as_str())
            .arg("--")
            .output()
            .ok()
            .filter(|o| o.status.success())
            .map(|o| String::from_utf8_lossy(&o.stdout).into_owned())
    };
    let message = show(&["-s", "--format=%B"])?;
    let subject = message
        .split("\n\n")
        .next()
        .unwrap_or_default()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    let mut commit = Commit {
        tool: trailer_tool(&message),
        hash,
        subject,
        ..Default::default()
    };
    if commit.tool.is_none() && before.is_some_and(|before| follows(app_dir, &commit.hash, before))
    {
        commit.tool = Some(BY_RECORD.to_owned());
    }
    if commit.tool.is_some() {
        commit.time = show(&["-s", "--format=%ct"]).and_then(|t| t.trim().parse().ok());
        let diff = show(&[
            "--format=",
            "--raw",
            "--patch",
            "--unified=0",
            "--no-renames",
        ])?;
        parse(&diff, &mut commit);
    }
    Some(commit)
}

/// The files and lines of `git show --raw --patch` text, into `commit`. An added line belongs to the file its `+++ b/`
/// header names, a removed one to its `--- a/` header's, so a deleted file's lines are kept under its own name.
/// Every name is read as git holds it, not as it writes it (`unquoted`, `header_name`).
fn parse(diff: &str, commit: &mut Commit) {
    let (mut new, mut old): (Option<String>, Option<String>) = (None, None);
    // Between a `diff` line and its first `@@`, where `---` and `+++` are headers rather than lines of the file.
    let mut header = false;
    for line in diff.lines() {
        if let Some(raw) = line.strip_prefix(':') {
            // ":100644 100644 <old> <new> M\tpath"
            if let Some((fields, path)) = raw.split_once('\t') {
                let status = fields
                    .split_whitespace()
                    .last()
                    .and_then(|s| s.chars().next());
                if let Some(status) = status {
                    commit.files.push((status, unquoted(path)));
                }
            }
        } else if line.starts_with("diff ") {
            (new, old, header) = (None, None, true);
        } else if header {
            if let Some(path) = line.strip_prefix("+++ ") {
                new = header_name(path, "b/");
            } else if let Some(path) = line.strip_prefix("--- ") {
                old = header_name(path, "a/");
            } else if line.starts_with("@@") {
                header = false;
            }
        } else if line.starts_with("@@") || commit.added.len() + commit.removed.len() >= LINES_KEPT
        {
            continue;
        } else if let (Some(f), Some(text)) = (&new, line.strip_prefix('+')) {
            commit.added.push((f.clone(), cut(text)));
        } else if let (Some(f), Some(text)) = (&old, line.strip_prefix('-')) {
            commit.removed.push((f.clone(), cut(text)));
        }
    }
}

/// A file's name as git holds it, from how `git show` writes it (backlog 0713). Git writes a name that holds a letter
/// outside ASCII, a quote, a backslash, or a control character in quotes, each such byte as a backslash and a letter
/// (`\t`, `\"`, `\\`) or three octal digits (`\303\251`); any other name it writes as it is. A name in quotes that
/// does not read as git's quoting is left as written, never guessed at.
fn unquoted(written: &str) -> String {
    let Some(inner) = written
        .strip_prefix('"')
        .and_then(|rest| rest.strip_suffix('"'))
        .filter(|_| written.len() >= 2)
    else {
        return written.to_owned();
    };
    let mut bytes = Vec::with_capacity(inner.len());
    let mut rest = inner.bytes();
    while let Some(b) = rest.next() {
        if b == b'"' {
            // A quote inside the quotes is always written with a backslash, so this is not git's.
            return written.to_owned();
        }
        if b != b'\\' {
            bytes.push(b);
            continue;
        }
        let byte = match rest.next() {
            Some(b'a') => 0x07,
            Some(b'b') => 0x08,
            Some(b't') => b'\t',
            Some(b'n') => b'\n',
            Some(b'v') => 0x0b,
            Some(b'f') => 0x0c,
            Some(b'r') => b'\r',
            Some(b'"') => b'"',
            Some(b'\\') => b'\\',
            Some(first @ b'0'..=b'3') => {
                let (Some(second @ b'0'..=b'7'), Some(third @ b'0'..=b'7')) =
                    (rest.next(), rest.next())
                else {
                    return written.to_owned();
                };
                (first - b'0') * 64 + (second - b'0') * 8 + (third - b'0')
            }
            _ => return written.to_owned(),
        };
        bytes.push(byte);
    }
    String::from_utf8_lossy(&bytes).into_owned()
}

/// The file a patch's `--- ` or `+++ ` header names, without the `a/` or `b/` git puts before it: `None` for
/// `/dev/null`, which stands for no file. Git ends a name it did not put in quotes with a tab when the name holds a
/// space, so the tab is not part of the name.
fn header_name(written: &str, side: &str) -> Option<String> {
    let name = if written.starts_with('"') {
        unquoted(written)
    } else {
        written.strip_suffix('\t').unwrap_or(written).to_owned()
    };
    name.strip_prefix(side).map(str::to_owned)
}

fn cut(text: &str) -> String {
    text.chars().take(LINE_CHARS).collect()
}

#[cfg(test)]
#[path = "git_changes_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "git_changes_names_tests.rs"]
mod names_tests;

#[cfg(test)]
#[path = "git_changes_noted_tests.rs"]
mod noted_tests;
