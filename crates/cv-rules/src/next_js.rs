//! Which hosts a Next.js app may be sent to for an image (backlog 0899): `images.remotePatterns` and `images.domains`
//! in `next.config.js`, for [`NEXT_IMAGE_HOSTS`].
//!
//! A Next.js server answers `/_next/image?url=...` for anybody, fetching the image itself. It fetches from no other host
//! unless the app names it, and `hostname: '**'` names every one. Next.js' own matching was asked for each form below on
//! 31 December 2026 (16.5.3).
//!
//! The file is read as words and not run, so a list put together in code is not assessed.

use crate::Folder;
use crate::defaults::{Table, Version};
use crate::lexed::{self, Kind, Lang, Token};
use crate::outcome::{Assessed, Outcome, Place};
use crate::rules::{NEXT_IMAGE_HOSTS, npm_major, unknown};
use crate::unit::Layer;

/// The names Next.js looks for its settings under, in its order.
const NAMES: [&str; 5] = [
    "next.config.js",
    "next.config.mjs",
    "next.config.ts",
    "next.config.mts",
    "next.config.cjs",
];

pub(crate) fn is_one(name: &str) -> bool {
    NAMES.contains(&name)
}

pub(crate) fn image_hosts(folder: &Folder, table: &Table) -> Vec<Assessed> {
    folder
        .package_jsons
        .iter()
        .filter_map(|(file, text)| {
            let json: serde_json::Value = serde_json::from_str(text).ok()?;
            let asked = json.pointer("/dependencies/next")?.as_str()?;
            let root = file.strip_suffix("package.json")?;
            Some(of_app(folder, table, file, root, npm_major(asked)))
        })
        .collect()
}

fn of_app(
    folder: &Folder,
    table: &Table,
    package: &str,
    root: &str,
    major: Option<u32>,
) -> Assessed {
    let config: Vec<&(String, String)> = folder
        .next_configs
        .iter()
        .filter(|(file, _)| file.strip_prefix(root).is_some_and(is_one))
        .collect();
    let unread = folder
        .unread
        .iter()
        .find(|u| u.file.strip_prefix(root).is_some_and(is_one));
    let outcome = match (config.as_slice(), unread) {
        (_, Some(unread)) => Err(format!("{} could not be read", unread.file)),
        ([], None) => missing(table, major),
        ([(file, text)], None) => match read(text) {
            Err(why) => Err(format!("{file}: {why}")),
            Ok(Hosts::Named(said, line)) => Ok(Outcome::SetSafe {
                value: said,
                at: place(file, line),
            }),
            Ok(Hosts::Any(said, line)) => Ok(Outcome::SetUnsafe {
                value: said,
                at: place(file, line),
            }),
            Ok(Hosts::NotSet) => missing(table, major),
        },
        ([(first, _), (second, _), ..], None) => Err(format!(
            "there is a {first} and a {second}, and Next.js reads one of them"
        )),
    };
    Assessed {
        rule_id: NEXT_IMAGE_HOSTS.id,
        setting: NEXT_IMAGE_HOSTS.setting,
        unit: if root.is_empty() {
            "the Next.js app".to_owned()
        } else {
            format!("the Next.js app in {}", root.trim_end_matches('/'))
        },
        unit_at: config
            .first()
            .map_or_else(|| place(package, 1), |(file, _)| place(file, 1)),
        outcome: outcome.unwrap_or_else(unknown),
        reported_by: None,
    }
}

fn place(file: &str, line: usize) -> Place {
    Place {
        file: file.to_owned(),
        line,
        layer: if file.ends_with("package.json") {
            Layer::PackageJson
        } else {
            Layer::NextJs
        },
    }
}

fn missing(table: &Table, major: Option<u32>) -> Result<Outcome, String> {
    let major = major.ok_or(
        "the package.json's Next.js version is not one major version, so which default applies is not known",
    )?;
    let default = table
        .holding("next.image-hosts", Version::Major(major))
        .ok_or_else(|| format!("the table of defaults has not read Next.js {major}"))?;
    let defaults = vec![default.clone()];
    Ok(if default.safe {
        Outcome::MissingDefaultSafe { defaults }
    } else {
        Outcome::MissingDefaultUnsafe { defaults }
    })
}

