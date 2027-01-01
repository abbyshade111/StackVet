//! nginx's configuration files (backlog 0737; the owner's choice of nginx and Caddy first, 10 December 2026), read as
//! nginx reads them: directives ending in `;`, and blocks in braces, with `#` comments and quoted words. Nothing is
//! run, and `include` is followed only to files this folder holds.

use crate::Directive;

/// Whether a file's place says it holds nginx's configuration: `nginx.conf`, a `.nginx` file, or a `.conf` file in a
/// folder nginx's own layouts use (`nginx/`, `conf.d/`, `sites-available/`, `sites-enabled/`, `snippets/`, `http.d/`).
/// Only `nginx.conf` itself is named as not read when it cannot be parsed: a `.conf` file in `conf.d/` may be another
/// program's.
pub fn is_nginx(relative: &str) -> bool {
    let lower = relative.to_ascii_lowercase();
    let name = lower.rsplit('/').next().unwrap_or(&lower);
    if name == "nginx.conf" || name.ends_with(".nginx") {
        return true;
    }
    name.ends_with(".conf")
        && lower.split('/').rev().skip(1).any(|folder| {
            matches!(
                folder,
                "nginx" | "conf.d" | "sites-available" | "sites-enabled" | "snippets" | "http.d"
            )
        })
}

/// The last part of a path.
fn name(path: &str) -> &str {
    path.rsplit('/').next().unwrap_or(path)
}

/// The folder a file is in, in small letters.
fn folder(path: &str) -> Option<String> {
    let mut parts = path.rsplit('/');
    parts.next();
    parts
        .next()
        .filter(|f| !f.is_empty())
        .map(str::to_ascii_lowercase)
}

/// Whether a file is in one of the folders Debian's layout keeps a site in, whatever its name (backlog 1085). nginx
/// loads all that is in `sites-enabled/` but what begins with a dot, a backup too (tried on 1.24.0). What is in
/// `sites-available/` is loaded only by a link or a name, so a copy an editor or a package left there is no site.
pub fn is_site(relative: &str) -> bool {
    let name = name(relative);
    let copy = [".bak", ".old", ".orig", ".save", "~"]
        .iter()
        .any(|end| name.ends_with(end))
        || name.contains(".dpkg-");
    !name.starts_with('.')
        && match folder(relative).as_deref() {
            Some("sites-enabled") => true,
            Some("sites-available") => !copy,
            _ => false,
        }
}

/// Whether what a file holds is a part of nginx's settings and not only written like one, as a style sheet is: a block
/// of nginx's, or a setting in none.
pub fn holds_settings(directives: &[Directive]) -> bool {
    directives.iter().any(|d| {
        d.block.is_none() && !d.name.starts_with('@')
            || matches!(
                d.name.as_str(),
                "server" | "upstream" | "map" | "geo" | "http"
            )
    })
}

/// Whether a text that could not be read opens a `server` block, so that leaving it unread is worth saying. Apache keeps
/// its sites in folders of the same names, and opens none.
pub fn opens_a_server(text: &str) -> bool {
    let words: String = text
        .lines()
        .map(|line| line.split('#').next().unwrap_or(""))
        .collect::<Vec<_>>()
        .join(" ")
        .replace('{', " { ");
    let mut before = "";
    words.split_whitespace().any(|word| {
        let opens = before == "server" && word == "{";
        before = word;
        opens
    })
}

/// Whether the name alone says the file is nginx's, so that failing to read it is worth saying.
pub fn named_nginx(relative: &str) -> bool {
    let name = relative
        .rsplit('/')
        .next()
        .unwrap_or(relative)
        .to_ascii_lowercase();
    name == "nginx.conf" || name.ends_with(".nginx")
}

#[derive(Debug, PartialEq)]
enum Token {
    Word(String, usize),
    Open(usize),
    Close(usize),
    End(usize),
}

