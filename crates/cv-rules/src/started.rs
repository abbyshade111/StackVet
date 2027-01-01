//! Whether what a container starts sets `NODE_ENV` for the app itself (backlog 1061), for [`crate::rules::NODE_ENV`].
//!
//! `NODE_ENV=production node app.js`, in the command or in the script of `package.json` that `npm start` runs, is over what
//! the image or the container sets, so it is asked first. The command is followed through what only hands the environment on
//! (`env`, `cross-env`, `tini`, a shell, `npm`), and a value is given only for one command, written out, that ends in Node.js.
//! Where `NODE_ENV` is named in any other way, what it is set to is not known. How `npm` 10, `yarn` 1, `pnpm` 10, `cross-env`,
//! and `node --run` do this was tried on 30 December 2026.

use std::cell::Cell;

use serde_json::Value;

use crate::dockerfile::{Effective, unquote, words};
use crate::outcome::Place;
use crate::systemd_env::{KEEPS_NODE, is_node, name_of};
use crate::unit::{Layer, Starts, Unit};

const NAME: &str = "NODE_ENV";

/// Programs that run the TypeScript or newer JavaScript they are given in Node.js, with the environment they have.
const AS_NODE: [&str; 3] = ["tsx", "ts-node", "babel-node"];

/// Programs that run a script of `package.json`.
const RUNNERS: [&str; 4] = ["npm", "yarn", "yarnpkg", "pnpm"];

/// Programs that set what is written before the one they start.
const SETTERS: [&str; 3] = ["env", "cross-env", "cross-env-shell"];

/// Programs that only start the one named after them. `docker-entrypoint.sh` is the official node image's own.
const HAND_ON: [&str; 5] = ["exec", "tini", "dumb-init", "docker-entrypoint.sh", "npx"];

/// Programs that give the one they start an environment of its own, unless they are told not to.
const OWN_ENVIRONMENT: [&str; 4] = ["sudo", "doas", "su", "runuser"];

const SHELLS: [&str; 4] = ["sh", "bash", "ash", "dash"];

/// Options of those that change nothing about the environment, or about which script is run.
const QUIET: [&str; 10] = [
    "--",
    "-g",
    "-s",
    "-v",
    "-y",
    "-q",
    "--yes",
    "--silent",
    "--quiet",
    "--if-present",
];

/// What `npm` is told to have it leave out the packages for development, when it sets `NODE_ENV` to `production` itself.
const LEAVES_OUT: [&str; 3] = ["omit", "production", "only"];

/// How many commands are followed, one script starting another, before `cv` stops.
const FOLLOWED: usize = 200;

/// What a command says `NODE_ENV` is for the app it starts.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Says {
    Nothing,
    Sets(String, Place),
    /// It may set it, and why what it sets is not known.
    Open(String),
}

impl Says {
    /// What is said nearer the app wins over what is said before it.
    fn over(self, before: Says) -> Says {
        if self == Says::Nothing { before } else { self }
    }
}

/// What a container starts, its own command over its image's, as Docker, compose, Kubernetes, and Amazon ECS put them together:
/// one that names its own entry point is not given its image's command, and an entry point that is a shell's text is given none.
pub(crate) fn started(
    built: Option<(&str, &Effective)>,
    unit: Option<&Unit>,
) -> Option<(Starts, Place)> {
    let of_unit = |part: &Option<Starts>, unit: &Unit| {
        let part = part.clone()?;
        let at = Place {
            file: unit.file.clone(),
            line: part.line,
            layer: unit.layer,
        };
        Some((part, at))
    };
    let of_image = |part: &Option<Starts>, file: &str| {
        let part = part.clone()?;
        let at = Place {
            file: file.to_owned(),
            line: part.line,
            layer: Layer::Dockerfile,
        };
        Some((part, at))
    };
    let own_entry = unit.and_then(|u| of_unit(&u.entry, u));
    let command = unit.and_then(|u| of_unit(&u.command, u)).or_else(|| {
        built
            .filter(|_| own_entry.is_none())
            .and_then(|(file, e)| of_image(&e.command, file))
    });
    let entry = own_entry.or_else(|| built.and_then(|(file, e)| of_image(&e.entry, file)));
    match (entry, command) {
        (Some((entry, at)), Some((command, given_at))) if !entry.shell => {
            // Where `NODE_ENV` is named is what a person looks for; the command is what they most often write.
            let at = if entry.text.contains(NAME) {
                at
            } else {
                given_at
            };
            let shell = if command.shell { "sh -c " } else { "" };
            let text = format!("{} {shell}{}", entry.text, command.text);
            Some((Starts { text, ..entry }, at))
        }
        (entry, command) => entry.or(command),
    }
}

/// The `package.json` files a container's command can run a script of, and whether the environment tells `npm` to leave out the
/// packages for development.
pub(crate) struct Reader<'a> {
    packages: Vec<(&'a str, &'a str, Value)>,
    npm_is_told: bool,
    left: Cell<usize>,
}

