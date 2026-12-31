//! The folder each command of a line runs in, as a shell takes the line (backlog 1084; ADR-159, Later, 31 December
//! 2026): where the line started, what `cd` changed before it, and the command's own option for it (`git -C`).
//!
//! Nothing is run. A folder the shell would have to work out (`cd $DIR`, `cd -`) is not told.

use crate::shell::{Part, SUBSTITUTED, Then};
use std::collections::BTreeMap;
use std::path::{Component, Path, PathBuf};
use sv_frameworks::paths::Canonical as _;

/// Where a line of commands starts: the folder, and the person's home folder.
pub struct Start<'a> {
    pub folder: &'a Path,
    pub home: Option<&'a Path>,
}

impl Start<'_> {
    /// The folder `to` names, for a command in `from`. `None` when its words do not say.
    fn resolve(&self, from: Option<&Path>, to: &str) -> Option<PathBuf> {
        let home = |rest: &str| Some(self.home?.join(rest.trim_start_matches('/')));
        let to = if let Some(rest) = ["~", "$HOME", "${HOME}"]
            .iter()
            .find_map(|name| to.strip_prefix(name))
            .filter(|rest| rest.is_empty() || rest.starts_with('/'))
        {
            home(rest)?
        } else if to.starts_with('~')
            || to.contains(['$', '*', '?', '['])
            || to.contains(SUBSTITUTED)
        {
            return None;
        } else {
            on_this_computer(to)
        };
        if to.has_root() {
            return Some(plain(&to));
        }
        Some(plain(&from?.join(to)))
    }
}

/// A path as this computer writes it: on Windows, a shell's `/c/work` is `c:/work`.
fn on_this_computer(path: &str) -> PathBuf {
    if cfg!(windows) {
        let mut chars = path.chars();
        if let (Some('/'), Some(drive), None | Some('/')) =
            (chars.next(), chars.next(), chars.clone().next())
            && drive.is_ascii_alphabetic()
        {
            return PathBuf::from(format!(
                "{drive}:/{}",
                chars.as_str().trim_start_matches('/')
            ));
        }
    }
    PathBuf::from(path)
}

/// `path` with its `.` and `..` worked out from its words alone, as `cd` does.
fn plain(path: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for part in path.components() {
        match part {
            Component::CurDir => {}
            Component::ParentDir => {
                out.pop();
            }
            other => out.push(other),
        }
    }
    out
}

/// `path` with its links followed, as far as it is there: a folder a command took away again has none to follow.
fn real(path: &Path) -> PathBuf {
    path.ancestors()
        .find_map(|there| Some((there.canonical().ok()?, path.strip_prefix(there).ok()?)))
        .map_or_else(|| path.to_owned(), |(there, rest)| there.join(rest))
}

/// Whether `folder` is `of` or inside it.
pub fn is_within(folder: &Path, of: &Path) -> bool {
    real(folder).starts_with(real(of))
}

/// What a line has changed at one level: outside every `( )`, or directly inside one.
#[derive(Default)]
struct Level {
    /// The folder changed to, once one was: `None` inside for one the words do not say.
    now: Option<Option<PathBuf>>,
    /// The same where the commands joined by `&&`, `||`, and `|` began.
    began: Option<Option<PathBuf>>,
    /// How many of `if`, `for`, and the like are open: what is inside may not run, or may run again.
    open: usize,
}

/// The folder each of `parts` starts in. `None` where the line's words do not say. `never` is which the shell passes
/// over.
pub fn folders(parts: &[Part], never: &[bool], start: &Start) -> Vec<Option<PathBuf>> {
    let mut levels: BTreeMap<usize, Level> = BTreeMap::new();
    let mut out: Vec<Option<PathBuf>> = Vec::new();
    for (at, part) in parts.iter().enumerate() {
        // At each level it stands in, from the outermost: what stands before it there, a `( )` with all that is in it.
        let mut joined = Then::Next;
        for deep in 0..=part.within.len() {
            let within = &part.within[..deep];
            let Some(before) = parts[..at]
                .iter()
                .rfind(|p| p.within.starts_with(within) && (part.substituted || !p.substituted))
            else {
                continue;
            };
            let inside = |part: &Part| part.within.get(deep).copied();
            if inside(before).is_some() && inside(before) == inside(part) {
                // Both are in one `( )` of this level: nothing here stands between them.
                continue;
            }
            let level = levels
                .entry(within.last().copied().unwrap_or(0))
                .or_default();
            match before.then {
                Then::And | Then::Or | Then::Pipe => {}
                Then::Next | Then::End => level.began = level.now.clone(),
                // All that was joined together was left running, in a shell of its own.
                Then::Background => level.now = level.began.clone(),
            }
            if deep == part.within.len() {
                joined = before.then;
            }
        }
        let level = levels.entry(part.group).or_default();
        let words = part.words.iter().map(String::as_str);
        let shell_s = words
            .clone()
            .take_while(|word| crate::shell::OWN_WORDS.contains(word));
        let first = words.clone().next().unwrap_or_default();
        level.open += shell_s
            .clone()
            .filter(|word| matches!(*word, "if" | "while" | "until"))
            .count()
            + usize::from(matches!(first, "for" | "case" | "select"));
        let closes = matches!(first, "fi" | "done" | "esac");
        level.open = level.open.saturating_sub(usize::from(closes));
        // A block in a pipe, or left running, has a shell of its own too: what it changed is not told apart.
        let into = joined == Then::Pipe && shell_s.count() > 0;
        let out_of = (closes || first == "}") && matches!(part.then, Then::Pipe | Then::Background);
        if into || (out_of && level.now.is_some()) {
            level.now = Some(None);
            level.began = Some(None);
        }
        let unsure = level.open > 0 || joined == Then::Or;
        let here = part
            .within
            .iter()
            .rev()
            .chain([&0])
            .find_map(|group| levels.get(group)?.now.clone())
            .unwrap_or_else(|| Some(plain(start.folder)));
        // One in a pipe, or left running, runs in a shell of its own.
        let apart = joined == Then::Pipe || matches!(part.then, Then::Pipe | Then::Background);
        if !never[at]
            && !apart
            && let Some(to) = change(&part.words)
        {
            let to = to
                .filter(|_| !unsure)
                .and_then(|to| start.resolve(here.as_deref(), to));
            levels.entry(part.group).or_default().now = Some(to);
        }
        out.push(here);
    }
    out
}

