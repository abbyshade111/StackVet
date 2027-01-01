//! The lines every commit added to the app's files, read from git's history for the check of a key committed and later
//! taken out (backlog 0890; ADR-172). Git runs through `git`, with the overrides of ADR-032, and shows changes between
//! committed blobs only, with no external diff, no textconv, and no color, so nothing in the repository runs.

use super::changes::header_name;
use super::{LOG_OVERRIDES, git};
use std::io::{BufRead, BufReader};
use std::path::Path;

/// How much of a history is read: a run is made again and again while an app is built, so it is bounded, and what was
/// not reached is said (`Read::cut`).
#[derive(Debug, Clone, Copy)]
pub struct Limits {
    /// The most commits, newest first.
    pub commits: usize,
    /// The most bytes of added text handed on, in the files asked for.
    pub text: usize,
    /// The most bytes read from git in all, pictures and other files that hold no text among them.
    pub all: usize,
    /// The most bytes kept of one line; the rest of a longer one is passed over.
    pub line: usize,
}

pub const LIMITS: Limits = Limits {
    commits: 5_000,
    text: 100_000_000,
    all: 1_000_000_000,
    line: 1_000_000,
};

/// What was read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Read {
    /// The commits read to their end: those that added or changed a file of the app's.
    pub commits: usize,
    /// Whether a limit was met, so that older commits were not read.
    pub cut: bool,
}

/// Lines one commit added to one file.
#[derive(Debug, Default)]
pub struct Added {
    pub commit: String,
    /// The file, named from the app's folder.
    pub file: String,
    /// The lines, each with its line break. Lines that did not stand together in the file have a line holding only a
    /// zero byte between them, so that nothing reads a name on one and its value on the other.
    pub text: String,
    /// The number of each line of `text` in the file as that commit left it; 0 for a line put between.
    pub numbers: Vec<usize>,
    /// Lines added that are not in `text`, or not whole: one that holds a zero byte, as a picture's do, and one longer
    /// than `Limits::line`. Somebody who says a file was looked at has to say this too (backlog 1095).
    pub passed_over: usize,
}

impl Added {
    fn push(&mut self, number: usize, line: &str) {
        self.text.push_str(line);
        self.text.push('\n');
        self.numbers.push(number);
    }
}

/// Hands `each` the lines every commit added to a file under `app_dir` that `wanted` says yes to, on any branch or tag,
/// newest commit first, one file of one commit at a time. `None` when git could not read the history, whatever was handed on before.
///
/// What a repository's own settings could leave out is asked for by name: a side branch whose changes were undone
/// before it was merged (`--full-history`), the first commit's files (`log.showRoot`), a file its `.gitattributes`
/// calls binary (`--text`), and a commit `git replace` shows another in place of (`--no-replace-objects`). A line
/// holding a zero byte is no text a person wrote, and is passed over. Lines a merge commit itself added, in settling a
/// conflict, are not read, and neither is a stash, which no copy of the repository carries.
pub fn added_lines(
    app_dir: &Path,
    limits: Limits,
    wanted: &dyn Fn(&str) -> bool,
    each: &mut dyn FnMut(&Added),
) -> Option<Read> {
    let mut asked = git(app_dir)
        .arg("--no-replace-objects")
        .args(LOG_OVERRIDES)
        .args(["-c", "log.showRoot=true"])
        .args([
            "log",
            // A stash is on this computer alone, where every finding here says "every copy of the repository". Git
            // keeps it as a merge, whose other parents `--all` reached (backlog 0983).
            crate::git::NOT_A_STASH,
            "--all",
            "--full-history",
            "--no-merges",
            "--no-show-signature",
            "--no-ext-diff",
            "--no-textconv",
            "--no-color",
            "--submodule=short",
            "--no-renames",
            // Added, changed, or given another type: a plain file put where a link was is the last (backlog 0983).
            "--diff-filter=AMT",
            "--patch",
            "--unified=0",
            "--inter-hunk-context=0",
            "--text",
            "--dst-prefix=b/",
            "--relative",
            "--format=commit %H",
        ])
        // One more than are read, to know whether there are more.
        .arg(format!("--max-count={}", limits.commits + 1))
        .args(["--", "."])
        .read()?;
    let out = asked.as_it_comes()?;
    let read = read(BufReader::with_capacity(1 << 16, out), limits, wanted, each);
    // When a limit was met git is still writing, and when the pipe broke nothing more will come: either way nothing
    // more is wanted of it.
    let ended = asked.end(!matches!(read, Ok(Read { cut: false, .. })))?;
    read.ok().filter(|r| r.cut || ended.success())
}

