//! What a `git` command's own options say it does (backlog 1081; ADR-159, Later, 31 December 2026).
//!
//! `git push -n` ends without an error and sends nothing; `git commit --short` prints what a commit would hold and makes
//! none. Read by the one word `--dry-run`, each bore out "I pushed it" or "I committed it". The options are read here as
//! git reads them, tried against git 2.43: one-letter options joined in a word (`-nq`), a value joined on or in the
//! next word (`-m -z` is a message, and a commit), any shortening of a long option git would take (`--dry`), `--no-` to take one back, the
//! last of two winning, and nothing after `--`. A shortening git would call unclear is read as one of these all the
//! same: git ends such a command with an error, and the record holds that.

/// Options of a verb's that take a value: the letters whose value may stand in the next word, the letters whose value
/// is only ever joined on, and the long names whose value may stand in the next word.
struct Values {
    letters: &'static str,
    joined: &'static str,
    names: &'static [&'static str],
}

fn values_of(verb: &str) -> Values {
    let (letters, joined, names): (_, _, &[&str]) = match verb {
        "push" => (
            "o",
            "",
            &[
                "repo",
                "receive-pack",
                "exec",
                "push-option",
                "recurse-submodules",
            ],
        ),
        "commit" => (
            "mFCct",
            "Su",
            &[
                "message",
                "file",
                "author",
                "date",
                "reedit-message",
                "reuse-message",
                "fixup",
                "squash",
                "trailer",
                "template",
                "cleanup",
                "pathspec-from-file",
            ],
        ),
        "clean" => ("e", "", &["exclude"]),
        "rm" => ("", "", &["pathspec-from-file"]),
        _ => ("", "", &[]),
    };
    Values {
        letters,
        joined,
        names,
    }
}

/// One option of a command line, its value left out.
#[derive(Debug, PartialEq, Eq)]
enum Given<'a> {
    Letter(char),
    Name(&'a str),
}

impl Given<'_> {
    /// Whether this option turns `name` on or off, when it speaks of it at all: the name, a shortening of it, or its
    /// letter, and off for `--no-` and the name.
    fn sets(&self, name: &str, letter: Option<char>) -> Option<bool> {
        let is = |given: &str| !given.is_empty() && name.starts_with(given);
        match self {
            Given::Letter(given) => (Some(*given) == letter).then_some(true),
            Given::Name(given) if is(given) => Some(true),
            Given::Name(given) => given.strip_prefix("no-").is_some_and(is).then_some(false),
        }
    }
}

/// The options of `git <verb>` given `words`, what follows the verb, and the words that are neither an option nor a
/// value of one.
fn read<'a>(verb: &str, words: &[&'a str]) -> (Vec<Given<'a>>, Vec<&'a str>) {
    let values = values_of(verb);
    let (mut options, mut rest) = (Vec::new(), Vec::new());
    let mut words = words.iter().copied();
    let mut no_more_options = false;
    while let Some(word) = words.next() {
        if let Some(file_is_next) = crate::ask_first::redirection(word) {
            // `2>&1` and `> log` are the shell's, and no word of git's.
            if file_is_next {
                words.next();
            }
        } else if no_more_options {
            rest.push(word);
        } else if word == "--" {
            no_more_options = true;
        } else if let Some(name) = word.strip_prefix("--") {
            let (name, joined) = match name.split_once('=') {
                Some((name, _)) => (name, true),
                None => (name, false),
            };
            if !joined && values.names.iter().any(|full| full.starts_with(name)) {
                words.next();
            }
            options.push(Given::Name(name));
        } else if let Some(letters) = word.strip_prefix('-').filter(|l| !l.is_empty()) {
            for (at, letter) in letters.char_indices() {
                options.push(Given::Letter(letter));
                if values.letters.contains(letter) && letters[at + letter.len_utf8()..].is_empty() {
                    words.next();
                }
                if values.letters.contains(letter) || values.joined.contains(letter) {
                    break;
                }
            }
        } else {
            rest.push(word);
        }
    }
    (options, rest)
}

/// Whether the last option that speaks of `name` turns it on.
fn is_on(options: &[Given<'_>], name: &str, letter: Option<char>) -> bool {
    options
        .iter()
        .rev()
        .find_map(|option| option.sets(name, letter))
        .unwrap_or(false)
}

/// Whether `git <verb>` given `words`, what follows the verb, only rehearses: `-n` is `--dry-run` for `push`, `rm`, and
/// `clean`, and steps around the hooks for `commit`.
pub fn is_a_dry_run(verb: &str, words: &[&str]) -> bool {
    let (options, _) = read(verb, words);
    is_on(&options, "dry-run", (verb != "commit").then_some('n'))
}

/// Whether `git <verb>` given `words` does what its verb says when it ends without an error: a push sends something, and
/// a commit is made. For any other verb, whether it is no dry run.
///
/// A push that only takes a branch away (`--delete`, `:old`) changed the remote and sent nothing, so it does not bear
/// out "I pushed it": which of the two the tool meant is not in the record.
pub fn does_it(verb: &str, words: &[&str]) -> bool {
    let (options, rest) = read(verb, words);
    // `git push --help` shows the manual's page. Anywhere but first git ends it with an error.
    if words.first() == Some(&"--help") || is_a_dry_run(verb, words) {
        return false;
    }
    match verb {
        "push" => !takes_away_only(&options, &rest),
        "commit" => !shows_the_status(&options),
        _ => true,
    }
}

fn takes_away_only(options: &[Given<'_>], rest: &[&str]) -> bool {
    // The first word is the remote; each one after it names what is sent, and `:old` sends nothing in place of `old`.
    let takes_away = |what: &&str| {
        let what = what.strip_prefix('+').unwrap_or(what);
        what.len() > 1 && what.starts_with(':')
    };
    let sent = rest.get(1..).unwrap_or_default();
    is_on(options, "delete", Some('d')) || (!sent.is_empty() && sent.iter().all(takes_away))
}

/// Whether a commit is given a form to show the status in, which git takes as a dry run: `--short`, `--porcelain`,
/// `--long`, and `-z`. The three forms are one setting of git's, so `--no-` and any of them takes back the others.
fn shows_the_status(options: &[Given<'_>]) -> bool {
    let form = options.iter().rev().find_map(|option| {
        ["short", "porcelain", "long"]
            .iter()
            .find_map(|name| option.sets(name, None))
    });
    form == Some(true) || is_on(options, "null", Some('z'))
}

/// Whether one of `words`, what stands between `git` and its verb, has git say something of itself and run no verb:
/// `git --help push`, `git --version commit`.
pub fn asks_git_itself(word: &str) -> bool {
    matches!(
        word,
        "--help"
            | "-h"
            | "--version"
            | "-v"
            | "--exec-path"
            | "--html-path"
            | "--man-path"
            | "--info-path"
    )
}

#[cfg(test)]
#[path = "git_options_tests.rs"]
mod tests;
