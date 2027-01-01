//! Whether a Laravel app shows its errors to visitors (backlog 0899): `APP_DEBUG`, for [`LARAVEL_APP_DEBUG`].
//!
//! `config/app.php` reads it with `env('APP_DEBUG', false)`, so left out it is off. What turns it on is nearly always a
//! `.env` file, since the `.env.example` a new app comes with says `APP_DEBUG=true`, and `cv` opens none. So an app whose
//! containers say nothing of it is not assessed, and never credited with the safe default. Tried on Laravel 12 on 31
//! December 2026: what a container is given is over what `.env` says, and any text but the few in [`truth`] is on.

use crate::Folder;
use crate::defaults::{Table, Version};
use crate::lexed::{self, Kind, Lang, Token};
use crate::outcome::{Assessed, Outcome, Place};
use crate::rules::{
    LARAVEL_APP_DEBUG, Start, Target, assessed, npm_major, start, targets, unknown,
};
use crate::unit::{Image, Layer};

const NAME: &str = "APP_DEBUG";
const SETTINGS: &str = "config/app.php";

pub(crate) fn is_settings(relative: &str) -> bool {
    relative == SETTINGS || relative.ends_with(&format!("/{SETTINGS}"))
}

/// What an app's `config/app.php` says `debug` is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Debug {
    /// `env('APP_DEBUG', ...)`, and whether it is on with nothing set, where that is written out.
    FromEnv(Option<bool>),
    Written(bool),
}

struct App<'a> {
    root: &'a str,
    /// What it reads, with the line that says so; an error for why that is not known.
    debug: Result<(Debug, Option<usize>), String>,
}

pub(crate) fn app_debug(folder: &Folder, table: &Table) -> Vec<Assessed> {
    let apps: Vec<App> = folder
        .composer_jsons
        .iter()
        .filter_map(|(file, text)| {
            let json: serde_json::Value = serde_json::from_str(text).ok()?;
            let asked = json.get("require")?.get("laravel/framework")?.as_str()?;
            let root = file.strip_suffix("composer.json")?;
            Some(App {
                root,
                debug: debug(folder, table, root, asked),
            })
        })
        .collect();
    if apps.is_empty() {
        return Vec::new();
    }
    // Which app a container runs is not in the files, so one is judged only when every app reads the variable.
    let not_read = apps
        .iter()
        .find(|app| !matches!(app.debug, Ok((Debug::FromEnv(_), _))));
    let mut out: Vec<Assessed> = targets(folder)
        .iter()
        .filter(|t| !matches!(t, Target::Unit(u) if u.helper))
        .filter_map(|target| {
            let (value, at) = given(folder, target)?;
            let outcome = match not_read {
                Some(app) if apps.len() > 1 || app.debug.is_err() => unknown(format!(
                    "{NAME} is set in {} line {}, and cv cannot tell that the app it runs reads it",
                    at.file, at.line
                )),
                // One app, whose settings do not read the variable: what it says there is said below.
                Some(_) => return None,
                None => judged(value.as_deref(), at),
            };
            Some(assessed(&LARAVEL_APP_DEBUG, target, outcome, None))
        })
        .collect();
    let given = !out.is_empty();
    out.extend(apps.iter().filter_map(|app| of_app(app, given)));
    out
}

/// The app's own line: what its settings write out, or, where no container is given the variable, why it is not known.
fn of_app(app: &App, given: bool) -> Option<Assessed> {
    let file = format!("{}{SETTINGS}", app.root);
    let at = |line: usize| Place {
        file: file.clone(),
        line,
        layer: Layer::Laravel,
    };
    let (outcome, line) = match &app.debug {
        Ok((Debug::Written(on), line)) => {
            let at = at(line.unwrap_or(1));
            let line = at.line;
            let outcome = if *on {
                Outcome::SetUnsafe {
                    value: "true".to_owned(),
                    at,
                }
            } else {
                Outcome::SetSafe {
                    value: "false".to_owned(),
                    at,
                }
            };
            (outcome, line)
        }
        _ if given => return None,
        Err(why) => (unknown(why.clone()), 1),
        Ok((Debug::FromEnv(fallback), line)) => {
            let with_nothing = match fallback {
                Some(false) => "off with nothing set, but",
                Some(true) => "on with nothing set, and",
                None => "decided in the code with nothing set, and",
            };
            (
                unknown(format!(
                    "no container here is given {NAME}. It is {with_nothing} a `.env` file on the server may set it, and \
                     cv opens none; the `.env.example` a new Laravel app comes with turns it on"
                )),
                line.unwrap_or(1),
            )
        }
    };
    let unit_at = match (&app.debug, line) {
        // Laravel's own settings, where the app has none.
        (Ok((_, None)) | Err(_), _) => Place {
            file: format!("{}composer.json", app.root),
            line: 1,
            layer: Layer::Laravel,
        },
        (_, line) => at(line),
    };
    Some(Assessed {
        rule_id: LARAVEL_APP_DEBUG.id,
        setting: LARAVEL_APP_DEBUG.setting,
        unit: if app.root.is_empty() {
            "the Laravel app".to_owned()
        } else {
            format!("the Laravel app in {}", app.root.trim_end_matches('/'))
        },
        unit_at,
        outcome,
        reported_by: None,
    })
}

