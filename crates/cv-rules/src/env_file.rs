//! Whether a `.env` file could be where a container's Express app starts (backlog 1058), for [`crate::rules::NODE_ENV`].
//!
//! An app with the `dotenv` package takes what is in a `.env` file into its environment as it starts, `NODE_ENV` too, unless
//! it is set already. `cv` never opens a `.env` file, and one is often on the computer that builds the image and not in the
//! folder `cv` is given. So what is asked is whether one would be in the container if there were one: each `COPY`, `ADD`, and
//! `RUN` of the Dockerfile is followed from stage to stage, less what `.dockerignore` leaves out, and then what is mounted.
//! Docker's rules for these are from `moby/patternmatcher` and BuildKit, read and tried on 30 December 2026.

use crate::dockerfile::{Stage, words};
use crate::unit::{Image, Unit};
use crate::{Dockerfile, Folder};

const NAME: &str = ".env";

/// What says that something reads settings from a file: in a script, or in the command that starts the app.
const READS_A_FILE: [&str; 3] = ["dotenv", "env-cmd", "--env-file"];

/// Why a `.env` file may set what nothing else does, for the app of a container built from `built` or run as `unit`.
/// `None` when the app reads none, or when the files show that none is there.
pub(crate) fn may_set_it(
    folder: &Folder,
    built: Option<&Dockerfile>,
    unit: Option<&Unit>,
    started: &str,
) -> Option<String> {
    let image = built.map(|d| in_the_image(folder, d, unit));
    if !reads_a_file(started) && !the_app_reads_one(folder) {
        return None;
    }
    let work = match (unit.and_then(|u| u.working.as_deref()), &image) {
        (Some(own), _) => own.to_owned(),
        (None, Some(image)) => image.work.clone(),
        (None, None) => "/".to_owned(),
    };
    let reads = "nothing sets NODE_ENV for it, and the app takes settings from a `.env` file as it starts, which may set it";
    if let Some(target) = unit
        .into_iter()
        .flat_map(|u| &u.mounted)
        .find(|target| may_hold(target, &work))
    {
        return Some(format!(
            "{reads}: what is mounted at `{target}` can hold one, and cv does not read it"
        ));
    }
    let at = join(&work, NAME);
    let there = image?
        .places
        .into_iter()
        .find(|p| p.wherever || p.path == at)?;
    let file = &built?.file;
    Some(format!(
        "{reads}: {file} line {} can put one in the image, and no `.dockerignore` here shows that it does not",
        there.line
    ))
}

fn reads_a_file(text: &str) -> bool {
    READS_A_FILE.iter().any(|name| text.contains(name))
}

/// Whether the app has the package that reads a `.env` file, under any of its names, or a script that has one read.
fn the_app_reads_one(folder: &Folder) -> bool {
    crate::systemd_env::depends_on_dotenv(folder)
        || crate::systemd_env::in_package_json(folder, |json| {
            let scripts = json["scripts"].as_object();
            scripts.is_some_and(|all| {
                all.values()
                    .filter_map(|script| script.as_str())
                    .any(reads_a_file)
            })
        })
}

/// Whether something mounted there can put a `.env` file in the folder the app starts in.
fn may_hold(target: &str, work: &str) -> bool {
    target.contains('$')
        || target.rsplit('/').next() == Some(NAME)
        || within(&join("/", work), &join("/", target))
}

// ---- The image --------------------------------------------------------------------------------------------------

/// A place in the image where a `.env` file could be.
#[derive(Clone, PartialEq, Eq)]
struct Place {
    path: String,
    /// The line that can put it there.
    line: usize,
    /// It counts wherever it is, and not only in the folder the app starts in: it is the app's own.
    wherever: bool,
}

/// What a stage holds of that, and the folder it works in.
#[derive(Clone, Default)]
struct Held {
    places: Vec<Place>,
    work: String,
}

fn in_the_image(folder: &Folder, built: &Dockerfile, unit: Option<&Unit>) -> Held {
    let contexts = contexts(folder, built, unit);
    let mut stages: Vec<Held> = Vec::new();
    for stage in &built.stages {
        let held = of_stage(built, stage, &stages, &contexts);
        stages.push(held);
    }
    stages.pop().unwrap_or_default()
}

