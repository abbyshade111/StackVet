//! Whether a Rails app answers over HTTPS only (backlog 0899): `config.force_ssl`, for [`RAILS_FORCE_SSL`].
//!
//! With it on, Rails sends each plain request on to HTTPS, tells browsers to stay there (HSTS), and marks its cookies
//! `Secure`. Left out it is off, in every version, though a new app's `production.rb` has turned it on since 7.1. Tried on
//! Rails 7.0.8 and 8.1.0 on 31 December 2026, with each of the forms below.
//!
//! Read are `config/environments/production.rb`, `config/application.rb`, and what else is in `config/` that could
//! change it, as words and not as a program: one inside an `if` is not assessed.

use crate::Folder;
use crate::defaults::{Table, Version};
use crate::lexed::{self, Kind, Lang, Token};
use crate::outcome::{Assessed, Outcome, Place};
use crate::rules::{RAILS_FORCE_SSL, pip_releases, unknown};
use crate::unit::Layer;

/// A file of a Rails app's: its settings, or what says which version it runs.
#[derive(Debug, Clone)]
pub struct RailsFile {
    pub file: String,
    pub text: String,
}

const PRODUCTION: &str = "config/environments/production.rb";
const APPLICATION: &str = "config/application.rb";

/// Whether a file by this name is one of those read.
pub(crate) fn is_one(relative: &str) -> bool {
    let name = relative.rsplit('/').next().unwrap_or(relative);
    name == "Gemfile"
        || name == "Gemfile.lock"
        || (relative.ends_with(".rb")
            && (relative.starts_with("config/") || relative.contains("/config/")))
}

/// Whether it is the file a Rails app's production settings are in.
pub(crate) fn is_production(relative: &str) -> bool {
    relative == PRODUCTION || relative.ends_with(&format!("/{PRODUCTION}"))
}

pub(crate) fn force_ssl(folder: &Folder, table: &Table) -> Vec<Assessed> {
    folder
        .rails
        .iter()
        .filter_map(|f| {
            let root = f.file.strip_suffix(APPLICATION)?;
            (root.is_empty() || root.ends_with('/')).then_some(())?;
            let is_rails = match lexed::words(&f.text, Lang::Ruby) {
                Ok(words) => (0..words.len())
                    .any(|n| lexed::after(&words, n + 1, &["Rails", "::", "Application"])),
                Err(_) => f.text.contains("Rails::Application"),
            };
            is_rails.then(|| of_app(folder, table, root))
        })
        .collect()
}

fn of_app(folder: &Folder, table: &Table, root: &str) -> Assessed {
    let production = format!("{root}{PRODUCTION}");
    let at = |file: &str, line: usize| Place {
        file: file.to_owned(),
        line,
        layer: Layer::Rails,
    };
    let here = folder.rails.iter().any(|f| f.file == production);
    let unit_at = if here {
        at(&production, 1)
    } else {
        at(&format!("{root}{APPLICATION}"), 1)
    };
    Assessed {
        rule_id: RAILS_FORCE_SSL.id,
        setting: RAILS_FORCE_SSL.setting,
        unit: if root.is_empty() {
            "the Rails app".to_owned()
        } else {
            format!("the Rails app in {}", root.trim_end_matches('/'))
        },
        unit_at,
        outcome: if here {
            outcome(folder, table, root).unwrap_or_else(unknown)
        } else {
            unknown(format!(
                "there is no {production} that cv could read, where Rails keeps its production settings"
            ))
        },
        reported_by: None,
    }
}

