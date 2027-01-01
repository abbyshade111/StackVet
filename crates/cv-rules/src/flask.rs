//! Whether Flask's session cookie is marked `Secure` (backlog 0899): `SESSION_COOKIE_SECURE`, for
//! [`FLASK_SESSION_COOKIE_SECURE`].
//!
//! Flask's settings are Python, set in the app's own code in many ways: on `app.config`, in a class that is loaded, or in
//! a file of names. Every `.py` file outside the tests is read for them, as words and not as a program. What each form does
//! was tried on Flask 3.1.3 and 2.0.3 on 31 December 2026: `None` leaves the mark off as `False` does, a name in small
//! letters is not read at all, and `0` marks the cookie in one of the two and not in the other.
//!
//! A finding needs more than the missing setting: an app that never uses the session sends no such cookie.

use crate::Folder;
use crate::defaults::Table;
use crate::lexed::{self, Kind, Lang, Token};
use crate::outcome::{Assessed, Outcome, Place};
use crate::rules::{FLASK_SESSION_COOKIE_SECURE, python_package, unknown};
use crate::unit::Layer;

const SETTING: &str = "SESSION_COOKIE_SECURE";

/// What the folder's Python says of it.
#[derive(Debug, Clone, Default)]
pub struct Python {
    /// Each file that names Flask or the setting.
    files: Vec<Read>,
    /// The first that could not be read and may set it.
    unread: Option<String>,
}

#[derive(Debug, Clone)]
struct Read {
    file: String,
    words: Vec<Token>,
}

impl Python {
    pub(crate) fn take(&mut self, file: &str, text: Result<&str, ()>) {
        let Ok(text) = text else {
            self.unread.get_or_insert_with(|| file.to_owned());
            return;
        };
        if !text.contains("flask") && !text.contains(SETTING) && !text.contains(".config") {
            return;
        }
        match lexed::words(text, Lang::Python) {
            Ok(words) => self.files.push(Read {
                file: file.to_owned(),
                words,
            }),
            Err(_) => {
                self.unread.get_or_insert_with(|| file.to_owned());
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Value {
    On,
    Off,
    /// Decided when the app starts.
    Open,
}

/// Where the setting is made.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Way {
    /// On the app's own `config`, in these functions, the innermost first.
    Direct(Vec<String>),
    /// In a class, or at the top of a file, that something has to load.
    In(String),
    /// Inside an `if`, in a function for one way of running, or in a form not known here.
    Other,
}

struct Mention<'a> {
    file: &'a str,
    line: usize,
    value: Value,
    way: Way,
}

pub(crate) fn session_cookie(folder: &Folder, table: &Table) -> Vec<Assessed> {
    let Some(version) = python_package(folder, "flask") else {
        return Vec::new();
    };
    let python = &folder.python;
    let mentions: Vec<Mention> = python.files.iter().flat_map(mentions).collect();
    let (outcome, unit_at) = match of(python, &mentions) {
        Ok(Some((value, one))) => {
            let at = Place {
                file: one.file.to_owned(),
                line: one.line,
                layer: Layer::Flask,
            };
            let said = Place {
                line: 1,
                ..at.clone()
            };
            let outcome = if value {
                Outcome::SetSafe {
                    value: "True".to_owned(),
                    at,
                }
            } else {
                Outcome::SetUnsafe {
                    value: "False".to_owned(),
                    at,
                }
            };
            (outcome, Some(said))
        }
        Ok(None) => {
            let used = python
                .files
                .iter()
                .find_map(|f| uses_session(f).map(|line| (f, line)));
            match used {
                None => (
                    unknown(
                        "nothing sets it, and no Python file here was seen to use Flask's session, so the app may send no such cookie",
                    ),
                    None,
                ),
                Some((f, line)) => {
                    let default =
                        version.and_then(|v| table.holding("flask.SESSION_COOKIE_SECURE", v));
                    let outcome = match default {
                        Some(default) if default.safe => Outcome::MissingDefaultSafe {
                            defaults: vec![default.clone()],
                        },
                        Some(default) => Outcome::MissingDefaultUnsafe {
                            defaults: vec![default.clone()],
                        },
                        None => unknown(
                            "the dependency files do not pin Flask to releases the table of defaults has read, so the \
                             default that applies is not known",
                        ),
                    };
                    let at = Place {
                        file: f.file.clone(),
                        line,
                        layer: Layer::Flask,
                    };
                    (outcome, Some(at))
                }
            }
        }
        Err(why) => (unknown(why), None),
    };
    vec![Assessed {
        rule_id: FLASK_SESSION_COOKIE_SECURE.id,
        setting: FLASK_SESSION_COOKIE_SECURE.setting,
        unit: "the Flask app".to_owned(),
        unit_at: unit_at.unwrap_or_else(|| Place {
            file: crate::first_file(&folder.python_deps),
            line: 1,
            layer: Layer::Flask,
        }),
        outcome,
        reported_by: None,
    }]
}

/// Whether it is on or off and by which line, `None` when nothing sets it, or why that is not known.
fn of<'a>(
    python: &Python,
    mentions: &'a [Mention<'a>],
) -> Result<Option<(bool, &'a Mention<'a>)>, String> {
    if let Some(file) = &python.unread {
        return Err(format!("{file} could not be read, and may set it"));
    }
    if let Some(one) = mentions.iter().find(|m| m.value == Value::Open) {
        return Err(format!(
            "it is set in {} line {} to a value decided when the app starts",
            one.file, one.line
        ));
    }
    if let Some((file, line, what)) = python.files.iter().find_map(set_from_outside) {
        return Err(format!("{file} line {line} {what}, which may set it"));
    }
    let Some(first) = mentions.first() else {
        return Ok(None);
    };
    if let Some(other) = mentions.iter().find(|m| m.value != first.value) {
        return Err(format!(
            "it is set one way in {} line {} and the other in {} line {}, and which one the app runs with is decided when \
             it starts",
            first.file, first.line, other.file, other.line
        ));
    }
    let apps = python.files.iter().flat_map(|read| {
        let words = &read.words;
        (0..words.len()).filter(|n| lexed::is(words, *n, "Flask") && lexed::is(words, n + 1, "("))
    });
    if first.value == Value::On && apps.count() > 1 {
        return Err(format!(
            "it is on in {} line {}, and there is more than one Flask app here",
            first.file, first.line
        ));
    }
    // Off is off, loaded or not: it is what Flask does with nothing set.
    if first.value == Value::Off {
        return Ok(Some((false, first)));
    }
    match mentions.iter().find(|m| match &m.way {
        Way::Direct(functions) => functions.iter().all(|name| is_called(python, name)),
        Way::In(name) => is_loaded(python, name),
        Way::Other => false,
    }) {
        Some(one) => Ok(Some((true, one))),
        None => Err(format!(
            "it is set in {} line {}, where cv cannot tell that the app always runs with it",
            first.file, first.line
        )),
    }
}

