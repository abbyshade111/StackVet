//! `NODE_ENV` in a systemd service that starts an Express app (backlog 1057), for [`crate::rules::NODE_ENV`].
//!
//! What a service's program is given is put together as systemd 255 does it (`src/core/load-fragment.c`,
//! `src/core/exec-invoke.c`, and `src/basic/extract-word.c`, read on 30 December 2026): each `Environment=` adds to those before it,
//! an `EnvironmentFile=` takes the place of them all, and `UnsetEnvironment=` comes last.

use crate::defaults::Table;
use crate::outcome::{Assessed, Outcome, Place};
use crate::rules::{self, NODE_ENV};
use crate::systemd::{self, At, HANDS_ON, MARKS, START, Unit, added, commands, place, unknown};
use crate::{Folder, terraform_source::doubted};

const NAME: &str = "NODE_ENV";
const ENVIRONMENT: &str = "Environment";
const FILE: &str = "EnvironmentFile";
const PASS: &str = "PassEnvironment";
const UNSET: &str = "UnsetEnvironment";

/// The settings read here, which are not read past.
pub(crate) const READ: [&str; 4] = [ENVIRONMENT, FILE, PASS, UNSET];

/// Programs that start Node.js for another, by a script or settings of their own that can set `NODE_ENV` too.
const START_NODE: [&str; 12] = [
    "npm",
    "npx",
    "yarn",
    "yarnpkg",
    "pnpm",
    "pnpx",
    "corepack",
    "nodemon",
    "tsx",
    "ts-node",
    "node-dev",
    "babel-node",
];

/// Programs that keep Node.js running, each app with the environment its own settings file gives it.
pub(crate) const KEEPS_NODE: [&str; 5] =
    ["pm2", "pm2-runtime", "pm2-docker", "forever", "strongloop"];

/// What has Node.js run something else before the app, or read a file of settings.
const LOADS_FIRST: [&str; 7] = [
    "-r",
    "--require",
    "--import",
    "--loader",
    "--experimental-loader",
    "--env-file",
    "--env-file-if-exists",
];

/// What the files say `NODE_ENV` is for a service's program.
enum Named {
    Set(String, Place),
    /// Decided by something no file here holds, which is said.
    Open(String),
    Missing,
}

/// How a command starts Node.js.
#[derive(PartialEq, Eq)]
enum Starts {
    /// Nothing but systemd and the command itself has a say in the environment.
    Itself,
    /// Through something that hands the environment on, and may change it.
    Through,
    /// Through something that gives the app an environment of its own.
    Another,
}

/// Every service that starts Node.js, or that sets `NODE_ENV` for whatever it starts.
pub fn node_env(folder: &Folder, table: &Table, express: Option<u32>) -> Vec<Assessed> {
    let rule = &NODE_ENV;
    folder
        .services
        .iter()
        .filter_map(|service| {
            let (units, doubts) = systemd::with_drop_ins(folder, service, speaks_of_it);
            let sets: Vec<At> = systemd::sets_of(&units);
            let outcome = given(folder, table, express, &sets)?;
            Some(Assessed {
                rule_id: rule.id,
                setting: rule.setting,
                unit: format!("the systemd service {}", service.file()),
                unit_at: place((service.line(), service.file())),
                outcome: doubted(&doubts, rule, outcome),
                reported_by: None,
            })
        })
        .collect()
}

/// Whether a drop-in changes what a service starts, or `NODE_ENV` for it.
fn speaks_of_it(drop: &Unit) -> bool {
    drop.of_service().any(|set| match set.name.as_str() {
        START | FILE => true,
        ENVIRONMENT | PASS | UNSET => set.value.is_empty() || set.value.contains(NAME),
        _ => false,
    })
}

/// The worst of what is said of each command that starts Node.js, and `None` when there is none.
fn given(folder: &Folder, table: &Table, express: Option<u32>, sets: &[At]) -> Option<Outcome> {
    let named = named(sets);
    let mut said: Vec<Outcome> = Vec::new();
    for (set, file) in added(sets, START) {
        for command in commands(&set.value) {
            let at = place((set.line, file));
            said.extend(of_command(folder, table, express, &named, &command, at));
        }
    }
    let worst = |outcome: &Outcome| match outcome {
        Outcome::SetSafe { .. } => 2,
        Outcome::Unknown { .. } => 1,
        _ => 0,
    };
    said.into_iter().min_by_key(worst)
}

