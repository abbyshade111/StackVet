//! Whom the condition of an access rule lets in: anybody, anybody who has signed in, or only those it goes on to name.
//!
//! Signing in is not permission. An app anybody can make an account on lets everybody in by asking only that they have
//! one, which is what `request.auth != null` and `auth.uid() is not null` ask (backlog 0888).
//!
//! Only a condition that is wholly one of these shapes is read as one. Anything else, a check this does not know
//! included, is [`Lets::Fewer`], and nothing is said of it: guessing would call a careful rule open.

use regex::Regex;
use std::collections::BTreeMap;
use std::sync::LazyLock;

/// Whom a condition lets in, fewest first, so a list of conditions any one of which is enough lets in the most.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Lets {
    /// Some, by a condition this does not read further.
    Fewer,
    /// Anybody who has signed in, whoever they are.
    SignedIn,
    /// Anybody, signed in or not.
    Anybody,
}

/// How far one function of the app's rules is followed into another, so two that call each other come to an end.
const DEEPEST: usize = 5;

/// The conditions of a Firestore or Storage rules file, with the functions the file gives a name to.
pub(super) struct Firebase {
    functions: BTreeMap<String, Option<String>>,
}

impl Firebase {
    /// The functions `code` defines that take nothing and only return a condition: `function signedIn() { return
    /// request.auth != null; }`. A name defined twice is kept as one not known, since which is meant depends on where.
    pub(super) fn of(code: &str) -> Self {
        static FUNCTION: LazyLock<Regex> = LazyLock::new(|| {
            Regex::new(r"(?s)\bfunction\s+(\w+)\s*\(\s*\)\s*\{\s*return\s+([^;{}]*?)\s*;?\s*\}")
                .expect("a fixed pattern")
        });
        static NAMED: LazyLock<Regex> =
            LazyLock::new(|| Regex::new(r"\bfunction\s+(\w+)\s*\(").expect("a fixed pattern"));
        let mut functions: BTreeMap<String, Option<String>> = FUNCTION
            .captures_iter(code)
            .map(|c| (c[1].to_owned(), Some(c[2].to_owned())))
            .collect();
        let mut seen: BTreeMap<&str, usize> = BTreeMap::new();
        for name in NAMED.captures_iter(code) {
            *seen
                .entry(name.get(1).map_or("", |m| m.as_str()))
                .or_default() += 1;
        }
        for (name, times) in seen {
            if times > 1 {
                functions.insert(name.to_owned(), None);
            }
        }
        Self { functions }
    }

    pub(super) fn lets(&self, condition: &str) -> Lets {
        self.follow(condition, 0)
    }

    fn follow(&self, condition: &str, depth: usize) -> Lets {
        static CALL: LazyLock<Regex> =
            LazyLock::new(|| Regex::new(r"^(\w+)\s*\(\s*\)$").expect("a fixed pattern"));
        combined(condition, ("||", "&&"), &|one| {
            if let Some(call) = CALL.captures(one) {
                return match self.functions.get(&call[1]) {
                    Some(Some(body)) if depth < DEEPEST => self.follow(body, depth + 1),
                    _ => Lets::Fewer,
                };
            }
            firebase_part(one)
        })
    }
}

/// One part of a Firebase condition, with no `||` or `&&` in it.
fn firebase_part(one: &str) -> Lets {
    // The date Firebase's test mode writes lets everybody in until that day.
    static ANYBODY: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"^(?:true|request\.time\s*<\s*timestamp\.date\([0-9,\s]*\))$")
            .expect("a fixed pattern")
    });
    // A verified address is one more thing anybody can have.
    static SIGNED_IN: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(
            r"^(?:request\.auth(?:\.uid|\.token(?:\.email)?)?\s*!=\s*null|null\s*!=\s*request\.auth(?:\.uid)?|request\.auth\.token\.email_verified(?:\s*==\s*true)?)$",
        )
        .expect("a fixed pattern")
    });
    part(one, &ANYBODY, &SIGNED_IN)
}