/// What the app's files say, or why that is not known.
fn outcome(folder: &Folder, table: &Table, root: &str) -> Result<Outcome, String> {
    let production = format!("{root}{PRODUCTION}");
    let application = format!("{root}{APPLICATION}");
    let environments = format!("{root}config/environments/");
    let (mut set, mut elsewhere) = (Vec::new(), None);
    for f in &folder.rails {
        let Some(inside) = f.file.strip_prefix(root) else {
            continue;
        };
        let own = f.file == production || f.file == application;
        // Another environment's settings, and the routes, are not production's.
        if !inside.starts_with("config/")
            || (f.file.starts_with(&environments) && f.file != production)
        {
            continue;
        }
        let words = match lexed::words(&f.text, Lang::Ruby) {
            Ok(words) => words,
            Err(why) if own || f.text.contains("force_ssl") => {
                return Err(format!("{} could not be followed: {why}", f.file));
            }
            Err(_) => continue,
        };
        let found = settings(&words)
            .map_err(|()| format!("the blocks of {} could not be followed", f.file))?;
        if own {
            set.push((f.file.as_str(), found));
        } else if let Some(line) = found.first().map(|one| one.line) {
            elsewhere.get_or_insert((f.file.as_str(), line, "sets it, or its options, too"));
        }
        // Rails' own, put in by hand, or the package that does the same.
        for (n, word) in words.iter().enumerate() {
            let by_hand = word.is("SslEnforcer")
                || (word.is("SSL") && lexed::after(&words, n, &["ActionDispatch", "::"]));
            if by_hand {
                elsewhere.get_or_insert((
                    f.file.as_str(),
                    word.line,
                    "adds a part of its own that sends requests on to HTTPS",
                ));
            }
        }
        if f.file == production
            && let Some(word) = words
                .iter()
                .find(|w| w.first && (w.is("require_relative") || w.is("load") || w.is("eval")))
        {
            elsewhere.get_or_insert((
                f.file.as_str(),
                word.line,
                "takes in another file, which may set it",
            ));
        }
    }
    // Production's own settings are read last, so what they say is what counts.
    set.sort_by_key(|(file, _)| *file != production);
    let of = |name: &str| {
        set.iter()
            .find_map(|(file, found)| found.iter().rfind(|s| s.name == name).map(|s| (*file, s)))
    };
    // The file that decides: production's own, when it says anything of it.
    let decides = set
        .iter()
        .find(|(_, found)| found.iter().any(|s| s.name == "force_ssl"));
    if let Some((file, s)) = decides.and_then(|(file, found)| {
        let unsure = |s: &&Setting| s.name == "force_ssl" && s.value.is_none();
        found.iter().find(unsure).map(|s| (file, s))
    }) {
        return Err(format!(
            "`config.force_ssl` is set in {file} line {} in a way decided when the app starts",
            s.line
        ));
    }
    if let Some((file, line, what)) = elsewhere {
        return Err(format!("{file} line {line} {what}"));
    }
    let place = |file: &str, line: usize| Place {
        file: file.to_owned(),
        line,
        layer: Layer::Rails,
    };
    match of("force_ssl") {
        Some((file, s)) if s.value == Some(true) => {
            if let Some((file, options)) = of("ssl_options") {
                return Err(format!(
                    "`config.force_ssl` is on, and `config.ssl_options` in {file} line {} turns a part of it off or is \
                     written in a way cv cannot follow",
                    options.line
                ));
            }
            Ok(Outcome::SetSafe {
                value: "true".to_owned(),
                at: place(file, s.line),
            })
        }
        Some((file, s)) => Ok(Outcome::SetUnsafe {
            value: "false".to_owned(),
            at: place(file, s.line),
        }),
        None => {
            let version = version(folder, root).ok_or(
                "which version of Rails it runs is not in a Gemfile.lock or a Gemfile here",
            )?;
            let default = table.holding("rails.force_ssl", version).ok_or(
                "the table of defaults has not read the version of Rails that the Gemfile allows",
            )?;
            Ok(if default.safe {
                Outcome::MissingDefaultSafe {
                    defaults: vec![default.clone()],
                }
            } else {
                Outcome::MissingDefaultUnsafe {
                    defaults: vec![default.clone()],
                }
            })
        }
    }
}

struct Setting {
    name: String,
    line: usize,
    /// `None` when what it is set to, or whether it is set at all, is decided when the app starts.
    value: Option<bool>,
}