fn of_stage(built: &Dockerfile, stage: &Stage, before: &[Held], contexts: &[Context]) -> Held {
    let named = |name: &str| {
        let name = name.to_ascii_lowercase();
        let earlier = built.stages.get(..before.len())?;
        earlier
            .iter()
            .rposition(|s| s.alias.as_deref() == Some(name.as_str()))
    };
    let mut held = named(&stage.from)
        .and_then(|earlier| before.get(earlier).cloned())
        .unwrap_or_else(|| Held {
            work: "/".to_owned(),
            ..Held::default()
        });
    for step in &stage.steps {
        match step.word.as_str() {
            "WORKDIR" => held.work = join(&held.work, &crate::dockerfile::unquote(&step.rest)),
            // What it starts is `Effective`'s.
            "CMD" | "ENTRYPOINT" => {}
            "COPY" | "ADD" => {
                let copy = Copy::read(&step.rest, &held.work);
                let paths = match &copy.from {
                    None => contexts.iter().flat_map(|c| copy.of_context(c)).collect(),
                    Some(from) => {
                        let stage = named(from).or_else(|| from.parse().ok());
                        match stage.and_then(|at| before.get(at)) {
                            Some(stage) => copy.of_stage(stage),
                            None => copy.of_another_image(from, &held.work),
                        }
                    }
                };
                for (path, wherever) in paths.into_iter().chain(copy.by_name()) {
                    held.places.push(Place {
                        path,
                        line: step.line,
                        wherever,
                    });
                }
            }
            _ if names_it(&step.rest) => held.places.push(Place {
                path: join(&held.work, NAME),
                line: step.line,
                wherever: true,
            }),
            _ => {}
        }
    }
    held
}

/// Whether a command names a `.env` file: `.env` as a word of its own or the end of a path, and not `process.env` or
/// `.env.example`.
fn names_it(text: &str) -> bool {
    text.match_indices(NAME).any(|(at, _)| {
        let before = text.get(..at).and_then(|t| t.chars().next_back());
        let after = text.get(at + NAME.len()..).and_then(|t| t.chars().next());
        let of_a_word = |c: char| c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | ')' | ']');
        !before.is_some_and(of_a_word) && !after.is_some_and(|c| of_a_word(c) || c == '.')
    })
}

/// A `COPY` or an `ADD`, with its paths worked out.
struct Copy {
    from: Option<String>,
    /// Whether it keeps the folders above what it copies.
    parents: bool,
    sources: Vec<String>,
    to: String,
}

impl Copy {
    fn read(rest: &str, work: &str) -> Copy {
        let mut from = None;
        let mut parents = false;
        let mut rest = rest.trim();
        while rest.starts_with("--") {
            let (flag, after) = rest.split_once(char::is_whitespace).unwrap_or((rest, ""));
            if let Some(name) = flag.strip_prefix("--from=") {
                from = Some(crate::dockerfile::unquote(name));
            }
            parents |= flag.starts_with("--parents") && !flag.ends_with("=false");
            rest = after.trim_start();
        }
        let mut paths = serde_json::from_str::<Vec<String>>(rest).unwrap_or_else(|_| {
            words(rest)
                .iter()
                .map(|w| crate::dockerfile::unquote(w))
                .collect()
        });
        let to = paths.pop().unwrap_or_default();
        Copy {
            from,
            parents,
            sources: paths,
            to: join(work, &to),
        }
    }

    /// Where a path is once copied, from a source that takes it in: the source itself, or something in a folder it is.
    fn lands(&self, source: &str, path: &str) -> Option<String> {
        let rest = below(source, path)?;
        Some(if self.parents {
            join(&self.to, path)
        } else if rest.is_empty() {
            join(&self.to, NAME)
        } else {
            join(&self.to, &rest)
        })
    }

    fn of_context(&self, context: &Context) -> Vec<(String, bool)> {
        let mut out = Vec::new();
        for source in self.local() {
            let source = join("/", source);
            for dir in &context.apps {
                let path = join(dir, NAME);
                if !context.leaves_out(&path) {
                    out.extend(self.lands(&source, &path).map(|path| (path, true)));
                }
            }
            // What a folder with no app in it holds counts only where it lands in the folder the app starts in.
            for dir in &context.folders {
                let path = join(dir, NAME);
                if !context.leaves_out(&path) {
                    out.extend(self.lands(&source, &path).map(|path| (path, false)));
                }
            }
            if source.contains('$') {
                out.push((join(&self.to, NAME), false));
            }
        }
        out
    }

    fn of_stage(&self, held: &Held) -> Vec<(String, bool)> {
        let mut out = Vec::new();
        for source in self.local() {
            let source = join("/", source);
            for place in &held.places {
                match self.lands(&source, &place.path) {
                    Some(path) => out.push((path, place.wherever)),
                    // A variable may stand for the folder it is in.
                    None if source.contains('$') != place.path.contains('$') => {
                        out.push((join(&self.to, NAME), place.wherever));
                    }
                    None => {}
                }
            }
        }
        out
    }