fn of_command(
    folder: &Folder,
    table: &Table,
    express: Option<u32>,
    named: &Named,
    command: &[String],
    at: Place,
) -> Option<Outcome> {
    let command = Command::read(command);
    // Where what it starts does not say, setting `NODE_ENV` for it does: a container is known by the same.
    let set_for_it = matches!(named, Named::Set(..)) || command.sets.is_some();
    let starts = command.starts(set_for_it)?;
    let program = &command.program;
    if starts == Starts::Another || command.unread {
        return Some(unknown(format!(
            "`{program}` starts it ({} line {}), and can give the app an environment of its own",
            at.file, at.line
        )));
    }
    if starts == Starts::Through && (command.speaks_of_it() || a_script_sets_it(folder)) {
        return Some(unknown(format!(
            "it is started through `{program}` ({} line {}), and what that runs sets {NAME} itself",
            at.file, at.line
        )));
    }
    if let Some(value) = &command.sets {
        return Some(set_to(value, at));
    }
    Some(match named {
        Named::Set(value, at) => set_to(value, at.clone()),
        Named::Open(why) => unknown(why.clone()),
        Named::Missing if starts == Starts::Through => unknown(format!(
            "no file here sets {NAME} for it, and `{program}`, which starts it ({} line {}), may",
            at.file, at.line
        )),
        Named::Missing if command.loads_first() || depends_on_dotenv(folder) => unknown(format!(
            "nothing in the service sets {NAME}, and the app loads settings from a file as it starts, which may"
        )),
        Named::Missing => match rules::express_default(table, express) {
            Ok(default) => Outcome::MissingDefaultUnsafe {
                defaults: vec![default.clone()],
            },
            Err(why) => unknown(why),
        },
    })
}

/// Whether a script of the app's `package.json` names `NODE_ENV`, or a program that reads settings from a file.
fn a_script_sets_it(folder: &Folder) -> bool {
    in_package_json(folder, |json| {
        let scripts = json["scripts"].as_object();
        scripts.is_some_and(|all| {
            all.values()
                .filter_map(|script| script.as_str())
                .any(|script| {
                    [NAME, "dotenv", "env-cmd"]
                        .iter()
                        .any(|name| script.contains(name))
                })
        })
    })
}

/// Whether the app has the package that reads a `.env` file into its environment, under any of its names.
pub(crate) fn depends_on_dotenv(folder: &Folder) -> bool {
    in_package_json(folder, |json| {
        ["dependencies", "devDependencies"].iter().any(|list| {
            let list = json[list].as_object();
            list.is_some_and(|all| all.keys().any(|name| name.contains("dotenv")))
        })
    })
}

pub(crate) fn in_package_json(folder: &Folder, is: impl Fn(&serde_json::Value) -> bool) -> bool {
    folder
        .package_jsons
        .iter()
        .any(|(_, text)| serde_json::from_str(text).is_ok_and(|json| is(&json)))
}

/// `production` to the letter, as Express compares it. A value with anything in it but a plain word is one that a shell, systemd, or
/// another program fills in, or one cv cannot vouch for reading as they do.
pub(crate) fn set_to(value: &str, at: Place) -> Outcome {
    let plain = |b: u8| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.');
    if !value.bytes().all(plain) {
        return unknown(format!(
            "it is set in {} line {} to `{value}`, which cv cannot read as a plain word",
            at.file, at.line
        ));
    }
    rules::set_to(Some(value), "production", at)
}

/// A command, with systemd's marks and an `env` before the program taken off.
struct Command<'a> {
    program: String,
    arguments: &'a [String],
    /// `NODE_ENV`, where `env` sets it.
    sets: Option<String>,
    /// Whether `env` was given an option, which can clear the environment or read more of the command from one word.
    unread: bool,
    /// Whether a shell runs it, which is what `|` asks for.
    shell: bool,
}