/// Whom a Realtime Database rule lets in: the text of a `.read` or `.write`.
pub(super) fn realtime(condition: &str) -> Lets {
    static ANYBODY: LazyLock<Regex> =
        // The date the test mode writes, in milliseconds, lets everybody in until that day.
        LazyLock::new(|| {
            Regex::new(r"^(?:true|now\s*<=?\s*[0-9]+)$").expect("a fixed pattern")
        });
    static SIGNED_IN: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(
            r"^(?:auth(?:\.uid|\.token)?\s*!==?\s*null|null\s*!==?\s*auth(?:\.uid)?|auth\.token\.email_verified(?:\s*===?\s*true)?)$",
        )
        .expect("a fixed pattern")
    });
    combined(condition, ("||", "&&"), &|one| {
        part(one, &ANYBODY, &SIGNED_IN)
    })
}

/// Whom the condition of a Supabase policy lets in: what is between the brackets of `using (...)`.
pub(super) fn policy(condition: &str) -> Lets {
    policy_with(condition, &|_| None)
}

/// The same for a policy on `storage.objects`, where every file of every bucket is a row: whom it lets in to the files of
/// `bucket`. A part that only says which bucket asks nothing of who somebody is.
pub(super) fn storage_policy(condition: &str, bucket: &str) -> Lets {
    policy_with(condition, &|one| {
        let (named, is) = bucket_part(one)?;
        // Names are compared without their case, as the condition is read.
        let ours = named.iter().any(|n| n.eq_ignore_ascii_case(bucket));
        Some(if ours == is {
            Lets::Anybody
        } else {
            Lets::Fewer
        })
    })
}

/// The buckets a condition says it is about, as they are written.
pub(super) fn buckets(condition: &str) -> Vec<String> {
    static NAMED: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(&format!(
            r#"(?i)\b"?bucket_id"?\s*(?:{ONE_OF}|=\s*{QUOTED})|{QUOTED}\s*=\s*"?bucket_id\b"#
        ))
        .expect("a fixed pattern")
    });
    let mut all: Vec<String> = Vec::new();
    for said in NAMED.find_iter(condition) {
        for name in quoted(said.as_str()) {
            if !all.contains(&name) {
                all.push(name);
            }
        }
    }
    all
}

/// A text in quotes, with the type a dump writes after it.
const QUOTED: &str = r#"'[^']*'(?:\s*::\s*"?text"?)?"#;
/// `in ('a', 'b')`, and the same as a dump writes it.
const ONE_OF: &str =
    r#"in\s*\((?:[^()']|'[^']*')*\)|=\s*any\s*\(\s*\(?\s*array\s*\[(?:[^\]']|'[^']*')*\]"#;

fn quoted(text: &str) -> Vec<String> {
    static TEXT: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"'([^']*)'").expect("a fixed pattern"));
    TEXT.captures_iter(text).map(|c| c[1].to_owned()).collect()
}

/// The buckets one part of a condition names, and whether it says the file is in one of them or in none. `None` when the
/// part is about something else, or about more than that.
fn bucket_part(one: &str) -> Option<(Vec<String>, bool)> {
    static WHICH: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(
            r"^(?:(?:storage\.)?(?:objects\.)?bucket_id ?(?:(=|<>|!=) ?'[^']*'|in ?\( ?'[^']*'(?: ?, ?'[^']*')* ?\)|= ?any ?\( ?\(? ?array ?\[ ?'[^']*'(?: ?, ?'[^']*')* ?\] ?\)? ?\))|'[^']*' ?= ?bucket_id)$",
        )
        .expect("a fixed pattern")
    });
    let c = WHICH.captures(one)?;
    let is = !matches!(c.get(1).map(|m| m.as_str()), Some("<>" | "!="));
    Some((quoted(one), is))
}