impl<'a> Reader<'a> {
    pub(crate) fn new(
        packages: impl Iterator<Item = &'a (String, String)>,
        set: impl Iterator<Item = &'a str>,
    ) -> Reader<'a> {
        let read = |(file, text): &'a (String, String)| {
            Some((
                file.as_str(),
                text.as_str(),
                serde_json::from_str(text).ok()?,
            ))
        };
        let mut packages: Vec<(&str, &str, Value)> = packages.filter_map(read).collect();
        // The nearest the top is the one named, where several say the same.
        packages.sort_by_key(|(file, _, _)| file.matches('/').count());
        Reader {
            packages,
            npm_is_told: set.into_iter().any(tells_npm),
            left: Cell::new(FOLLOWED),
        }
    }

    pub(crate) fn says(&self, starts: &Starts, at: &Place) -> Says {
        self.text(&starts.text, at, starts.shell)
    }

    /// `in_shell` is whether a shell reads it, which is what makes `NAME=value` before a program set anything.
    fn text(&self, text: &str, at: &Place, in_shell: bool) -> Says {
        let parts = commands(text);
        let read = |part: &String| self.command(&words(part), at, in_shell);
        match parts.as_slice() {
            [] => Says::Nothing,
            [one] => read(one),
            several if several.iter().all(|part| read(part) == Says::Nothing) => Says::Nothing,
            _ => named(at),
        }
    }

    fn command(&self, words: &[String], at: &Place, mut in_shell: bool) -> Says {
        let Some(left) = self.left.get().checked_sub(1) else {
            return Says::Open(format!(
                "what starts it ({} line {}) runs one script after another, and cv stopped following them",
                at.file, at.line
            ));
        };
        self.left.set(left);
        let mut says = Says::Nothing;
        let mut told = self.npm_is_told;
        let mut rest = words;
        while let Some((first, after)) = rest.split_first() {
            let word = unquote(first);
            let program = name_of(&word);
            if let Some((name, value)) = word.split_once('=').filter(|(name, _)| is_name(name)) {
                if name == NAME {
                    if !in_shell {
                        return named(at);
                    }
                    says = Says::Sets(value.to_owned(), at.clone());
                }
                told |= tells_npm(name);
                rest = after;
            } else if OWN_ENVIRONMENT.contains(&program)
                || KEEPS_NODE.contains(&program) && after.iter().any(|w| is_settings_file(w))
                || SETTERS.contains(&program) && after.first().is_some_and(|w| w.starts_with('-'))
            {
                // `env -i` clears it all, and names nothing.
                return named(at);
            } else if SETTERS.contains(&program) {
                in_shell = true;
                rest = after;
            } else if HAND_ON.contains(&program) && !(program == "npx" && told) {
                let options = after
                    .iter()
                    .take_while(|w| QUIET.contains(&w.as_str()))
                    .count();
                rest = after.get(options..).unwrap_or_default();
            } else if SHELLS.contains(&program) && after.first().is_some_and(|w| w == "-c") {
                let text = match after.get(1..).unwrap_or_default() {
                    [one] => unquote_whole(one),
                    several => several.join(" "),
                };
                return self.text(&text, at, true).over(says);
            } else if is_node(program) || AS_NODE.contains(&program) {
                return self.node(rest, at, says);
            } else if RUNNERS.contains(&program) || program == "npx" {
                return self.runner(program, rest, at, says, told);
            } else {
                return self.unread(rest, at, says);
            }
        }
        // Settings with no program after them.
        if says == Says::Nothing {
            says
        } else {
            named(at)
        }
    }

    fn node(&self, words: &[String], at: &Place, says: Says) -> Says {
        let script = match words.get(1).map(|w| w.split_once('=').unwrap_or((w, ""))) {
            Some(("--run", "")) => words.get(2).map(String::as_str),
            Some(("--run", name)) => Some(name),
            _ if words.iter().any(|w| w.contains(NAME)) => return named(at),
            _ => return says,
        };
        let found = script.and_then(|name| self.script(name));
        found.unwrap_or(Says::Nothing).over(says)
    }

    fn runner(&self, program: &str, words: &[String], at: &Place, says: Says, told: bool) -> Says {
        let given: Vec<&str> = words
            .iter()
            .skip(1)
            .map(String::as_str)
            .take_while(|w| *w != "--")
            .collect();
        let option = |w: &&str| w.starts_with('-');
        let leaves_out = |w: &&str| {
            let name = w.trim_start_matches('-').split('=').next().unwrap_or(w);
            option(w) && LEAVES_OUT.contains(&name)
        };
        if told || given.iter().any(leaves_out) {
            return Says::Open(format!(
                "`{program}` starts it ({} line {}) and is told to leave out the packages for development, when npm sets {NAME} itself",
                at.file, at.line
            ));
        }
        let names: Vec<&str> = given.iter().copied().filter(|w| !option(w)).collect();
        let name = match names.as_slice() {
            ["run" | "run-script", name, ..] => Some(*name),
            ["start", ..] => Some("start"),
            [name, ..] if program != "npm" => Some(*name),
            _ => None,
        };
        let more = given.iter().any(|w| option(w) && !QUIET.contains(w));
        match name.filter(|_| !more).map(|name| (name, self.script(name))) {
            Some((_, Some(found))) => found.over(says),
            // `npm start` runs `node server.js` when there is no such script.
            Some(("start", None)) if program == "npm" => says,
            // Whichever script it is, by the words it is given.
            _ if names
                .iter()
                .filter_map(|name| self.script(name))
                .any(|found| found != Says::Nothing) =>
            {
                named(at)
            }
            _ => self.unread(words, at, says),
        }
    }

    /// What the script of that name says, in each `package.json` that has one. `None` when none has.
    fn script(&self, name: &str) -> Option<Says> {
        let mut found: Vec<Says> = Vec::new();
        for (file, text, json) in &self.packages {
            if let Some(script) = json.get("scripts").and_then(|s| s.get(name)?.as_str()) {
                let at = Place {
                    file: (*file).to_owned(),
                    line: line_of(text, name),
                    layer: Layer::PackageJson,
                };
                found.push(self.text(script, &at, true));
            }
        }
        let same = |a: &Says, b: &Says| match (a, b) {
            (Says::Sets(a, _), Says::Sets(b, _)) => a == b,
            _ => a == b,
        };
        let first = found.first()?;
        if found.iter().all(|other| same(first, other)) {
            return Some(first.clone());
        }
        Some(Says::Open(format!(
            "it runs the script `{name}`, which more than one package.json has, and they do not say the same of {NAME}"
        )))
    }

    /// For a command `cv` does not follow: whether `NODE_ENV` is named in it, or in what a script it speaks of runs.
    fn unread(&self, words: &[String], at: &Place, says: Says) -> Says {
        let later = words.get(1..).unwrap_or_default();
        let runner = later.iter().position(|w| RUNNERS.contains(&name_of(w)));
        let says_more = says != Says::Nothing
            || words.iter().any(|w| w.contains(NAME))
            || runner
                .and_then(|i| later.get(i..))
                .is_some_and(|there| self.command(there, at, true) != Says::Nothing)
            || later
                .iter()
                .filter(|w| w.contains(char::is_whitespace))
                .any(|w| self.text(&unquote_whole(w), at, true) != Says::Nothing);
        if says_more { named(at) } else { Says::Nothing }
    }
}

