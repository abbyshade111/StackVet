//! A settings file written in a programming language, as its words (backlog 0899): what Flask, Rails, Laravel, and
//! Next.js are configured in. It knows a comment from a string and a string from a word, and no grammar beyond that, so
//! that a setting in a comment is never read as one that is set.
//!
//! What it cannot follow (a Ruby heredoc, a string that does not end) is an error for the whole file, and a rule then
//! says that the setting was not assessed.

/// The languages, by what a comment and a string look like in each.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Lang {
    JavaScript,
    Php,
    Python,
    Ruby,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Kind {
    /// A name, a keyword, or a number.
    Word,
    /// A string whose text is written out: no variable is put in it, and nothing in it is escaped.
    Text,
    /// A string whose text is not known from the file.
    Unclear,
    /// Punctuation: one character, or one of [`JOINED`].
    Mark,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Token {
    pub kind: Kind,
    pub text: String,
    pub line: usize,
    /// How far in its line begins, in spaces.
    pub indent: usize,
    /// It is the first of its line.
    pub first: bool,
}

impl Token {
    pub fn is(&self, text: &str) -> bool {
        matches!(self.kind, Kind::Word | Kind::Mark) && self.text == text
    }

    /// The name, whether it is written as a word or as a string: a key.
    pub fn names(&self, name: &str) -> bool {
        matches!(self.kind, Kind::Word | Kind::Text) && self.text == name
    }
}

/// The marks kept whole, each before what it begins with.
const JOINED: [&str; 14] = [
    "...", "**=", "||=", "&&=", "??=", "===", "**", "=>", "==", "!=", "+=", "->", "::", "=~",
];

/// The words of `text`, or why it cannot be read.
pub(crate) fn words(text: &str, lang: Lang) -> Result<Vec<Token>, String> {
    let mut reader = Reader {
        text: text.trim_start_matches('\u{feff}'),
        lang,
        at: 0,
        line: 1,
        indent: 0,
        first: true,
        out: Vec::new(),
    };
    if lang == Lang::Php {
        // What comes before is a page's own text.
        let open = text.find("<?php").ok_or("it holds no `<?php`")?;
        reader.text = text;
        reader.skip(open + "<?php".len());
    }
    reader.run()?;
    Ok(reader.out)
}

struct Reader<'a> {
    text: &'a str,
    lang: Lang,
    at: usize,
    line: usize,
    indent: usize,
    first: bool,
    out: Vec<Token>,
}