/// What a container is given: its value, `None` for one the file does not hold, and where.
fn given(folder: &Folder, target: &Target) -> Option<(Option<String>, Place)> {
    if let Target::Unit(u) = target
        && let Some(var) = u.env(NAME)
    {
        let at = Place {
            file: u.file.clone(),
            line: var.line,
            layer: u.layer,
        };
        return Some((var.value.clone(), at));
    }
    let Start::Built(d, eff) = start(folder, target) else {
        return None;
    };
    let (setting, _) = eff.env(NAME)?;
    let at = Place {
        file: d.file.clone(),
        line: setting.line,
        layer: Layer::Dockerfile,
    };
    Some((Some(setting.value.clone()), at))
}

fn judged(value: Option<&str>, at: Place) -> Outcome {
    match value {
        None => unknown(format!(
            "it is set in {} line {} from a value the file does not hold",
            at.file, at.line
        )),
        Some(v) if Image::names_variable(v) => unknown(format!(
            "it is set in {} line {} from a variable (`{v}`), decided when the file is used",
            at.file, at.line
        )),
        Some(v) if v.contains('\\') => unknown(format!(
            "it is set in {} line {} with a character written another way (`{v}`)",
            at.file, at.line
        )),
        Some(v) if truth(v) => Outcome::SetUnsafe {
            value: v.to_owned(),
            at,
        },
        Some(v) => Outcome::SetSafe {
            value: v.to_owned(),
            at,
        },
    }
}

/// What Laravel makes of the text: `no` and `off` are on, as any text but these is.
fn truth(value: &str) -> bool {
    // Quotes that reach it are taken off, and what they held is then text: `"false"` is on.
    for quote in ['"', '\''] {
        if let Some(inside) = value
            .strip_prefix(quote)
            .and_then(|v| v.strip_suffix(quote))
        {
            return !matches!(inside, "" | "0");
        }
    }
    !matches!(
        value.to_ascii_lowercase().as_str(),
        "false" | "(false)" | "null" | "(null)" | "empty" | "(empty)" | "" | "0"
    )
}

fn debug(
    folder: &Folder,
    table: &Table,
    root: &str,
    asked: &str,
) -> Result<(Debug, Option<usize>), String> {
    let file = format!("{root}{SETTINGS}");
    if folder.unread.iter().any(|u| u.file == file) {
        return Err(format!("{file} could not be read"));
    }
    if let Some((_, text)) = folder.app_phps.iter().find(|(f, _)| *f == file) {
        let words = lexed::words(text, Lang::Php).map_err(|why| format!("{file}: {why}"))?;
        return written(&words)
            .map(|(debug, line)| (debug, Some(line)))
            .ok_or_else(|| format!("{file} does not say what `debug` is in a way cv can follow"));
    }
    // Without the file, Laravel uses the one it carries itself, since version 11.
    let major = Some(asked).filter(|a| !a.contains('|')).and_then(npm_major);
    let default = major.and_then(|m| table.holding("laravel.app-debug", Version::Major(m)));
    match default {
        Some(default) => Ok((Debug::FromEnv(Some(!default.safe)), None)),
        None => Err(format!(
            "there is no {file}, and the table of defaults has not read what the version of Laravel that composer.json \
             allows does then"
        )),
    }
}

/// `'debug' => (bool) env('APP_DEBUG', false),`
fn written(words: &[Token]) -> Option<(Debug, usize)> {
    let mut all = words.iter().enumerate().filter(|(n, w)| {
        w.kind == Kind::Text && w.text == "debug" && words.get(n + 1).is_some_and(|a| a.is("=>"))
            // One of the settings themselves, and not of a list inside them.
            && lexed::opened(words, *n).is_some_and(|open| lexed::opened(words, open).is_none())
    });
    let (n, word) = all.next()?;
    if all.next().is_some() {
        return None;
    }
    let mut at = n + 2;
    let cast = ["(", "bool", ")"];
    if lexed::after(words, at + 3, &cast) {
        at += 3;
    }
    let ends = |at: usize| {
        words
            .get(at)
            .is_none_or(|w| w.is(",") || w.is("]") || w.is(")"))
    };
    let on = |w: &Token| match w.text.to_ascii_lowercase().as_str() {
        "true" if w.kind == Kind::Word => Some(true),
        "false" if w.kind == Kind::Word => Some(false),
        _ => None,
    };
    let first = words.get(at)?;
    if let Some(on) = on(first).filter(|_| ends(at + 1)) {
        return Some((Debug::Written(on), word.line));
    }
    let named = first.is("env")
        && words.get(at + 1).is_some_and(|w| w.is("("))
        && words
            .get(at + 2)
            .is_some_and(|w| w.kind == Kind::Text && w.text == NAME);
    let end = lexed::close(words, at + 1).filter(|end| named && ends(end + 1))?;
    let fallback = match words.get(at + 3..end)? {
        [] => Some(false),
        [comma, value] if comma.is(",") => on(value),
        [comma, value, last] if comma.is(",") && last.is(",") => on(value),
        _ => None,
    };
    Some((Debug::FromEnv(fallback), word.line))
}

#[cfg(test)]
#[path = "laravel_tests.rs"]
mod tests;
