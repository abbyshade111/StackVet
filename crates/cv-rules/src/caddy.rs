//! Caddy's Caddyfile (backlog 0737; the owner's choice of nginx and Caddy first, 10 December 2026), read as Caddy 2
//! reads it: a directive per line, a block opened by `{` at the end of a line and closed by `}` on a line of its own,
//! `#` comments, and quoted words. A Caddyfile's first block with no name is its global options; a block named
//! `(name)` is a snippet, pasted in where `import name` stands. Nothing is run. Caddy's JSON configuration is not read.

use crate::Directive;

/// `Caddyfile`, `Caddyfile.prod`, or `prod.Caddyfile`.
pub fn is_caddyfile(file_name: &str) -> bool {
    let lower = file_name.to_ascii_lowercase();
    lower == "caddyfile" || lower.starts_with("caddyfile.") || lower.ends_with(".caddyfile")
}

/// One line's words, with `"..."` and `` `...` `` kept as one word and a `#` that starts a word ending the line.
fn words(line: &str, number: usize) -> Result<Vec<String>, String> {
    let mut out = Vec::new();
    let mut chars = line.chars().peekable();
    while let Some(&c) = chars.peek() {
        if c.is_whitespace() {
            chars.next();
            continue;
        }
        if c == '#' {
            break;
        }
        let mut word = String::new();
        if c == '"' || c == '`' {
            chars.next();
            let mut closed = false;
            while let Some(c2) = chars.next() {
                if c2 == '\\' && c == '"' {
                    if let Some(next) = chars.next() {
                        word.push(next);
                    }
                    continue;
                }
                if c2 == c {
                    closed = true;
                    break;
                }
                word.push(c2);
            }
            if !closed {
                return Err(format!("a quoted word on line {number} is never closed"));
            }
        } else {
            while let Some(&c2) = chars.peek() {
                if c2.is_whitespace() {
                    break;
                }
                word.push(c2);
                chars.next();
            }
        }
        out.push(word);
    }
    Ok(out)
}

/// The Caddyfile's top-level blocks and directives, or why it cannot be read. A Caddyfile that is one site with no
/// braces (an address on its first line, then the site's directives) is returned as that one site's block.
pub fn parse(text: &str) -> Result<Vec<Directive>, String> {
    let mut lines: Vec<(usize, Vec<String>)> = Vec::new();
    for (i, line) in text.lines().enumerate() {
        if line.trim_end().ends_with('\\') {
            return Err(format!(
                "line {} continues onto the next, which cv does not read",
                i + 1
            ));
        }
        if line.contains("<<") {
            return Err(format!(
                "line {} opens a heredoc, which cv does not read",
                i + 1
            ));
        }
        let w = words(line, i + 1)?;
        if !w.is_empty() {
            lines.push((i + 1, w));
        }
    }
    let braced = lines
        .iter()
        .any(|(_, w)| w.iter().any(|word| word == "{" || word == "}"));
    if !braced {
        let Some(((line, first), rest)) = lines.split_first() else {
            return Ok(Vec::new());
        };
        let (name, args) = first.split_first().expect("a line kept has words");
        return Ok(vec![Directive {
            name: name.trim_end_matches(',').to_owned(),
            args: args
                .iter()
                .map(|a| a.trim_end_matches(',').to_owned())
                .collect(),
            line: *line,
            block: Some(rest.iter().map(|(l, w)| flat(*l, w)).collect()),
        }]);
    }
    let mut at = 0;
    block(&lines, &mut at, None, 0)
}

fn flat(line: usize, words: &[String]) -> Directive {
    let (name, args) = words.split_first().expect("a line kept has words");
    Directive {
        name: name.clone(),
        args: args.to_vec(),
        line,
        block: None,
    }
}

fn block(
    lines: &[(usize, Vec<String>)],
    at: &mut usize,
    opened: Option<usize>,
    depth: usize,
) -> Result<Vec<Directive>, String> {
    if depth > crate::nginx::MOST_INSIDE {
        return Err(crate::nginx::too_deep(opened));
    }
    let mut out = Vec::new();
    while *at < lines.len() {
        let (line, words) = &lines[*at];
        *at += 1;
        if words == &["}"] {
            return match opened {
                Some(_) => Ok(out),
                None => Err(format!("a `}}` on line {line} closes no block")),
            };
        }
        if words.iter().any(|w| w == "}") || words[..words.len() - 1].iter().any(|w| w == "{") {
            return Err(format!(
                "line {line} opens or closes a block mid-line, which cv does not read"
            ));
        }
        if words.last().is_some_and(|w| w == "{") {
            let head = &words[..words.len() - 1];
            let inner = block(lines, at, Some(*line), depth + 1)?;
            let (name, args) = match head.split_first() {
                Some((name, args)) => (
                    name.trim_end_matches(',').to_owned(),
                    args.iter()
                        .map(|a| a.trim_end_matches(',').to_owned())
                        .collect(),
                ),
                // The global options block.
                None => (String::new(), Vec::new()),
            };
            out.push(Directive {
                name,
                args,
                line: *line,
                block: Some(inner),
            });
        } else {
            out.push(flat(*line, words));
        }
    }
    match opened {
        Some(line) => Err(format!("the block opened on line {line} is never closed")),
        None => Ok(out),
    }
}