/// Each `config.force_ssl = ...`, and each `config.ssl_options = ...` that is more than which requests are sent on. An
/// error when the `end` of a block could not be matched to what it ends.
fn settings(words: &[Token]) -> Result<Vec<Setting>, ()> {
    let mut out = Vec::new();
    // Whether each open block may not run.
    let mut open: Vec<bool> = Vec::new();
    for (n, word) in words.iter().enumerate() {
        if word.kind == Kind::Word && !lexed::after(words, n, &["."]) {
            let starts = word.first
                || n.checked_sub(1)
                    .and_then(|at| words.get(at))
                    .is_some_and(|before| {
                        matches!(before.text.as_str(), ";" | "=" | "(" | "||=" | "=>")
                            && before.kind == Kind::Mark
                    });
            // `key: value` is no keyword.
            let is_key = words.get(n + 1).is_some_and(|next| next.is(":"));
            match word.text.as_str() {
                _ if is_key => {}
                "if" | "unless" | "while" | "until" if starts => open.push(true),
                "case" | "begin" | "for" | "def" => open.push(true),
                "class" | "module" => open.push(false),
                "do" => {
                    let loops = words
                        .iter()
                        .take(n)
                        .rev()
                        .take_while(|w| w.line == word.line)
                        .any(|w| w.first && (w.is("while") || w.is("until") || w.is("for")));
                    if !loops {
                        // `Rails.application.configure do` always runs. Another block may not.
                        open.push(!lexed::after(words, n, &["configure"]));
                    }
                }
                "end" => {
                    open.pop().ok_or(())?;
                }
                _ => {}
            }
        }
        let name = word.text.as_str();
        if !matches!(name, "force_ssl" | "ssl_options") || !lexed::after(words, n, &["config", "."])
        {
            continue;
        }
        let Some(sign) = words.get(n + 1) else {
            continue;
        };
        if name == "ssl_options" {
            if sign.kind == Kind::Mark && !only_which_are_sent_on(words, n + 2) {
                out.push(Setting {
                    name: name.to_owned(),
                    line: word.line,
                    value: Some(false),
                });
            }
            continue;
        }
        if sign.is("||=") || sign.is("&&=") || sign.is("=") {
            // The value alone on the rest of its line: `true if ENV["X"]` is not.
            let alone = words
                .get(n + 3)
                .is_none_or(|next| next.line > word.line || next.is(";"));
            let value = match words.get(n + 2) {
                Some(v) if v.is("true") => Some(true),
                Some(v) if v.is("false") || v.is("nil") => Some(false),
                _ => None,
            };
            let certain = alone && sign.is("=") && !open.contains(&true);
            out.push(Setting {
                name: name.to_owned(),
                line: word.line,
                value: value.filter(|_| certain),
            });
        }
    }
    if open.is_empty() { Ok(out) } else { Err(()) }
}

/// Whether the options that begin at `at` say only which requests are sent on to HTTPS, and how: `{ redirect: { exclude:
/// ... } }`, as the settings Rails writes for a new app show.
fn only_which_are_sent_on(words: &[Token], at: usize) -> bool {
    if !words.get(at).is_some_and(|w| w.is("{")) {
        return false;
    }
    let Some(end) = lexed::close(words, at) else {
        return false;
    };
    let mut keys = 0;
    for n in at + 1..end {
        if lexed::opened(words, n) != Some(at) {
            continue;
        }
        let begins = n == at + 1 || lexed::after(words, n, &[","]);
        if begins {
            let whole = lexed::after(words, n + 3, &["redirect", ":", "{"]);
            if !whole {
                return false;
            }
            keys += 1;
        }
    }
    keys == 1
}

/// The releases of Rails the app runs: the one its `Gemfile.lock` names, or those its `Gemfile` allows.
fn version(folder: &Folder, root: &str) -> Option<Version> {
    let named = |name: &str| {
        let whole = format!("{root}{name}");
        folder.rails.iter().find(|f| f.file == whole)
    };
    if let Some(lock) = named("Gemfile.lock") {
        for line in lock.text.lines() {
            // Four spaces is a package that is installed. Six is one that another asks for.
            let Some(rest) = line.strip_prefix("    ") else {
                continue;
            };
            if let Some(found) = ["rails (", "railties ("]
                .iter()
                .find_map(|name| rest.strip_prefix(name)?.strip_suffix(')'))
            {
                return pip_releases(&format!("=={found}"));
            }
        }
    }
    let words = lexed::words(&named("Gemfile")?.text, Lang::Ruby).ok()?;
    let (at, line) = words.windows(2).enumerate().find_map(|(at, w)| match w {
        [gem, name]
            if gem.is("gem") && gem.first && name.kind == Kind::Text && name.text == "rails" =>
        {
            Some((at, gem.line))
        }
        _ => None,
    })?;
    let asked: Vec<String> = words
        .get(at + 2..)?
        .chunks(2)
        .map_while(|pair| match pair {
            [comma, asked] if comma.is(",") && asked.kind == Kind::Text && asked.line == line => {
                Some(asked.text.replace("~>", "~="))
            }
            _ => None,
        })
        .map(|asked| {
            if asked.starts_with(|c: char| c.is_ascii_digit()) {
                format!("=={asked}")
            } else {
                asked
            }
        })
        .collect();
    pip_releases(&asked.join(","))
}