fn policy_with(condition: &str, also: &dyn Fn(&str) -> Option<Lets>) -> Lets {
    static ANYBODY: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"^true$").expect("a fixed pattern"));
    static SIGNED_IN: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(
            r"^(?:auth\.(?:uid|jwt|email)\(\) is not null|auth\.role\(\) ?= ?'authenticated'|'authenticated' ?= ?auth\.role\(\)|\(?auth\.jwt\(\) ?->> ?'role'\)? ?= ?'authenticated')$",
        )
        .expect("a fixed pattern")
    });
    // Supabase's advice for speed is to write `(select auth.uid())`, which asks the same.
    static SELECTED: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"\( ?select (auth\.\w+\(\))(?: as \w+)? ?\)").expect("a fixed pattern")
    });
    static CAST: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r" ?:: ?(?:text|uuid)\b").expect("a fixed pattern"));
    let plain = condition
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase()
        // A dump of a database writes every name in quotes: `"auth"."uid"()`.
        .replace('"', "")
        .replace("auth.uid ()", "auth.uid()");
    let plain = CAST.replace_all(&plain, "");
    let plain = SELECTED.replace_all(&plain, "$1");
    combined(&plain, (" or ", " and "), &|one| {
        also(one).unwrap_or_else(|| part(one, &ANYBODY, &SIGNED_IN))
    })
}

fn part(one: &str, anybody: &Regex, signed_in: &Regex) -> Lets {
    if anybody.is_match(one) {
        Lets::Anybody
    } else if signed_in.is_match(one) {
        Lets::SignedIn
    } else {
        Lets::Fewer
    }
}

/// How many conditions inside one another are read. Past it nothing is concluded, so a file made to go down without end
/// does not take `sv` with it.
const MOST_INSIDE: usize = 40;

/// Reads a condition made of parts: any one of those joined by the first of `joins` is enough, and all of those joined
/// by the second are needed.
fn combined(condition: &str, joins: (&str, &str), one: &dyn Fn(&str) -> Lets) -> Lets {
    combined_at(condition, joins, one, 0)
}

fn combined_at(
    condition: &str,
    joins: (&str, &str),
    one: &dyn Fn(&str) -> Lets,
    depth: usize,
) -> Lets {
    if depth > MOST_INSIDE {
        return Lets::Fewer;
    }
    let whole = without_outer_brackets(condition);
    for (join, most) in [(joins.0, true), (joins.1, false)] {
        let parts = split_outside(whole, join);
        if parts.len() > 1 {
            let each = parts.iter().map(|p| combined_at(p, joins, one, depth + 1));
            return if most { each.max() } else { each.min() }.unwrap_or(Lets::Fewer);
        }
    }
    one(whole)
}

/// The text with every pair of brackets that goes round the whole of it taken off.
fn without_outer_brackets(text: &str) -> &str {
    let mut text = text.trim();
    while text.starts_with('(') && inside(text, 0).is_some_and(|i| i.len() + 2 == text.len()) {
        text = text[1..text.len() - 1].trim();
    }
    text
}

/// What is between the `(` at `open` and the `)` that closes it, leaving alone what is in quotes. `None` when `open`
/// is not a `(`, or it is never closed.
pub(super) fn inside(text: &str, open: usize) -> Option<&str> {
    let mut depth = 0usize;
    for (at, c) in outside_quotes(text.get(open..)?) {
        match c {
            '(' => depth += 1,
            ')' if depth == 1 => return text.get(open + 1..open + at),
            ')' => depth = depth.checked_sub(1)?,
            _ if depth == 0 => return None,
            _ => {}
        }
    }
    None
}

/// The text cut at each `join` that is in no brackets and no quotes.
pub(super) fn split_outside<'a>(text: &'a str, join: &str) -> Vec<&'a str> {
    let mut parts = Vec::new();
    let mut from = 0;
    let mut depth = 0i32;
    for (at, c) in outside_quotes(text) {
        match c {
            '(' | '[' | '{' => depth += 1,
            ')' | ']' | '}' => depth -= 1,
            _ => {}
        }
        if depth == 0 && at >= from && text[at..].starts_with(join) {
            parts.push(text[from..at].trim());
            from = at + join.len();
        }
    }
    parts.push(text[from..].trim());
    parts
}

/// Each character that is not in quotes, with where it is. A quote not closed runs to the end.
fn outside_quotes(text: &str) -> impl Iterator<Item = (usize, char)> {
    let mut quote: Option<char> = None;
    text.char_indices().filter(move |(_, c)| match quote {
        Some(q) => {
            if q == *c {
                quote = None;
            }
            false
        }
        None => {
            if matches!(c, '\'' | '"') {
                quote = Some(*c);
            }
            quote.is_none()
        }
    })
}