    /// What is in an image that is no stage of this file is not known. Docker's own official images hold no app of theirs.
    fn of_another_image(&self, from: &str, work: &str) -> Vec<(String, bool)> {
        let image = Image::parse(from);
        if !image.unread() && !image.repository.contains('/') && image.tag.is_some() {
            return Vec::new();
        }
        if within(work, &self.to) {
            vec![(join(work, NAME), false)]
        } else {
            Vec::new()
        }
    }

    /// A file that is named: it is there, or the image cannot be built.
    fn by_name(&self) -> Vec<(String, bool)> {
        if last(&self.to) == NAME || self.sources.iter().any(|s| last(s) == NAME) {
            vec![(join(&self.to, NAME), true)]
        } else {
            Vec::new()
        }
    }

    /// The sources that are paths, and not an address.
    fn local(&self) -> impl Iterator<Item = &String> {
        self.sources
            .iter()
            .filter(|s| !s.contains("://") && !s.starts_with("git@"))
    }
}

// ---- The folder it is built from --------------------------------------------------------------------------------

/// A folder an image could be built from.
struct Context {
    /// Its own top, and each folder below it that holds an app with Express, all written from that top.
    apps: Vec<String>,
    /// Every folder below it, written the same way.
    folders: Vec<String>,
    ignore: Vec<Pattern>,
}

impl Context {
    fn leaves_out(&self, path: &str) -> bool {
        leaves_out(&self.ignore, path)
    }
}

/// The folder a compose file names, or, for a Dockerfile built by itself, those it could be: the nearest at or above it that
/// has a `.dockerignore`, and its own when the app is in it.
pub(crate) fn context_dirs(
    folder: &Folder,
    built: &Dockerfile,
    unit: Option<&Unit>,
) -> Vec<String> {
    let own = parent(&built.file);
    let has_one = |dir: &str| {
        let file = joined(dir, ".dockerignore");
        folder.ignores.iter().any(|(name, _)| *name == file)
    };
    match unit.and_then(|u| u.build.as_ref()) {
        Some(build) => vec![build.context.trim_matches('/').to_owned()],
        None => {
            let mut above = vec![own.clone()];
            while let Some(last) = above.last().filter(|dir| !dir.is_empty()) {
                above.push(parent(last));
            }
            let nearest = above.into_iter().find(|dir| has_one(dir));
            let mut dirs: Vec<String> = nearest.into_iter().collect();
            let app_here = apps(folder).any(|dir| dir == own);
            if dirs.is_empty() || (app_here && !dirs.contains(&own)) {
                dirs.push(own);
            }
            dirs
        }
    }
}

fn contexts(folder: &Folder, built: &Dockerfile, unit: Option<&Unit>) -> Vec<Context> {
    let text = |file: String| {
        folder
            .ignores
            .iter()
            .find(|(name, _)| *name == file)
            .map(|(_, text)| text.as_str())
    };
    let ignore_of = |dir: &str| text(joined(dir, ".dockerignore"));
    let dirs = context_dirs(folder, built, unit);
    // One named for the Dockerfile counts in place of the folder's own.
    let named = text(format!("{}.dockerignore", built.file));
    dirs.into_iter()
        .map(|dir| {
            let dir = if dir == "." { String::new() } else { dir };
            let from_its_top = |path: String| below(&dir, &path).map(|rest| join("/", &rest));
            Context {
                apps: std::iter::once("/".to_owned())
                    .chain(apps(folder).filter_map(from_its_top))
                    .collect(),
                folders: folder
                    .folders
                    .iter()
                    .cloned()
                    .filter_map(from_its_top)
                    .collect(),
                ignore: patterns(named.or_else(|| ignore_of(&dir)).unwrap_or_default()),
            }
        })
        .collect()
}

/// The folders that hold a `package.json` with Express in it.
fn apps(folder: &Folder) -> impl Iterator<Item = String> {
    folder
        .package_jsons
        .iter()
        .filter(|(_, text)| {
            serde_json::from_str::<serde_json::Value>(text).is_ok_and(|json| {
                json.pointer("/dependencies/express")
                    .is_some_and(serde_json::Value::is_string)
            })
        })
        .map(|(file, _)| parent(file))
}

/// Whether a file of the folder is in the context `dir`, or below it.
pub(crate) fn is_below(dir: &str, file: &str) -> bool {
    let dir = dir.trim_matches('/');
    matches!(dir, "" | ".")
        || file
            .strip_prefix(dir)
            .is_some_and(|rest| rest.starts_with('/'))
}

fn parent(path: &str) -> String {
    path.rsplit_once('/').map_or("", |(dir, _)| dir).to_owned()
}

fn joined(dir: &str, name: &str) -> String {
    if dir.is_empty() || dir == "." {
        name.to_owned()
    } else {
        format!("{dir}/{name}")
    }
}