/// What a file says of the hosts, each with the line it says it in.
#[derive(Debug, PartialEq, Eq)]
enum Hosts {
    Named(String, usize),
    Any(String, usize),
    NotSet,
}

/// One entry of the list.
enum Entry {
    Named,
    Any(String, usize),
}

fn read(text: &str) -> Result<Hosts, String> {
    let words = lexed::words(text, Lang::JavaScript)?;
    if let Some((_, off)) = words.iter().enumerate().find(|(n, w)| {
        let value = words.get(n + 2);
        words.get(n + 1).is_some_and(|c| c.is(":"))
            && ((w.names("unoptimized") && !value.is_some_and(|v| v.is("false")))
                || (w.names("loader") && value.is_some_and(|v| !v.names("default")))
                || (w.names("output") && value.is_some_and(|v| v.names("export"))))
    }) {
        return Err(format!(
            "line {} turns Next.js' own image server off, or may, so which hosts it could be sent to does not count",
            off.line
        ));
    }
    // `images: {`, `config.images = {`, and `config["images"] = {`.
    let made = |(n, word): &(usize, &Token)| {
        let sets = |at: usize| words.get(at).is_some_and(|w| w.is("=") || w.is(":"));
        word.names("images")
            && (sets(n + 1) || (words.get(n + 1).is_some_and(|w| w.is("]")) && sets(n + 2)))
    };
    if let Some((_, second)) = words.iter().enumerate().filter(made).nth(1) {
        return Err(format!(
            "`images` is set a second time in line {}, and which one counts is decided when the app starts",
            second.line
        ));
    }
    let mut lists = Vec::new();
    for (n, word) in words.iter().enumerate() {
        let patterns = word.names("remotePatterns");
        // `domains` is also a word of the settings for languages, whose list holds no names.
        let domains = word.names("domains")
            && lexed::opened(&words, n).is_some_and(|open| {
                lexed::after(&words, open, &[":"])
                    && open
                        .checked_sub(2)
                        .and_then(|at| words.get(at))
                        .is_some_and(|w| w.names("images"))
            });
        if patterns || domains {
            lists.push((n, word.line, patterns));
        }
    }
    if lists.is_empty() {
        return match could_be_elsewhere(&words) {
            Some(why) => Err(why),
            None => Ok(Hosts::NotSet),
        };
    }
    let mut any = None;
    let mut line = 0;
    for (n, named, patterns) in &lists {
        line = *named;
        for entry in list(&words, *n, *named, *patterns)? {
            if let (Entry::Any(said, line), None) = (entry, &any) {
                any = Some((said, line));
            }
        }
    }
    match any {
        Some((said, line)) => Ok(Hosts::Any(said, line)),
        // A name is no credit where something else may add to the list.
        None => match could_be_elsewhere(&words) {
            Some(why) => Err(why),
            None => Ok(Hosts::Named("only the hosts it names".to_owned(), line)),
        },
    }
}

/// Why the setting could be made where this file does not show it.
fn could_be_elsewhere(words: &[Token]) -> Option<String> {
    for (n, word) in words.iter().enumerate() {
        if word.is("...") {
            return Some(format!(
                "line {} takes in settings from somewhere else, which may name hosts for images",
                word.line
            ));
        }
        if word.names("images")
            && !words
                .get(n + 1)
                .is_some_and(|c| c.is(":") && words.get(n + 2).is_some_and(|v| v.is("{")))
        {
            return Some(format!(
                "`images` in line {} is not written out there",
                word.line
            ));
        }
        // `import x from "y"`, `import "y"`, and `require("y")`: a wrapper from a package may add to the settings.
        let from = match word.kind {
            Kind::Text | Kind::Unclear => {
                lexed::after(words, n, &["from"])
                    || lexed::after(words, n, &["import"])
                    || lexed::after(words, n, &["import", "("])
                    || lexed::after(words, n, &["require", "("])
            }
            _ => false,
        };
        let own = [
            "next",
            "next/constants",
            "next/constants.js",
            "path",
            "url",
            "node:path",
            "node:url",
            "module",
            "node:module",
        ];
        if from && !(word.kind == Kind::Text && own.contains(&word.text.as_str())) {
            return Some(format!(
                "line {} brings in `{}`, which may add hosts for images",
                word.line, word.text
            ));
        }
    }
    None
}