impl Reader<'_> {
    fn rest(&self) -> &str {
        self.text.get(self.at..).unwrap_or_default()
    }

    /// Goes past `n` bytes, counting their lines, and never past the end.
    fn skip(&mut self, n: usize) {
        let past = self.rest().get(..n).unwrap_or(self.rest());
        let (lines, bytes) = (past.matches('\n').count(), past.len());
        self.line += lines;
        self.at += bytes;
    }

    fn push(&mut self, kind: Kind, text: String, line: usize) {
        self.out.push(Token {
            kind,
            text,
            line,
            indent: self.indent,
            first: std::mem::take(&mut self.first),
        });
    }

    fn run(&mut self) -> Result<(), String> {
        if self.lang == Lang::Ruby && self.ruby_line()? {
            return Ok(());
        }
        while let Some(next) = self.rest().chars().next() {
            if next == '\n' {
                self.skip(1);
                self.first = true;
                self.indent = 0;
                if self.lang == Lang::Ruby && self.ruby_line()? {
                    return Ok(());
                }
            } else if next.is_whitespace() {
                if self.first {
                    self.indent += if next == '\t' { 8 } else { 1 };
                }
                self.skip(next.len_utf8());
            } else if let Some(end) = self.comment() {
                let end = end.ok_or("a comment in it does not end")?;
                self.skip(end);
            } else if next == '"' || next == '\'' || next == '`' {
                self.string("")?;
            } else if next.is_alphanumeric() || next == '_' || next == '$' {
                let rest = self.rest();
                let end = rest
                    .find(|c: char| !(c.is_alphanumeric() || c == '_' || c == '$'))
                    .unwrap_or(rest.len());
                let (word, after) = rest.split_at_checked(end).unwrap_or((rest, ""));
                let word = word.to_owned();
                let quoted = after.starts_with(['"', '\'']);
                if self.lang == Lang::Python && quoted && is_prefix(&word) {
                    self.at += end;
                    self.string(&word)?;
                } else {
                    self.at += end;
                    self.push(Kind::Word, word, self.line);
                }
            } else if next == '/' && self.a_pattern_begins() {
                let end = self.pattern().ok_or("a pattern in it does not end")?;
                self.push(Kind::Unclear, String::new(), self.line);
                self.skip(end);
            } else if self.a_document_begins() {
                return Err(format!(
                    "it holds a string of several lines (`{}`, line {}), which cv does not read",
                    self.rest().chars().take(3).collect::<String>(),
                    self.line
                ));
            } else {
                let mark = JOINED
                    .iter()
                    .find(|mark| self.rest().starts_with(**mark))
                    .map_or_else(|| next.to_string(), |mark| (*mark).to_owned());
                self.at += mark.len();
                self.push(Kind::Mark, mark, self.line);
            }
        }
        Ok(())
    }

    /// At the start of a line of Ruby: goes past a `=begin` comment, and says whether the program ends here.
    fn ruby_line(&mut self) -> Result<bool, String> {
        if self.rest().starts_with("=begin") {
            let end = self
                .rest()
                .find("\n=end")
                .ok_or("a comment in it does not end")?;
            self.skip(end + "\n=end".len());
            let rest_of_line = self.rest().find('\n').unwrap_or(self.rest().len());
            self.skip(rest_of_line);
        }
        Ok(self
            .rest()
            .strip_prefix("__END__")
            .is_some_and(|after| after.is_empty() || after.starts_with(['\n', '\r'])))
    }

    /// How long a comment that begins here is, with nothing inside for one that does not end.
    fn comment(&self) -> Option<Option<usize>> {
        let rest = self.rest();
        let slashes = matches!(self.lang, Lang::JavaScript | Lang::Php);
        if slashes && let Some(inside) = rest.strip_prefix("/*") {
            return Some(inside.find("*/").map(|end| end + 4));
        }
        // `#[` opens an attribute in PHP 8.
        let hash = match self.lang {
            Lang::JavaScript => self.at == 0 && rest.starts_with("#!"),
            Lang::Php => rest.starts_with('#') && !rest.starts_with("#["),
            Lang::Python | Lang::Ruby => rest.starts_with('#'),
        };
        (hash || (slashes && rest.starts_with("//")))
            .then(|| Some(rest.find('\n').unwrap_or(rest.len())))
    }

    fn a_document_begins(&self) -> bool {
        let rest = self.rest();
        match self.lang {
            Lang::Php => rest.starts_with("<<<"),
            Lang::Ruby => {
                rest.starts_with("<<~")
                    || rest.starts_with("<<-")
                    || rest
                        .strip_prefix("<<")
                        .is_some_and(|after| after.starts_with(|c: char| c.is_uppercase()))
            }
            Lang::JavaScript | Lang::Python => false,
        }
    }

    /// Whether a `/` here opens a regular expression, and is not a division: it is not after a value.
    fn a_pattern_begins(&self) -> bool {
        matches!(self.lang, Lang::JavaScript | Lang::Ruby)
            && self.out.last().is_none_or(|before| match before.kind {
                Kind::Mark => !matches!(before.text.as_str(), ")" | "]" | "}"),
                Kind::Word => matches!(
                    before.text.as_str(),
                    "return" | "if" | "unless" | "when" | "and" | "or" | "not"
                ),
                Kind::Text | Kind::Unclear => false,
            })
    }

    fn pattern(&self) -> Option<usize> {
        let mut escaped = false;
        let mut in_class = false;
        for (at, c) in self.rest().char_indices().skip(1) {
            match c {
                '\n' => return None,
                _ if escaped => escaped = false,
                '\\' => escaped = true,
                '[' => in_class = true,
                ']' => in_class = false,
                '/' if !in_class => return Some(at + 1),
                _ => {}
            }
        }
        None
    }

    /// The string that begins here, after `prefix` (`f` in Python's `f"..."`).
    fn string(&mut self, prefix: &str) -> Result<(), String> {
        let rest = self.rest();
        let quote: String = rest.chars().take(1).collect();
        let triple = quote.repeat(3);
        let quote = if self.lang == Lang::Python && rest.starts_with(&triple) {
            triple
        } else {
            quote
        };
        let line = self.line;
        let body = rest.strip_prefix(quote.as_str()).unwrap_or_default();
        let ends = |at: usize| body.get(at..).is_some_and(|b| b.starts_with(&quote));
        let (mut end, mut clear) = (None, !prefix.to_ascii_lowercase().contains('f'));
        let mut chars = body.char_indices();
        while let Some((at, c)) = chars.next() {
            if ends(at) {
                end = Some(at);
                break;
            }
            if c == '\\' {
                chars.next();
                clear = false;
            }
            if c == '\n' && self.lang == Lang::Python && quote.len() == 1 {
                break;
            }
            let puts_in = match self.lang {
                Lang::JavaScript => quote == "`" && c == '$',
                Lang::Php => quote == "\"" && c == '$',
                Lang::Ruby => quote != "'" && c == '#',
                Lang::Python => false,
            };
            // What is put in may hold the same quote: `"#{ENV["HOST"]}"`.
            if puts_in {
                clear = false;
                if let Some(inside) = body.get(at + 1..).and_then(|b| b.strip_prefix('{')) {
                    let close =
                        closing(inside).ok_or("a value put in a string in it does not end")?;
                    while chars
                        .clone()
                        .next()
                        .is_some_and(|(next, _)| next < at + 2 + close)
                    {
                        chars.next();
                    }
                }
            }
        }
        let end =
            end.ok_or_else(|| format!("the string that opens in line {line} does not end"))?;
        // A command in backticks is run, and what it answers is not in the file.
        let clear = clear && (quote != "`" || self.lang == Lang::JavaScript);
        let kind = if clear { Kind::Text } else { Kind::Unclear };
        let text = body.get(..end).unwrap_or_default().to_owned();
        let whole = 2 * quote.len() + end;
        self.push(kind, text, line);
        self.skip(whole);
        Ok(())
    }
}