/// Hands `each` the lines the next commit would add to each file `wanted` says yes to, named from the repository's top:
/// the whole commit, whichever of its folders `app_dir` is. `None` when git could not say, whatever was handed on before.
///
/// Read from git's own copy of what was added with `git add` (`--cached`), never from the files on disk, which may have
/// changed since. Git says which list of files that is: `git commit -a` gives a hook a temporary one, in
/// `GIT_INDEX_FILE`, which git here is started with as `sv` was. What a repository's own settings could leave out or
/// dress up is asked for by name, as in `added_lines`. Of a file given another name, only the changed lines are added.
pub fn staged_lines(
    app_dir: &Path,
    limits: Limits,
    wanted: &dyn Fn(&str) -> bool,
    each: &mut dyn FnMut(&Added),
) -> Option<Read> {
    let mut asked = git(app_dir)
        .arg("--no-replace-objects")
        .args([
            "diff",
            "--cached",
            "--no-relative",
            "--no-ext-diff",
            "--no-textconv",
            "--no-color",
            "--submodule=short",
            "--find-renames",
            "--diff-filter=ACMRT",
            "--patch",
            "--unified=0",
            "--inter-hunk-context=0",
            "--text",
            "--dst-prefix=b/",
            "--output-indicator-new=+",
            // No file says the order: one a repository names and does not have ends git (`diff.orderFile`).
            "-O/dev/null",
        ])
        .read()?;
    let out = asked.as_it_comes()?;
    let read = read(BufReader::with_capacity(1 << 16, out), limits, wanted, each);
    let ended = asked.end(!matches!(read, Ok(Read { cut: false, .. })))?;
    read.ok().filter(|r| r.cut || ended.success())
}

fn read(
    mut out: impl BufRead,
    limits: Limits,
    wanted: &dyn Fn(&str) -> bool,
    each: &mut dyn FnMut(&Added),
) -> std::io::Result<Read> {
    let mut done = Read {
        commits: 0,
        cut: false,
    };
    let (mut all, mut text) = (0, 0);
    let mut added = Added::default();
    // The number the next added line has in its file, and whether a file's changes, not its header, are being read.
    let (mut next, mut in_changes, mut is_wanted) = (0, false, false);
    let mut line = Vec::new();
    let mut hand_on = |added: &mut Added| {
        if !added.text.is_empty() || added.passed_over > 0 {
            each(added);
            added.text.clear();
            added.numbers.clear();
            added.passed_over = 0;
        }
    };
    loop {
        let took = next_line(&mut out, &mut line, limits.line)?;
        all += took;
        if took == 0 {
            break;
        }
        if all > limits.all || text > limits.text {
            // The commit being read was not read to its end.
            done.commits = done.commits.saturating_sub(1);
            done.cut = true;
            break;
        }
        // Inside a file's changes every line starts with `+`, `-`, `\`, or `@@`, so none of the file's own
        // text can be taken for a header.
        if let Some(name) = line.strip_prefix(b"commit ") {
            hand_on(&mut added);
            if done.commits == limits.commits {
                done.cut = true;
                break;
            }
            done.commits += 1;
            added.commit = String::from_utf8_lossy(name).trim().to_owned();
        } else if line.starts_with(b"diff ") {
            hand_on(&mut added);
            added.file.clear();
            (in_changes, is_wanted) = (false, false);
        } else if line.starts_with(b"@@") {
            in_changes = true;
            next = first_line(&String::from_utf8_lossy(&line)).unwrap_or(0);
            if !added.text.is_empty() {
                added.push(0, "\0");
            }
        } else if !in_changes {
            if let Some(path) = line.strip_prefix(b"+++ ") {
                let path = String::from_utf8_lossy(path);
                added.file = header_name(&path, "b/").unwrap_or_default();
                is_wanted = wanted(&added.file);
            }
        } else if let Some(of_file) = line.strip_prefix(b"+") {
            if is_wanted && !of_file.contains(&0) {
                added.push(next, &String::from_utf8_lossy(of_file));
                text += of_file.len();
            }
            // `took` counts the line break, which the last line of all may lack, so a line exactly at the limit that
            // does is counted as cut: too much said, never too little.
            if is_wanted
                && (of_file.contains(&0) || (line.len() == limits.line && took > line.len()))
            {
                added.passed_over += 1;
            }
            next += 1;
        }
    }
    hand_on(&mut added);
    Ok(done)
}

/// The next line, without its line break, into `line`, and how many bytes it took: 0 at the end. At most `most` bytes
/// of it are kept, however long it is, so a file with no line breaks is never held whole.
fn next_line(out: &mut impl BufRead, line: &mut Vec<u8>, most: usize) -> std::io::Result<usize> {
    line.clear();
    let mut took = 0;
    loop {
        let held = out.fill_buf()?;
        if held.is_empty() {
            return Ok(took);
        }
        let end = held.iter().position(|b| *b == b'\n');
        let part = &held[..end.unwrap_or(held.len())];
        line.extend_from_slice(&part[..part.len().min(most.saturating_sub(line.len()))]);
        let used = part.len() + usize::from(end.is_some());
        out.consume(used);
        took += used;
        if end.is_some() {
            return Ok(took);
        }
    }
}

/// The first added line's number in `@@ -12,3 +14,2 @@`: 14.
fn first_line(hunk: &str) -> Option<usize> {
    let new = hunk.split_whitespace().find_map(|w| w.strip_prefix('+'))?;
    new.split(',').next()?.parse().ok()
}

#[cfg(test)]
#[path = "git_history_tests.rs"]
mod tests;
