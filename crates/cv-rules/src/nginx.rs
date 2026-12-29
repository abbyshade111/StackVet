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
    while *at < tokens.len() {
        let token = &tokens[*at];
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

fn glob(pattern: &[u8], name: &[u8]) -> bool {
    match pattern.split_first() {
        None => name.is_empty(),
        Some((b'*', rest)) => (0..=name.len()).any(|i| glob(rest, &name[i..])),
        Some((c, rest)) => name.first() == Some(c) && glob(rest, &name[1..]),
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