/// Where the `}` is that closes what was opened just before `text`.
fn closing(text: &str) -> Option<usize> {
    let mut depth = 0;
    for (at, c) in text.char_indices() {
        match c {
            '{' => depth += 1,
            '}' if depth == 0 => return Some(at),
            '}' => depth -= 1,
            _ => {}
        }
    }
    None
}

/// What may stand before a string of Python's.
fn is_prefix(word: &str) -> bool {
    matches!(
        word.to_ascii_lowercase().as_str(),
        "r" | "b" | "f" | "u" | "t" | "rb" | "br" | "rf" | "fr" | "rt" | "tr"
    )
}

/// Where the bracket opened at `open` is closed.
pub(crate) fn close(tokens: &[Token], open: usize) -> Option<usize> {
    let mut depth = 0usize;
    for (at, token) in tokens.iter().enumerate().skip(open) {
        if token.kind != Kind::Mark {
            continue;
        }
        match token.text.as_str() {
            "(" | "[" | "{" => depth += 1,
            ")" | "]" | "}" => {
                depth = depth.checked_sub(1)?;
                if depth == 0 {
                    return Some(at);
                }
            }
            _ => {}
        }
    }
    None
}

/// The bracket that `at` is directly inside, if it is inside any.
pub(crate) fn opened(tokens: &[Token], at: usize) -> Option<usize> {
    let mut depth = 0usize;
    for (before, token) in tokens.iter().enumerate().take(at).rev() {
        if token.kind != Kind::Mark {
            continue;
        }
        match token.text.as_str() {
            ")" | "]" | "}" => depth += 1,
            "(" | "[" | "{" if depth == 0 => return Some(before),
            "(" | "[" | "{" => depth -= 1,
            _ => {}
        }
    }
    None
}

/// Whether the tokens that end just before `at` are `words`, in order. They are not where the file ends before `at`.
pub(crate) fn after(tokens: &[Token], at: usize, words: &[&str]) -> bool {
    at.checked_sub(words.len())
        .and_then(|from| tokens.get(from..at))
        .is_some_and(|there| there.iter().zip(words).all(|(token, word)| token.is(word)))
}

/// Whether the token at `at` is `text`. It is not where the file ends before it.
pub(crate) fn is(tokens: &[Token], at: usize, text: &str) -> bool {
    tokens.get(at).is_some_and(|token| token.is(text))
}

#[cfg(test)]
#[path = "lexed_tests.rs"]
mod tests;