fn mentions(read: &Read) -> Vec<Mention<'_>> {
    let words = &read.words;
    let mut out = Vec::new();
    for (n, word) in words.iter().enumerate() {
        if !word.names(SETTING) {
            continue;
        }
        // `SETTING = `, `SETTING=`, `"SETTING": `, and `config["SETTING"] = `.
        let sign = match (word.kind, words.get(n + 1)) {
            (Kind::Text, Some(next)) if next.is("]") => n + 2,
            _ => n + 1,
        };
        let sets = words.get(sign).is_some_and(|s| {
            s.is("=") || (s.is(":") && (word.kind == Kind::Text || typed(words, sign)))
        });
        if !sets {
            // Read, and not set, but for the few that set it, or take it away, another way.
            let statement = words.iter().take(n).rfind(|w| w.first);
            let by_name = statement.is_some_and(|w| w.is("del") && w.line == word.line)
                || word.kind == Kind::Text
                    && lexed::opened(words, n)
                        .and_then(|open| open.checked_sub(1))
                        .is_some_and(|f| {
                            ["setdefault", "setattr", "pop"]
                                .iter()
                                .any(|name| lexed::is(words, f, name))
                        });
            if by_name {
                out.push(Mention {
                    file: &read.file,
                    line: word.line,
                    value: Value::Open,
                    way: Way::Other,
                });
            }
            continue;
        }
        // `SETTING: bool = True`
        let sign = if lexed::is(words, sign, ":") && word.kind == Kind::Word {
            sign + 2
        } else {
            sign
        };
        let ends = words
            .get(sign + 2)
            .is_none_or(|w| w.first || matches!(w.text.as_str(), "," | ")" | "}" | ";"));
        let value = match words.get(sign + 1) {
            Some(v) if ends && v.is("True") => Value::On,
            Some(v) if ends && (v.is("False") || v.is("None")) => Value::Off,
            _ => Value::Open,
        };
        out.push(Mention {
            file: &read.file,
            line: word.line,
            value,
            way: way(read, n),
        });
    }
    out
}

/// `SETTING: bool = `
fn typed(words: &[Token], colon: usize) -> bool {
    words.get(colon + 2).is_some_and(|w| w.is("="))
}