/// The entries of the list the setting at `n`, in `line`, is given.
fn list(words: &[Token], n: usize, line: usize, patterns: bool) -> Result<Vec<Entry>, String> {
    let not_plain =
        || format!("the hosts in line {line} are put together in a way cv does not follow");
    let open = n + 2;
    if !words.get(n + 1).is_some_and(|c| c.is(":")) || !words.get(open).is_some_and(|o| o.is("[")) {
        return Err(not_plain());
    }
    let end = lexed::close(words, open).ok_or_else(not_plain)?;
    // `[...].filter(...)`
    if words
        .get(end + 1)
        .is_some_and(|w| !matches!(w.text.as_str(), "," | "}"))
    {
        return Err(not_plain());
    }
    let mut out = Vec::new();
    let mut at = open + 1;
    while at < end {
        let next = if patterns && lexed::is(words, at, "{") {
            let last = lexed::close(words, at).ok_or_else(not_plain)?;
            let whole = words.get(at..=last).ok_or_else(not_plain)?;
            out.push(host(whole).ok_or_else(not_plain)??);
            last + 1
        } else if patterns
            && let Some([new, class, open, url, close, ..]) = words.get(at..)
            && new.is("new")
            && class.is("URL")
            && open.is("(")
            && url.kind == Kind::Text
            && close.is(")")
        {
            let host = url.text.split_once("://").ok_or_else(not_plain)?.1;
            let host = host.split(['/', '?', '#']).next().unwrap_or(host);
            let host = host.rsplit_once(':').map_or(host, |(host, _)| host);
            out.push(entry(host, url.line)?);
            at + 5
        } else if !patterns && words.get(at).is_some_and(|w| w.kind == Kind::Text) {
            // A name here is taken as it is written: a `*` in it matches nothing.
            out.push(Entry::Named);
            at + 1
        } else {
            return Err(not_plain());
        };
        if next < end && !lexed::is(words, next, ",") {
            return Err(not_plain());
        }
        at = next + 1;
    }
    Ok(out)
}

/// The host of one entry, `{ protocol: 'https', hostname: '**' }`. Next.js refuses one that names none.
fn host(words: &[Token]) -> Option<Result<Entry, String>> {
    if words.iter().any(|w| w.is("...")) {
        return None;
    }
    let at = words.iter().position(|w| w.names("hostname"))?;
    let value = words.get(at + 2)?;
    let written = lexed::is(words, at + 1, ":")
        && value.kind == Kind::Text
        && words.get(at + 3).is_some_and(|w| w.is(",") || w.is("}"));
    written.then(|| entry(&value.text, value.line))
}

fn entry(host: &str, line: usize) -> Result<Entry, String> {
    if !host.contains(['*', '?', '{', '[', '(', '!', '+', '@', '\\']) {
        return Ok(Entry::Named);
    }
    // A star for each part names no host at all. (`*.` and `.**` match none.)
    let is_star = |part: &str| !part.is_empty() && part.chars().all(|c| c == '*');
    if host.split('.').all(is_star) {
        return Ok(Entry::Any(format!("hostname: '{host}'"), line));
    }
    let rest = host.trim_start_matches(['*', '.']);
    let plain = |c: char| c.is_alphanumeric() || matches!(c, '-' | '.' | '_');
    if rest.contains('.') && rest.chars().all(plain) {
        return Ok(Entry::Named);
    }
    Err(format!(
        "the host `{host}` in line {line} is a pattern whose reach cv cannot say"
    ))
}

#[cfg(test)]
#[path = "next_js_tests.rs"]
mod tests;