// ---- Paths ------------------------------------------------------------------------------------------------------

/// A path in the container, or in the folder it is built from, from the top and with `.` and `..` worked out.
fn join(dir: &str, path: &str) -> String {
    let whole = if path.starts_with('/') || path.starts_with('$') {
        path.to_owned()
    } else {
        format!("{dir}/{path}")
    };
    let mut parts: Vec<&str> = Vec::new();
    for part in whole.split('/') {
        match part {
            "" | "." => {}
            ".." => {
                parts.pop();
            }
            part => parts.push(part),
        }
    }
    format!("/{}", parts.join("/"))
}

fn last(path: &str) -> &str {
    path.trim_end_matches('/').rsplit('/').next().unwrap_or("")
}

/// Whether a folder is `outer`, or is in it.
fn within(dir: &str, outer: &str) -> bool {
    below(outer, dir).is_some()
}

/// What is left of a path below a source that takes it in, whose parts can hold `*` and `?`. A part with a class of letters
/// (`[ab]`) is taken to be the part it stands for.
fn below(source: &str, path: &str) -> Option<String> {
    let parts = |path: &str| -> Vec<String> {
        path.split('/')
            .filter(|p| !p.is_empty())
            .map(str::to_owned)
            .collect()
    };
    let (source, path) = (parts(source), parts(path));
    let same = |(one, part): (&String, &String)| {
        one.contains('[') || matches(one.as_bytes(), part.as_bytes())
    };
    let (over, left) = path.split_at_checked(source.len())?;
    source.iter().zip(over).all(same).then(|| left.join("/"))
}

// ---- .dockerignore ----------------------------------------------------------------------------------------------

struct Pattern {
    /// A line with `!`, which takes back in what those before it left out.
    back: bool,
    text: String,
}

/// The lines of a `.dockerignore`. A comment is one that speaks of no path here: none begins with `#`.
fn patterns(text: &str) -> Vec<Pattern> {
    text.trim_start_matches('\u{feff}')
        .lines()
        .filter_map(|line| {
            let line = line.trim();
            let (back, line) = match line.strip_prefix('!') {
                Some(rest) => (true, rest.trim()),
                None => (false, line),
            };
            let text = join("/", line);
            let text = text.strip_prefix('/').unwrap_or(&text).to_owned();
            (!text.is_empty()).then_some(Pattern { back, text })
        })
        .collect()
}

/// Whether Docker leaves a path out of what an image is built from: by the last line that speaks of it or of a folder it is
/// in. A line with a class of letters (`[ab]`) is never what leaves one out, and always may be what takes one back in.
fn leaves_out(patterns: &[Pattern], path: &str) -> bool {
    let path = path.trim_start_matches('/');
    let ends: Vec<usize> = path
        .match_indices('/')
        .map(|(at, _)| at)
        .chain([path.len()])
        .collect();
    let mut out = false;
    for pattern in patterns {
        let speaks = if pattern.text.contains('[') {
            pattern.back
        } else {
            ends.iter()
                .filter_map(|end| path.as_bytes().get(..*end))
                .any(|part| matches(pattern.text.as_bytes(), part))
        };
        if speaks {
            out = !pattern.back;
        }
    }
    out
}

/// Docker's own way to match: `*` and `?` stop at a `/`, `**` does not, and `\` takes the next letter as it is.
fn matches(pattern: &[u8], path: &[u8]) -> bool {
    match pattern {
        [] => path.is_empty(),
        [b'*', b'*', rest @ ..] => {
            let rest = rest.strip_prefix(b"/").unwrap_or(rest);
            rest.is_empty()
                || matches(rest, path)
                || tails(path).any(|tail| {
                    tail.strip_prefix(b"/")
                        .is_some_and(|after| matches(rest, after))
                })
        }
        [b'*', rest @ ..] => {
            let end = path.iter().position(|b| *b == b'/').unwrap_or(path.len());
            tails(path).take(end + 1).any(|tail| matches(rest, tail))
        }
        [b'?', rest @ ..] => path
            .split_first()
            .is_some_and(|(first, after)| *first != b'/' && matches(rest, after)),
        [b'\\', letter, rest @ ..] | [letter, rest @ ..] => path
            .split_first()
            .is_some_and(|(first, after)| first == letter && matches(rest, after)),
    }
}

/// What is left of `path` from each of its letters on: the whole first, and nothing last.
fn tails(path: &[u8]) -> impl Iterator<Item = &[u8]> {
    (0..=path.len()).filter_map(|at| path.get(at..))
}

#[cfg(test)]
#[path = "env_file_tests.rs"]
mod tests;