fn way(read: &Read, n: usize) -> Way {
    let words = &read.words;
    let Some((class, functions)) = around(words, n) else {
        return Way::Other;
    };
    let open = lexed::opened(words, n);
    let on_config = |at: usize| lexed::after(words, at, &[".", "config"]);
    if let Some(open) = open {
        let direct = (lexed::is(words, open, "[") && on_config(open))
            || (lexed::is(words, open, "(") && given_to_config(words, open))
            // `config.update({"...": True})`
            || (lexed::is(words, open, "{")
                && open.checked_sub(1).is_some_and(|paren| {
                    lexed::is(words, paren, "(") && given_to_config(words, paren)
                }));
        return if direct {
            Way::Direct(functions)
        } else {
            Way::Other
        };
    }
    match class {
        Some(name) if functions.is_empty() => Way::In(name),
        None if words.get(n).is_some_and(|w| w.indent == 0) => Way::In(
            read.file
                .rsplit('/')
                .next()
                .unwrap_or(&read.file)
                .trim_end_matches(".py")
                .to_owned(),
        ),
        _ => Way::Other,
    }
}

/// `app.config.update(` and `app.config.from_mapping(`, given the bracket.
fn given_to_config(words: &[Token], paren: usize) -> bool {
    ["update", "from_mapping"]
        .iter()
        .any(|name| lexed::after(words, paren, &[".", "config", ".", name]))
}

/// The nearest class around the word at `n`, and each function; `None` when it is inside something that may not run. A line
/// is inside those before it that begin further left.
fn around(words: &[Token], n: usize) -> Option<(Option<String>, Vec<String>)> {
    // The line the statement begins in: brackets may have carried it over several.
    let mut at = n;
    while let Some(open) = lexed::opened(words, at) {
        at = open;
    }
    let (start, begins) = words
        .iter()
        .enumerate()
        .take(at + 1)
        .rfind(|(_, w)| w.first)?;
    let (mut class, mut functions) = (None, Vec::new());
    let mut indent = begins.indent;
    if may_not_run(begins) {
        return None;
    }
    let mut below = false;
    for (i, word) in words.iter().enumerate().take(start).rev() {
        if !word.first || lexed::opened(words, i).is_some() {
            continue;
        }
        // What wraps a function decides when it runs: `@app.cli.command()`.
        if below && word.indent == indent && word.is("@") {
            return None;
        }
        below = false;
        if word.indent >= indent {
            if indent == 0 {
                break;
            }
            continue;
        }
        indent = word.indent;
        if may_not_run(word) {
            return None;
        }
        let name = words.get(i + 1 + usize::from(word.is("async")));
        let name = name.map(|w| w.text.clone()).unwrap_or_default();
        if word.is("def") || word.is("async") {
            functions.push(name);
            below = true;
        } else if word.is("class") {
            class.get_or_insert(name);
        }
    }
    Some((class, functions))
}

/// Whether anything but its own `def` names the function, or it is one of the two that Flask looks for by itself.
fn is_called(python: &Python, name: &str) -> bool {
    let factory = matches!(name, "create_app" | "make_app");
    factory
        || python.files.iter().any(|read| {
            let words = &read.words;
            words
                .iter()
                .enumerate()
                .any(|(n, w)| w.is(name) && !lexed::after(words, n, &["def"]))
        })
}

fn may_not_run(word: &Token) -> bool {
    [
        "if", "elif", "else", "for", "while", "try", "except", "finally", "with", "match", "case",
    ]
    .iter()
    .any(|w| word.is(w))
}

/// Whether the app always loads the class or the file `name`: `app.config.from_object(Production)`,
/// `from_object("shop.config.Production")`, or a class of the folder's own made from it.
fn is_loaded(python: &Python, name: &str) -> bool {
    let mut names = vec![name.to_owned()];
    // Each class made from one of them, and from it in turn.
    let mut looked = 0;
    while let Some(from) = names.get(looked).filter(|_| names.len() < 100).cloned() {
        looked += 1;
        for read in &python.files {
            for (n, word) in read.words.iter().enumerate() {
                let (true, Some([made, open, ..])) = (word.is("class"), read.words.get(n + 1..))
                else {
                    continue;
                };
                if !open.is("(") {
                    continue;
                }
                let made = &made.text;
                let bases = lexed::close(&read.words, n + 2).unwrap_or(n + 2);
                let from_it = (n + 2..bases).any(|i| {
                    lexed::is(&read.words, i, &from) && !lexed::is(&read.words, i + 1, ".")
                });
                if from_it && !names.contains(made) {
                    names.push(made.clone());
                }
            }
        }
    }
    python.files.iter().any(|read| {
        let words = &read.words;
        words.iter().enumerate().any(|(n, word)| {
            let file = word.is("from_pyfile");
            if !(word.is("from_object") || file) || !lexed::after(words, n, &["config", "."]) {
                return false;
            }
            let Some(end) = lexed::close(words, n + 1) else {
                return false;
            };
            let given = words.get(n + 2..end).unwrap_or_default();
            let last = match given {
                [one] if one.kind == Kind::Text && file => one.text.strip_suffix(".py"),
                [one] if one.kind == Kind::Text => one.text.rsplit('.').next(),
                [.., one]
                    if one.kind == Kind::Word
                        && given.iter().all(|w| w.kind == Kind::Word || w.is(".")) =>
                {
                    Some(one.text.as_str())
                }
                // `from_object(Production())`
                [one, open, close] if one.kind == Kind::Word && open.is("(") && close.is(")") => {
                    Some(one.text.as_str())
                }
                _ => None,
            };
            last.is_some_and(|last| names.iter().any(|n| n == last))
                && around(words, n).is_some_and(|(_, functions)| {
                    functions.iter().all(|name| is_called(python, name))
                })
        })
    })
}