fn tokens(text: &str) -> Result<Vec<Token>, String> {
    let mut out = Vec::new();
    let mut chars = text.chars().peekable();
    let mut line = 1;
    while let Some(&c) = chars.peek() {
        match c {
            '\n' => {
                line += 1;
                chars.next();
            }
            c if c.is_whitespace() => {
                chars.next();
            }
            '#' => {
                while let Some(&c) = chars.peek() {
                    if c == '\n' {
                        break;
                    }
                    chars.next();
                }
            }
            '{' => {
                out.push(Token::Open(line));
                chars.next();
            }
            '}' => {
                out.push(Token::Close(line));
                chars.next();
            }
            ';' => {
                out.push(Token::End(line));
                chars.next();
            }
            '"' | '\'' => {
                let quote = c;
                let start = line;
                chars.next();
                let mut word = String::new();
                loop {
                    match chars.next() {
                        None => {
                            return Err(format!("a quoted word on line {start} is never closed"));
                        }
                        Some('\\') => {
                            if let Some(next) = chars.next() {
                                if next == '\n' {
                                    line += 1;
                                }
                                word.push(next);
                            }
                        }
                        Some(c) if c == quote => break,
                        Some(c) => {
                            if c == '\n' {
                                line += 1;
                            }
                            word.push(c);
                        }
                    }
                }
                out.push(Token::Word(word, start));
            }
            _ => {
                let mut word = String::new();
                while let Some(&c) = chars.peek() {
                    if c.is_whitespace() || matches!(c, ';' | '{' | '}') {
                        break;
                    }
                    // `${name}` is one word, braces and all.
                    if c == '$' {
                        word.push(c);
                        chars.next();
                        if chars.peek() == Some(&'{') {
                            for c in chars.by_ref() {
                                word.push(c);
                                if c == '}' {
                                    break;
                                }
                            }
                        }
                        continue;
                    }
                    word.push(c);
                    chars.next();
                }
                out.push(Token::Word(word, line));
            }
        }
    }
    Ok(out)
}

/// The file's directives, or why it cannot be read as nginx's configuration.
pub fn parse(text: &str) -> Result<Vec<Directive>, String> {
    let tokens = tokens(text)?;
    let mut at = 0;
    let directives = block(&tokens, &mut at, None, 0)?;
    Ok(directives)
}

/// How many blocks inside one another are read, in this file and in a Caddyfile. People write five or six; each level is
/// one more call of a function to itself, and a file made to go down without end used the whole stack (backlog 0879).
pub(crate) const MOST_INSIDE: usize = 100;

pub(crate) fn too_deep(opened: Option<usize>) -> String {
    format!(
        "the block opened on line {} is more than {MOST_INSIDE} levels deep, further than cv reads",
        opened.unwrap_or(0)
    )
}

fn block(
    tokens: &[Token],
    at: &mut usize,
    opened: Option<usize>,
    depth: usize,
) -> Result<Vec<Directive>, String> {
    if depth > MOST_INSIDE {
        return Err(too_deep(opened));
    }
    let mut out = Vec::new();
    let mut words: Vec<(String, usize)> = Vec::new();
    while let Some(token) = tokens.get(*at) {
        *at += 1;
        match token {
            Token::Word(word, line) => words.push((word.clone(), *line)),
            Token::End(line) => {
                let Some(((name, first), args)) = words.split_first() else {
                    return Err(format!("a `;` with no directive before it on line {line}"));
                };
                out.push(Directive {
                    name: name.clone(),
                    args: args.iter().map(|(w, _)| w.clone()).collect(),
                    line: *first,
                    block: None,
                });
                words.clear();
            }
            Token::Open(line) => {
                let Some(((name, first), args)) = words.split_first() else {
                    return Err(format!("a `{{` with no directive before it on line {line}"));
                };
                let (name, first) = (name.clone(), *first);
                let args = args.iter().map(|(w, _)| w.clone()).collect();
                words.clear();
                let inner = block(tokens, at, Some(*line), depth + 1)?;
                out.push(Directive {
                    name,
                    args,
                    line: first,
                    block: Some(inner),
                });
            }
            Token::Close(line) => {
                if opened.is_none() {
                    return Err(format!("a `}}` on line {line} closes no block"));
                }
                if let Some((word, line)) = words.first() {
                    return Err(format!("`{word}` on line {line} has no `;` after it"));
                }
                return Ok(out);
            }
        }
    }
    if let Some(line) = opened {
        return Err(format!("the block opened on line {line} is never closed"));
    }
    if let Some((word, line)) = words.first() {
        return Err(format!("`{word}` on line {line} has no `;` after it"));
    }
    Ok(out)
}

/// Whether a file name matches the last part of an `include` pattern, where `*` stands for any run of characters.
pub fn name_matches(pattern: &str, name: &str) -> bool {
    let last = pattern.rsplit('/').next().unwrap_or(pattern);
    glob(last.as_bytes(), name.as_bytes())
}

/// The folders of nginx's usual layouts that each hold files for one place in its settings: a file in one of these is
/// never the answer to an `include` of another.
const LAYOUT: [&str; 8] = [
    "conf.d",
    "default.d",
    "http.d",
    "modules-enabled",
    "sites-available",
    "sites-enabled",
    "snippets",
    "stream.d",
];

/// A file that an `include` brings in.
pub struct Included<'a> {
    pub file: &'a str,
    pub directives: &'a [Directive],
    /// It is in the folder the `include` names. Another is taken for the one meant, since a folder often keeps its files
    /// in another place than the server will: it may not be loaded at all. So may one that could be another app's.
    pub sure: bool,
}