fn named(at: &Place) -> Says {
    Says::Open(format!(
        "what starts it ({} line {}) can set {NAME} itself, in a way cv does not follow",
        at.file, at.line
    ))
}

/// Whether a variable tells `npm` what one of its options does: `NPM_CONFIG_OMIT`, in capitals or not.
fn tells_npm(name: &str) -> bool {
    let name = name.to_ascii_lowercase();
    name.strip_prefix("npm_config_")
        .is_some_and(|option| LEAVES_OUT.contains(&option))
}

/// Whether what `pm2` is given is a file of settings, which can set the environment of each app in it, or `--env`, which
/// picks one.
fn is_settings_file(word: &str) -> bool {
    let end = word.rsplit('.').next().unwrap_or(word);
    word.contains(".config.")
        || word.starts_with("--env")
        || matches!(end, "json" | "json5" | "yml" | "yaml")
}

fn is_name(text: &str) -> bool {
    !text.is_empty() && text.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
}

/// A word without the one pair of quotes around it; those inside it are kept.
fn unquote_whole(word: &str) -> String {
    let inner = |quote: char| word.strip_prefix(quote)?.strip_suffix(quote);
    inner('"')
        .or_else(|| inner('\''))
        .unwrap_or(word)
        .to_owned()
}

/// The commands of a shell's text, split outside quotes at what ends one or joins two.
fn commands(text: &str) -> Vec<String> {
    let mut parts = vec![String::new()];
    let mut quote: Option<char> = None;
    for c in text.chars() {
        match quote {
            Some(q) if c == q => quote = None,
            None if matches!(c, '"' | '\'') => quote = Some(c),
            None if ";&|()\n".contains(c) => {
                parts.push(String::new());
                continue;
            }
            _ => {}
        }
        if let Some(last) = parts.last_mut() {
            last.push(c);
        }
    }
    parts.retain(|part| !part.trim().is_empty());
    parts
}

/// The line a script stands on.
fn line_of(text: &str, name: &str) -> usize {
    let from = text.find("\"scripts\"").unwrap_or(0);
    let at = text
        .get(from..)
        .and_then(|after| after.find(&format!("\"{name}\"")))
        .map_or(from, |i| from + i);
    text.bytes().take(at).filter(|b| *b == b'\n').count() + 1
}

#[cfg(test)]
#[path = "started_tests.rs"]
mod tests;