/// What takes the app's settings from outside its Python, or makes the cookie another way.
fn set_from_outside(read: &Read) -> Option<(&str, usize, String)> {
    let words = &read.words;
    words.iter().enumerate().find_map(|(n, word)| {
        let of_config = lexed::after(words, n, &["config", "."]);
        let what = match word.text.as_str() {
            _ if word.kind != Kind::Word && word.text != "SESSION_COOKIE_PARTITIONED" => return None,
            "from_prefixed_env" | "from_envvar" | "from_file" | "from_json" if of_config => {
                format!("takes settings from outside the code (`{}`)", word.text)
            }
            // A file by another name than one of Python's is not read here.
            "from_pyfile"
                if of_config
                    && !words
                        .get(n + 2)
                        .is_some_and(|w| w.kind == Kind::Text && w.text.ends_with(".py")) =>
            {
                "loads a file of settings cv does not read".to_owned()
            }
            // `config.update(settings)`, `config.update(**settings)`, and `config[name] = value`.
            "update" | "from_mapping"
                if lexed::after(words, n, &[".", "config", "."])
                    && !words.get(n + 2).is_some_and(|w| {
                        w.is("{") || w.is(")") || words.get(n + 3).is_some_and(|s| s.is("="))
                    }) =>
            {
                "gives the app settings that are not written there".to_owned()
            }
            "config"
                if lexed::after(words, n, &["."]) && words.get(n + 1).is_some_and(|w| w.is("=")) =>
            {
                "gives the app other settings than Flask's own".to_owned()
            }
            "config"
                if lexed::after(words, n, &["."])
                    && words.get(n + 1).is_some_and(|w| w.is("["))
                    && words.get(n + 2).is_some_and(|w| w.kind != Kind::Text)
                    && lexed::close(words, n + 1)
                        .is_some_and(|end| words.get(end + 1).is_some_and(|w| w.is("="))) =>
            {
                "sets a setting whose name is not written there".to_owned()
            }
            "Talisman" | "flask_talisman" => {
                "uses Flask-Talisman, which marks the session cookie itself unless told not to".to_owned()
            }
            // Flask marks such a cookie `Secure` too, since 3.1.
            "SESSION_COOKIE_PARTITIONED" => {
                "speaks of `SESSION_COOKIE_PARTITIONED`, which marks the cookie Secure when it is on".to_owned()
            }
            "session_interface" => "puts another program in charge of the session".to_owned(),
            _ => return None,
        };
        Some((read.file.as_str(), word.line, what))
    })
}

/// The line that shows the app uses Flask's session, or a package that keeps who is signed in there.
fn uses_session(read: &Read) -> Option<usize> {
    let words = &read.words;
    let packages = [
        "flask_login",
        "flask_wtf",
        "flask_session",
        "flask_security",
    ];
    words.iter().enumerate().find_map(|(n, word)| {
        let imported =
            |at: usize| lexed::after(words, at, &["import"]) || lexed::after(words, at, &["from"]);
        let package = packages.iter().any(|p| word.is(p)) && imported(n);
        // `from flask import Flask, session`, over one line or in brackets.
        let own = word.is("from")
            && word.first
            && words.get(n + 1).is_some_and(|w| w.is("flask"))
            && words.get(n + 2).is_some_and(|w| w.is("import"))
            && {
                let bracket = words.get(n + 3).is_some_and(|w| w.is("("));
                let end = if bracket {
                    lexed::close(words, n + 3).unwrap_or(n + 3)
                } else {
                    let next = words.iter().skip(n + 3).position(|w| w.first);
                    next.map_or(words.len(), |past| n + 3 + past)
                };
                words
                    .get(n + 3..end)
                    .unwrap_or_default()
                    .iter()
                    .any(|w| w.is("session") || w.is("flash"))
            };
        let whole = word.is("session") && lexed::after(words, n, &["flask", "."]);
        (package || own || whole).then_some(word.line)
    })
}