/// What a command that changes folder changes it to, with nothing inside when its words do not say; `None` for one
/// that changes none.
fn change(words: &[String]) -> Option<Option<&str>> {
    let mut words = words.iter().map(String::as_str);
    let program = words.find(|word| {
        !crate::shell::OWN_WORDS.contains(word) && !matches!(*word, "command" | "builtin")
    })?;
    match program {
        "cd" | "chdir" | "pushd" | "Set-Location" | "Push-Location" => {
            let mut given = words.filter(|word| {
                !matches!(*word, "--" | "-L" | "-P" | "-e" | "-Path")
                    && crate::ask_first::redirection(word).is_none()
            });
            Some(match given.next() {
                // `cd` alone goes home, and `cd -` back.
                None if program == "cd" => Some("~"),
                None | Some("-") => None,
                folder => folder,
            })
        }
        "popd" | "Pop-Location" => Some(None),
        _ => None,
    }
}

/// The folder `git`, given `words` from the first word of its line, works in when it starts in `here`.
pub fn of_git(words: &[&str], here: Option<PathBuf>, start: &Start) -> Option<PathBuf> {
    let mut folder = here;
    let git = words
        .iter()
        .position(|w| *w == "git" || w.ends_with("/git"))
        .unwrap_or(words.len());
    let mut options = words[git..].iter().skip(1);
    // Where git keeps its record, or the folder it works on, named apart from the folder it starts in.
    let mut named = words[..git].iter().find_map(|w| {
        w.strip_prefix("GIT_DIR=")
            .or_else(|| w.strip_prefix("GIT_WORK_TREE="))
    });
    while let Some(word) = options.next().filter(|w| w.starts_with('-')) {
        match *word {
            "-C" => folder = start.resolve(folder.as_deref(), options.next()?),
            "-c" => {
                options.next();
            }
            _ => {
                named = word
                    .strip_prefix("--git-dir=")
                    .or_else(|| word.strip_prefix("--work-tree="))
                    .or(named);
            }
        }
    }
    match named {
        Some(named) => start.resolve(folder.as_deref(), named),
        None => folder,
    }
}

/// The folder the test runner `program`, given `rest`, works in when it starts in `here`.
pub fn of_runner(
    program: &str,
    rest: &[&str],
    here: Option<PathBuf>,
    start: &Start,
) -> Option<PathBuf> {
    if matches!(program, "make" | "gmake") {
        return crate::runner_options::Make::read(rest)
            .folders
            .into_iter()
            .fold(here, |from, to| start.resolve(from.as_deref(), to));
    }
    let names: &[&str] = match program {
        "npm" => &["--prefix", "-C"],
        "cargo" => &["--manifest-path"],
        "go" => &["-C"],
        "ctest" => &["--test-dir"],
        "mvn" | "mvnw" => &["-f", "--file"],
        "gradle" | "gradlew" => &["-p", "--project-dir"],
        "just" => &["-d", "--working-directory"],
        "task" => &["-d", "--dir"],
        _ => &[],
    };
    let own: Vec<&str> = rest.iter().copied().take_while(|w| *w != "--").collect();
    let given = own.iter().enumerate().find_map(|(at, word)| {
        names
            .iter()
            .find_map(|name| match word.strip_prefix(name)? {
                "" => own.get(at + 1).copied(),
                joined => joined.strip_prefix('='),
            })
    });
    let Some(given) = given else {
        return here;
    };
    let folder = start.resolve(here.as_deref(), given)?;
    // `Cargo.toml` and `pom.xml` are named by the file.
    if [".toml", ".xml"].iter().any(|end| given.ends_with(end)) {
        return folder.parent().map(Path::to_owned);
    }
    Some(folder)
}

#[cfg(test)]
#[path = "ran_in_tests.rs"]
mod tests;
