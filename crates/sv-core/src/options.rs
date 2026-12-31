//! How `sv`, `cv`, and `av` read the words after a command, before the command reads any of them (backlog 0872; ADR-029,
//! Later, 30 December 2026). A pipeline is set up once and then only its status is looked at, so an option that would
//! change nothing, or take another's place, is refused rather than passed over.
//!
//! - An option the command does not know is refused, never taken for a folder.
//! - `--out=x` is `--out x`.
//! - An option that takes a value needs one, and an empty one (`--out "$OUT"`, with `OUT` not set) is none.
//! - One given twice is refused, since the first would be dropped unsaid. `--fail-on` alone may be given again, and what
//!   each asks for is added up (`crate::exit::FailOn`).
//!
//! What is said names an option, and never what follows its `=`, which may be a token typed in the wrong place.

use std::fmt;

/// The option that may be given more than once.
const ADDS_UP: &str = "--fail-on";

/// What one command takes.
#[derive(Debug, Clone, Copy)]
pub struct Takes<'a> {
    /// The program and the command, such as `cv check`.
    pub command: &'a str,
    /// What the one word that is not an option names, such as `PATH`, with `...` after it when there may be several; or
    /// `None` when it takes none.
    pub word: Option<&'a str>,
    /// Options that stand alone.
    pub flags: &'a [&'a str],
    /// Options followed by a value.
    pub valued: &'a [&'a str],
    /// Options that may be followed by a value: the word after one is its value unless it is another option.
    pub maybe_valued: &'a [&'a str],
}

/// Why the words were refused.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Problem {
    /// An option the command does not have: its name, without what follows an `=`.
    Unknown(String),
    /// An option that needs a value, with none after it.
    NoValue(String),
    /// An option that needs a value, with an empty one after it.
    EmptyValue(String),
    /// An option that needs a value, with another option after it.
    OptionForValue(String, String),
    /// An option that stands alone, given a value with `=`.
    TakesNoValue(String),
    /// An option given a second time.
    Twice(String),
    /// A word where the command takes none.
    NoWord(String),
    /// A second word where it takes one.
    SecondWord(String),
    /// An empty word, as `sv check "$APP"` gives with `APP` not set.
    EmptyWord,
}

/// A problem, and what the command takes, in words for the person who typed it.
#[derive(Debug, Clone)]
pub struct Refused {
    pub problem: Problem,
    command: String,
    word: Option<String>,
    known: Vec<String>,
}

impl std::error::Error for Refused {}

impl fmt::Display for Refused {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let command = &self.command;
        let word = self.word.as_deref().unwrap_or("word");
        match &self.problem {
            Problem::Unknown(name) => {
                let takes = if self.known.is_empty() {
                    "it takes no options but --help".to_owned()
                } else {
                    format!("it takes {}, and --help", self.known.join(", "))
                };
                write!(f, "unknown option for `{command}`: {name} ({takes})")?;
                if self.word.is_some() {
                    write!(
                        f,
                        ". A folder whose name starts with `-` can be given as ./{name}"
                    )?;
                }
                Ok(())
            }
            Problem::NoValue(name) => write!(f, "`{name}` needs a value after it"),
            Problem::EmptyValue(name) => write!(
                f,
                "`{name}` needs a value after it, and was given an empty one. If it comes from a variable, the variable \
                 is not set"
            ),
            Problem::OptionForValue(name, value) => write!(
                f,
                "`{name}` needs a value after it, and was given the option {value}. A folder or file whose name starts \
                 with `-` can be given as ./{value}"
            ),
            Problem::TakesNoValue(name) => {
                write!(f, "`{name}` takes no value: give it alone, or leave it out")
            }
            Problem::Twice(name) => write!(
                f,
                "`{name}` was given twice, and only one of the two could count: give it once"
            ),
            Problem::NoWord(given) => {
                write!(f, "`{command}` takes only options, and was given {given}")
            }
            Problem::SecondWord(given) => write!(
                f,
                "`{command}` takes one {word}, and was given a second: {given}"
            ),
            Problem::EmptyWord => write!(
                f,
                "`{command}` was given an empty word. If it comes from a variable, the variable is not set"
            ),
        }
    }
}

/// An option without what follows its `=`.
fn name_of(arg: &str) -> &str {
    arg.split_once('=').map_or(arg, |(name, _)| name)
}

impl Takes<'_> {
    fn refuse(&self, problem: Problem) -> Refused {
        Refused {
            problem,
            command: self.command.to_owned(),
            word: self.word.map(str::to_owned),
            known: self
                .flags
                .iter()
                .chain(self.valued)
                .chain(self.maybe_valued)
                .map(|option| (*option).to_owned())
                .collect(),
        }
    }

    /// `args` with each `--option=value` made two words, or why the command cannot take them. Nothing is dropped and
    /// nothing is put in another order, so the command reads what it is given as it always did.
    pub fn read(&self, args: &[String]) -> Result<Vec<String>, Refused> {
        let mut read: Vec<String> = Vec::with_capacity(args.len());
        let mut given: Vec<&str> = Vec::new();
        let mut words = 0;
        let mut rest = args.iter().peekable();
        while let Some(arg) = rest.next() {
            let name = name_of(arg);
            let joined = arg.split_once('=').map(|(_, value)| value);
            let needs = self.valued.contains(&name);
            if needs || self.maybe_valued.contains(&name) {
                if given.contains(&name) && name != ADDS_UP {
                    return Err(self.refuse(Problem::Twice(name.to_owned())));
                }
                given.push(name);
                let value = match joined {
                    Some(value) => Some(value),
                    None if needs => rest.next().map(String::as_str),
                    None => rest
                        .next_if(|next| !next.starts_with("--"))
                        .map(String::as_str),
                };
                read.push(name.to_owned());
                match value {
                    None if needs => return Err(self.refuse(Problem::NoValue(name.to_owned()))),
                    None => {}
                    Some("") => return Err(self.refuse(Problem::EmptyValue(name.to_owned()))),
                    // `sv report --out --run` once wrote the report to a folder named `--run` and did not run the app
                    // (the deep review's improvement 7).
                    Some(value) if value.starts_with("--") => {
                        return Err(self.refuse(Problem::OptionForValue(
                            name.to_owned(),
                            name_of(value).to_owned(),
                        )));
                    }
                    Some(value) => read.push(value.to_owned()),
                }
            } else if self.flags.contains(&name) {
                if joined.is_some() {
                    return Err(self.refuse(Problem::TakesNoValue(name.to_owned())));
                }
                read.push(arg.clone());
            } else if arg.starts_with('-') && arg.len() > 1 {
                return Err(self.refuse(Problem::Unknown(name.to_owned())));
            } else if arg.is_empty() {
                return Err(self.refuse(Problem::EmptyWord));
            } else {
                words += 1;
                match self.word {
                    None => return Err(self.refuse(Problem::NoWord(arg.clone()))),
                    Some(word) if words > 1 && !word.ends_with("...") => {
                        return Err(self.refuse(Problem::SecondWord(arg.clone())));
                    }
                    Some(_) => read.push(arg.clone()),
                }
            }
        }
        Ok(read)
    }
}

#[cfg(test)]
#[path = "options_tests.rs"]
mod options_tests;
