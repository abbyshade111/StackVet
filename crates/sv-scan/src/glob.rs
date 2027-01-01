//! The one wildcard matcher `sv` reads paths with (backlog 0456): a `.gitignore` line (`sv-check`'s `config.rs`), and a
//! semgrep rule's `paths` (`sv-check`'s `adapters.rs`). Each had a matcher of its own, and each lacked what the other
//! had: the `.gitignore` one read `**/x` as `x` anywhere, so `**/.env` matched `my.env`; the semgrep one read `[` and
//! `\` as themselves. `ecosystems.rs` keeps a matcher of its own for workspace members, which name whole folders.

/// Whether `text`, a path with `/` between its parts, matches `pattern`, with git's wildcards:
/// - `*` is any run of characters within one part, and `?` one character, never `/`;
/// - `**/` is no folders or any number of whole ones, and `**` elsewhere any run of characters, `/` included;
/// - `[...]` is one character of a set, with `a-z` for a range and a first `!` or `^` for its opposite, never `/`;
/// - `\` takes the next character as it is.
pub fn matches(pattern: &str, text: &str) -> bool {
    let p: Vec<char> = pattern.chars().collect();
    let t: Vec<char> = text.chars().collect();
    go(&p, &t)
}

fn go(p: &[char], t: &[char]) -> bool {
    match p {
        [] => t.is_empty(),
        // No folders, or any number of whole ones.
        ['*', '*', '/', rest @ ..] => {
            go(rest, t)
                || (t.iter().enumerate())
                    .any(|(i, c)| *c == '/' && go(rest, t.get(i + 1..).unwrap_or_default()))
        }
        ['*', '*', rest @ ..] => left_after(t, t.len()).any(|left| go(rest, left)),
        // Any of the letters up to the next `/`.
        ['*', rest @ ..] => {
            let most = t.iter().position(|c| *c == '/').unwrap_or(t.len());
            left_after(t, most).any(|left| go(rest, left))
        }
        ['?', rest @ ..] => matches!(t, [c, left @ ..] if *c != '/' && go(rest, left)),
        ['[', rest @ ..] => {
            let close = rest.iter().skip(1).position(|c| *c == ']').map(|i| i + 1);
            let Some((set, [_, after @ ..])) = close.and_then(|at| rest.split_at_checked(at))
            else {
                return matches!(t, ['[', left @ ..] if go(rest, left));
            };
            let (negated, mut set) = match set {
                ['!' | '^', set @ ..] => (true, set),
                _ => (false, set),
            };
            let [c, left @ ..] = t else { return false };
            let mut inside = false;
            while let [from, more @ ..] = set {
                if let ['-', to, more @ ..] = more {
                    inside |= from <= c && c <= to;
                    set = more;
                } else {
                    inside |= from == c;
                    set = more;
                }
            }
            inside != negated && *c != '/' && go(after, left)
        }
        ['\\', next, rest @ ..] => matches!(t, [c, left @ ..] if c == next && go(rest, left)),
        [next, rest @ ..] => matches!(t, [c, left @ ..] if c == next && go(rest, left)),
    }
}

/// What is left of `t` after none of its letters, after one, and so on up to `most` of them.
fn left_after(t: &[char], most: usize) -> impl Iterator<Item = &[char]> {
    (0..=most).filter_map(|taken| t.get(taken..))
}

#[cfg(test)]
#[path = "glob_tests.rs"]
mod tests;