/// The files of the folder that an `include` in `file` brings in, by the last folder and the name it asks for. One that
/// is in another folder is taken only where none is in the one named, and never one that is in another folder of
/// nginx's own layouts. `beside` is what the `include` is written among: next to an `http` block no site can stand, so
/// none is guessed there.
pub fn included<'a>(
    all: &'a [(String, Vec<Directive>)],
    file: &str,
    beside: &[Directive],
    pattern: &str,
) -> Vec<Included<'a>> {
    let mut out = by_its_place(all, file, pattern);
    if beside.iter().any(|d| d.name == "http") {
        out.retain(|i| i.sure);
    }
    out
}

/// The folders a file is in, from the outermost.
fn parent(path: &str) -> &str {
    path.rsplit_once('/').map_or("", |(folder, _)| folder)
}

/// How many folders, from the outermost, two files have in common.
fn shared(one: &str, other: &str) -> usize {
    let (one, other) = (parent(one).split('/'), parent(other).split('/'));
    one.zip(other).take_while(|(a, b)| a == b).count()
}

/// Whether the folder that `other`'s is in is above or below the one `file` is in, or the same: elsewhere, it may be
/// another app's.
fn in_line(file: &str, other: &str) -> bool {
    let parts = |path: &str| path.split('/').filter(|p| !p.is_empty()).count();
    let (from, to) = (parent(file), parent(parent(other)));
    let least = parts(from).min(parts(to));
    least == 0 || shared(file, other) >= least
}

fn by_its_place<'a>(
    all: &'a [(String, Vec<Directive>)],
    file: &str,
    pattern: &str,
) -> Vec<Included<'a>> {
    let named: Vec<_> = all
        .iter()
        .filter(|(other, directives)| {
            other != file
                && name_matches(pattern, name(other))
                // A whole configuration is another server's, unless it is asked for by its name.
                && !(pattern.contains('*')
                    && directives.iter().any(|d| d.name == "http" || d.name == "events"))
        })
        .collect();
    let one = |found: &&'a (String, Vec<Directive>), sure: bool| Included {
        file: &found.0,
        directives: &found.1,
        sure,
    };
    // With no folder of its own, it is in the one nginx's main file is in, which is most often the one this is in.
    let Some(asked) = folder(pattern).filter(|f| !f.contains(['*', '$', '?', '['])) else {
        let beside = |other: &str| !pattern.contains('/') && folder(other) == folder(file);
        return named.iter().map(|f| one(f, beside(&f.0))).collect();
    };
    // Two apps in one repository each have a folder of that name: the nearest is meant.
    let within = |of: &str| {
        let mut found: Vec<_> = named
            .iter()
            .filter(|(other, _)| folder(other).as_deref() == Some(of))
            .collect();
        let nearest = found.iter().map(|(other, _)| shared(file, other)).max();
        found.retain(|(other, _)| Some(shared(file, other)) == nearest);
        found
    };
    let there = within(&asked);
    let first = there.first().map(|(file, _)| parent(file));
    let one_place = there.iter().all(|(other, _)| Some(parent(other)) == first);
    let mut out: Vec<Included> = there
        .iter()
        .map(|f| one(f, one_place && in_line(file, &f.0)))
        .collect();
    if asked == "sites-enabled" {
        // What is enabled is most often a link, which is not followed, to a file of `sites-available/`. One that is in
        // both is the same site.
        let more: Vec<Included> = within("sites-available")
            .into_iter()
            .filter(|(other, _)| !out.iter().any(|i| name(i.file) == name(other)))
            .map(|f| one(f, false))
            .collect();
        out.extend(more);
    }
    if out.is_empty() {
        let in_none = |other: &str| !folder(other).is_some_and(|f| LAYOUT.contains(&f.as_str()));
        out.extend(
            named
                .iter()
                .filter(|(other, _)| in_none(other))
                .map(|f| one(f, false)),
        );
    }
    out
}

fn glob(pattern: &[u8], name: &[u8]) -> bool {
    match pattern.split_first() {
        None => name.is_empty(),
        Some((b'*', rest)) => {
            (0..=name.len()).any(|at| name.get(at..).is_some_and(|n| glob(rest, n)))
        }
        Some((c, rest)) => name
            .split_first()
            .is_some_and(|(first, after)| first == c && glob(rest, after)),
    }
}

/// Files nginx's own packages ship beside `nginx.conf`, which set no directive these rules read: an `include` of one
/// leaves nothing unknown.
pub fn is_parameters_file(pattern: &str) -> bool {
    let last = pattern.rsplit('/').next().unwrap_or(pattern);
    last.ends_with(".types")
        || last.ends_with("_params")
        || matches!(last, "proxy_params" | "koi-utf" | "koi-win" | "win-utf")
}