impl<'a> Command<'a> {
    fn read(words: &'a [String]) -> Command<'a> {
        let (first, mut rest) = words
            .split_first()
            .map_or(("", words), |(f, r)| (f.as_str(), r));
        let path = first.trim_start_matches(MARKS);
        let marks = first.strip_suffix(path).unwrap_or_default();
        // With `@`, the next word is the name the program is told it has.
        if marks.contains('@') {
            rest = rest.get(1..).unwrap_or_default();
        }
        let mut command = Command {
            program: name_of(path).to_owned(),
            arguments: rest,
            sets: None,
            unread: false,
            shell: marks.contains('|'),
        };
        while command.program == "env" {
            let Some((word, rest)) = command.arguments.split_first() else {
                break;
            };
            command.arguments = rest;
            if word.starts_with('-') {
                command.unread = true;
            } else if let Some((name, value)) = word.split_once('=') {
                if name == NAME {
                    command.sets = Some(value.to_owned());
                }
            } else {
                name_of(word).clone_into(&mut command.program);
            }
        }
        command
    }

    fn starts(&self, set_for_it: bool) -> Option<Starts> {
        // A shell's own command is a word with words in it.
        let inside = || {
            self.arguments
                .iter()
                .flat_map(|word| word.split(|c: char| c.is_whitespace() || ";&|()".contains(c)))
                .map(|word| name_of(word.trim_matches(['"', '\''])))
        };
        let another = |name: &str| KEEPS_NODE.contains(&name) || HANDS_ON.contains(&name);
        let node =
            |name: &str| is_node(name) || START_NODE.contains(&name) || KEEPS_NODE.contains(&name);
        let program = self.program.as_str();
        let any_node = set_for_it || node(program) || inside().any(node);
        if any_node && (another(program) || inside().any(another)) {
            return Some(Starts::Another);
        }
        // `node /usr/lib/node_modules/npm/bin/npm-cli.js start` is npm.
        let runner = |name: &str| {
            let name = name.trim_end_matches(".js").trim_end_matches("-cli");
            START_NODE.contains(&name)
        };
        if is_node(program) && !self.shell && !inside().any(runner) {
            return Some(Starts::Itself);
        }
        any_node.then_some(Starts::Through)
    }

    /// Whether what it is told to run names `NODE_ENV`.
    fn speaks_of_it(&self) -> bool {
        self.arguments.iter().any(|word| word.contains(NAME))
    }

    fn loads_first(&self) -> bool {
        self.arguments.iter().any(|word| {
            let option = word.split('=').next().unwrap_or(word);
            LOADS_FIRST.contains(&option)
        })
    }
}

pub(crate) fn name_of(path: &str) -> &str {
    path.rsplit('/').next().unwrap_or(path)
}

/// `node`, Debian's `nodejs`, or one with its version after it (`node22`).
pub(crate) fn is_node(program: &str) -> bool {
    let bare = program.trim_end_matches(|c: char| c.is_ascii_digit());
    bare == "node" || program == "nodejs"
}

fn named(sets: &[At]) -> Named {
    let mut named = Named::Missing;
    for (set, file) in sets.iter().filter(|(set, _)| set.section == "Service") {
        if set.name != ENVIRONMENT {
            continue;
        }
        if set.value.is_empty() {
            named = Named::Missing;
        }
        for word in assignments(&set.value) {
            match word {
                Word::Unsure => {
                    named = Named::Open(format!(
                        "cv cannot read how `{ENVIRONMENT}` is written in {file} line {}",
                        set.line
                    ));
                }
                Word::Read(word) => {
                    if let Some((name, value)) = word.split_once('=')
                        && name == NAME
                    {
                        named = Named::Set(value.to_owned(), place((set.line, *file)));
                    }
                }
            }
        }
    }
    if let Some((set, file)) = added(sets, FILE).pop() {
        named = Named::Open(format!(
            "`{FILE}={}` ({file} line {}) can set {NAME}, over anything else in the service, and cv does not read it",
            set.value, set.line
        ));
    }
    let names = |list: &str| -> Vec<Word> {
        added(sets, list)
            .iter()
            .flat_map(|(set, _)| assignments(&set.value))
            .collect()
    };
    if matches!(named, Named::Missing) && names(PASS).iter().any(|w| w.is(NAME)) {
        named = Named::Open(format!(
            "`{PASS}` hands on the {NAME} systemd itself was given, which no file here says"
        ));
    }
    for word in names(UNSET) {
        // `UnsetEnvironment=NODE_ENV=test` takes it out only where it has that value.
        let with_value =
            matches!(&named, Named::Set(value, _) if word.is(&format!("{NAME}={value}")));
        if word.is(NAME) || with_value {
            named = Named::Missing;
        } else if matches!(word, Word::Unsure) {
            named = Named::Open(format!("cv cannot read how `{UNSET}` is written"));
        }
    }
    named
}

/// One word of a list of settings, as systemd takes it apart.
#[derive(Debug, PartialEq, Eq)]
pub enum Word {
    Read(String),
    /// It, or what follows it on the line, is written in a way cv does not work out: a letter by its number (`\x70`), or
    /// something systemd fills in (`%i`).
    Unsure,
}

impl Word {
    fn is(&self, other: &str) -> bool {
        matches!(self, Word::Read(word) if word == other)
    }
}

/// The words of `Environment=` and its like, up to the first that systemd refuses: it passes over the rest of the line.
pub fn assignments(value: &str) -> Vec<Word> {
    let mut out = Vec::new();
    let mut word: Option<String> = None;
    let mut quote = None;
    let mut chars = value.chars();
    while let Some(c) = chars.next() {
        match (quote, c) {
            (Some(open), _) if c == open => quote = None,
            (None, '"' | '\'') => {
                quote = Some(c);
                word.get_or_insert_default();
            }
            (_, '\\') => {
                let plain = match chars.next() {
                    Some(c @ ('\\' | '"' | '\'')) => c,
                    Some('s') => ' ',
                    Some('a') => '\u{7}',
                    Some('b') => '\u{8}',
                    Some('t') => '\t',
                    Some('n') => '\n',
                    Some('v') => '\u{b}',
                    Some('f') => '\u{c}',
                    Some('r') => '\r',
                    Some('x' | 'u' | 'U' | '0'..='7') => {
                        out.push(Word::Unsure);
                        return out;
                    }
                    _ => return out,
                };
                word.get_or_insert_default().push(plain);
            }
            (None, ' ' | '\t' | '\n' | '\r') => out.extend(word.take().map(read)),
            _ => word.get_or_insert_default().push(c),
        }
    }
    if quote.is_none() {
        out.extend(word.map(read));
    }
    out
}

fn read(word: String) -> Word {
    // systemd fills in `%i` and its like. In another setting's value that changes nothing here.
    let name = word.split('=').next().unwrap_or_default();
    if word.contains('%') && (name == NAME || name.contains('%')) {
        return Word::Unsure;
    }
    Word::Read(word)
}
