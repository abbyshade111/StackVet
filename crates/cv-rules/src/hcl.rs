//! Terraform's own language (HCL), read as far as it is written out (backlog 1039).
//!
//! The blocks and settings of a file, with the line each is on. A value written out in full (a text, a number, a list, an
//! object) is read. Anything Terraform works out when it runs (a variable, a condition, a loop, what a function gives) is
//! kept only as it is written, in [`Value::Unread`] or [`Value::Template`], and nothing here says what it comes to.
//!
//! Written here and not brought in, as nginx's and the Caddyfile's readers are. It was compared with HashiCorp's own
//! parser on real files (ADR-157, "Later, 30 December 2026", backlog 1039).

/// How deep blocks, lists, and texts within texts may go. Real files stay under ten; past this a file is not read.
pub const DEEPEST: usize = 64;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Body {
    pub attributes: Vec<Attribute>,
    pub blocks: Vec<Block>,
}

/// `name = value`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Attribute {
    pub name: String,
    pub line: usize,
    pub value: Value,
}

/// `resource "aws_ecs_task_definition" "web" { ... }`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Block {
    pub kind: String,
    pub labels: Vec<String>,
    pub line: usize,
    pub body: Body,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Value {
    /// A quoted text with nothing in it for Terraform to fill in.
    Text(String),
    /// A whole number, as written.
    Number(String),
    Bool(bool),
    Null,
    List(Vec<Item>),
    Object(Vec<Member>),
    Call {
        name: String,
        args: Vec<Item>,
    },
    /// A quoted text Terraform fills in (`"${var.name}:1"`), as written, without its quotes.
    Template(String),
    /// A text over several lines (`<<EOF`), as written, and the line it starts on.
    Heredoc {
        text: String,
        line: usize,
    },
    /// Anything else, as written, on one line and cut short.
    Unread(String),
}

/// One of a list, or one a function is given.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Item {
    pub line: usize,
    pub value: Value,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Member {
    /// `None` when Terraform works the name out.
    pub key: Option<String>,
    pub line: usize,
    pub value: Value,
}

impl Body {
    pub fn attribute(&self, name: &str) -> Option<&Attribute> {
        self.attributes.iter().find(|a| a.name == name)
    }
}

impl Value {
    /// The value as text for a rule to read. One Terraform works out holds a `$`, which every rule takes as a value not
    /// known.
    pub fn written(&self) -> String {
        match self {
            Value::Text(text) | Value::Number(text) => text.clone(),
            Value::Template(text) if text.contains("${") => text.clone(),
            Value::Template(text) | Value::Unread(text) => format!("${{{text}}}"),
            Value::Bool(value) => value.to_string(),
            Value::Null => "null".to_owned(),
            Value::Call { name, .. } => format!("${{{name}(...)}}"),
            Value::List(_) => "${[...]}".to_owned(),
            Value::Object(_) => "${{...}}".to_owned(),
            Value::Heredoc { .. } => "${<<...}".to_owned(),
        }
    }
}

/// A file's blocks and settings, or the line that could not be read and why.
pub fn parse(text: &str) -> Result<Body, String> {
    let mut reader = Reader::new(text.strip_prefix('\u{feff}').unwrap_or(text), 1);
    reader.body(true)
}

/// JSON written in a text (`container_definitions = "[...]"`, or `<<EOF`). HCL's lists and objects are written as JSON's
/// are, so one reader reads both, and what Terraform fills in is told apart in the same way. `None` when the text is not
/// one value, or holds a condition or a loop (`%{ if ... }`), which can write anything.
pub fn json_in(value: &Value, at: usize) -> Option<Value> {
    let (text, line, one_line) = match value {
        Value::Heredoc { text, line } => (text, *line, false),
        Value::Text(text) => (text, at, true),
        _ => return None,
    };
    if text.contains("%{") {
        return None;
    }
    let mut reader = Reader::new(text, line);
    reader.json = true;
    reader.one_line = one_line;
    let value = reader.expression(Place::Listed).ok()?;
    reader.space(true);
    (reader.peek().is_none() && !matches!(value, Value::Unread(_))).then_some(value)
}

/// Where an expression stands, which decides what ends it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Place {
    /// After `name =` in a block: the line's end.
    Line,
    /// In a list or a call: a comma or the closing bracket. A new line means nothing.
    Listed,
    /// After a name in an object: a comma, the closing brace, or the line's end.
    Member,
}

struct Reader<'a> {
    text: &'a str,
    at: usize,
    line: usize,
    depth: usize,
    /// The text is JSON, whose texts know three escapes more.
    json: bool,
    /// The whole text stands on one line of the file, whatever line ends it holds.
    one_line: bool,
}

fn starts_name(c: char) -> bool {
    c.is_alphabetic() || c == '_'
}

fn in_name(c: char) -> bool {
    c.is_alphanumeric() || c == '_' || c == '-'
}

/// What is written, on one line and cut short.
fn short(text: &str) -> String {
    const MOST: usize = 60;
    let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
    match text.char_indices().nth(MOST) {
        Some((at, _)) => format!("{}...", text.get(..at).unwrap_or(&text)),
        None => text,
    }
}

impl<'a> Reader<'a> {
    fn new(text: &'a str, line: usize) -> Reader<'a> {
        Reader {
            text,
            at: 0,
            line,
            depth: 0,
            json: false,
            one_line: false,
        }
    }

    fn rest(&self) -> &'a str {
        self.text.get(self.at..).unwrap_or_default()
    }

    fn peek(&self) -> Option<char> {
        self.rest().chars().next()
    }

    fn sees(&self, what: &str) -> bool {
        self.rest().starts_with(what)
    }

    fn pass(&mut self, bytes: usize) {
        self.take(bytes);
    }

    /// Goes past the next `bytes` bytes, counting the lines they end, and gives them. Never goes past the end.
    fn take(&mut self, bytes: usize) -> &'a str {
        let past = self.rest().get(..bytes).unwrap_or(self.rest());
        if !self.one_line {
            self.line += past.matches('\n').count();
        }
        self.at += past.len();
        past
    }

    /// What was read from `at` up to here.
    fn since(&self, at: usize) -> &'a str {
        self.text.get(at..self.at).unwrap_or_default()
    }

    fn next(&mut self) -> Option<char> {
        let c = self.peek()?;
        self.pass(c.len_utf8());
        Some(c)
    }

    fn wrong<T>(&self, what: &str) -> Result<T, String> {
        Err(format!("line {}: {what}", self.line))
    }

    fn deeper<T>(
        &mut self,
        read: impl FnOnce(&mut Self) -> Result<T, String>,
    ) -> Result<T, String> {
        if self.depth == DEEPEST {
            return self.wrong("it goes deeper than cv reads");
        }
        self.depth += 1;
        let out = read(self);
        self.depth -= 1;
        out
    }

    /// Goes past spaces and comments, and past line ends when `lines`.
    fn space(&mut self, lines: bool) {
        loop {
            match self.peek() {
                Some('\n') if !lines => return,
                Some(c) if c.is_whitespace() => self.pass(c.len_utf8()),
                Some('#') => self.pass(self.rest().find('\n').unwrap_or(self.rest().len())),
                Some('/') if self.sees("//") => {
                    self.pass(self.rest().find('\n').unwrap_or(self.rest().len()));
                }
                Some('/') if self.sees("/*") => {
                    self.pass(
                        self.rest()
                            .find("*/")
                            .map_or(self.rest().len(), |end| end + 2),
                    );
                }
                _ => return,
            }
        }
    }

    fn name(&mut self) -> Option<&'a str> {
        self.peek().filter(|c| starts_name(*c))?;
        let rest = self.rest();
        let end = rest.find(|c| !in_name(c)).unwrap_or(rest.len());
        Some(self.take(end))
    }

    fn body(&mut self, top: bool) -> Result<Body, String> {
        let mut out = Body::default();
        loop {
            self.space(true);
            match self.peek() {
                None if top => return Ok(out),
                None => return self.wrong("a `{` is never closed"),
                Some('}') if !top => {
                    self.pass(1);
                    return Ok(out);
                }
                _ => {}
            }
            let line = self.line;
            let Some(name) = self.name() else {
                return self.wrong("cv expected the name of a setting or a block");
            };
            self.space(false);
            if self.sees("=") && !self.sees("==") {
                self.pass(1);
                let value = self.expression(Place::Line)?;
                out.attributes.push(Attribute {
                    name: name.to_owned(),
                    line,
                    value,
                });
                continue;
            }
            let mut labels = Vec::new();
            loop {
                self.space(false);
                match self.peek() {
                    Some('{') => break,
                    Some('"') => match self.quoted()? {
                        Value::Text(label) => labels.push(label),
                        _ => return self.wrong("a block's label is not plain text"),
                    },
                    _ => match self.name() {
                        Some(label) => labels.push(label.to_owned()),
                        None => return self.wrong("cv expected `=` or `{`"),
                    },
                }
            }
            self.pass(1);
            let body = self.deeper(|r| r.body(false))?;
            out.blocks.push(Block {
                kind: name.to_owned(),
                labels,
                line,
                body,
            });
        }
    }

    /// Whether an expression in `place` ends here.
    fn ends(&self, place: Place) -> bool {
        match self.peek() {
            None => true,
            Some('}') => true,
            Some('\n') => place != Place::Listed,
            Some(',') => place != Place::Line,
            Some(']' | ')') => place == Place::Listed,
            _ => false,
        }
    }

    fn expression(&mut self, place: Place) -> Result<Value, String> {
        self.space(place == Place::Listed);
        if self.ends(place) {
            return self.wrong("a value is missing");
        }
        let (at, line) = (self.at, self.line);
        if let Some(value) = self.deeper(Self::term)? {
            self.space(place == Place::Listed);
            if self.ends(place) {
                return Ok(value);
            }
        }
        // More follows, or it is nothing written out: kept as it is written.
        (self.at, self.line) = (at, line);
        self.skip(place)?;
        Ok(Value::Unread(short(self.since(at))))
    }

    /// A value written out, or `None`.
    fn term(&mut self) -> Result<Option<Value>, String> {
        let Some(c) = self.peek() else {
            return Ok(None);
        };
        Ok(match c {
            '"' => Some(self.quoted()?),
            '<' if self.heredoc_mark().is_some() => Some(self.heredoc()?),
            '[' => {
                self.pass(1);
                if self.a_loop() {
                    return Ok(None);
                }
                Some(Value::List(self.items(']')?))
            }
            '{' => {
                self.pass(1);
                if self.a_loop() {
                    return Ok(None);
                }
                Some(Value::Object(self.members()?))
            }
            '(' => {
                self.pass(1);
                let mut items = self.items(')')?;
                match (items.pop(), items.is_empty()) {
                    (Some(one), true) => Some(one.value),
                    _ => None,
                }
            }
            c if c.is_ascii_digit() => {
                let rest = self.rest();
                let end = rest
                    .find(|c: char| !c.is_ascii_digit())
                    .unwrap_or(rest.len());
                Some(Value::Number(self.take(end).to_owned()))
            }
            c if starts_name(c) => {
                let name = self.name().unwrap_or_default();
                self.space(false);
                match name {
                    _ if self.sees("(") => {
                        self.pass(1);
                        Some(Value::Call {
                            name: name.to_owned(),
                            args: self.items(')')?,
                        })
                    }
                    "true" => Some(Value::Bool(true)),
                    "false" => Some(Value::Bool(false)),
                    "null" => Some(Value::Null),
                    _ => None,
                }
            }
            _ => None,
        })
    }

    /// Whether what follows a `[` or a `{` is `for`, which makes a list or an object of another.
    fn a_loop(&mut self) -> bool {
        self.space(true);
        self.rest()
            .strip_prefix("for")
            .is_some_and(|after| !after.starts_with(in_name))
    }

    fn items(&mut self, close: char) -> Result<Vec<Item>, String> {
        let mut out = Vec::new();
        loop {
            self.space(true);
            if self.peek() == Some(close) {
                self.pass(1);
                return Ok(out);
            }
            let line = self.line;
            let value = self.expression(Place::Listed)?;
            out.push(Item { line, value });
            self.space(true);
            match self.peek() {
                Some(',') => self.pass(1),
                Some(c) if c == close => {}
                _ => return self.wrong(&format!("cv expected `,` or `{close}`")),
            }
        }
    }

    fn members(&mut self) -> Result<Vec<Member>, String> {
        let mut out = Vec::new();
        loop {
            self.space(true);
            if self.peek() == Some('}') {
                self.pass(1);
                return Ok(out);
            }
            let line = self.line;
            let key = self.key()?;
            self.pass(1);
            let value = self.expression(Place::Member)?;
            out.push(Member { key, line, value });
            self.space(false);
            if self.peek() == Some(',') {
                self.pass(1);
            }
        }
    }

    /// The name a member of an object has, read up to the `=` or `:` after it.
    fn key(&mut self) -> Result<Option<String>, String> {
        let key = match self.peek() {
            Some(c) if starts_name(c) => self.name().map(str::to_owned),
            _ => match self.deeper(Self::term)? {
                Some(Value::Text(key) | Value::Number(key)) => Some(key),
                _ => None,
            },
        };
        self.space(false);
        let there = |r: &Self| r.sees(":") || (r.sees("=") && !r.sees("=="));
        if there(self) {
            return Ok(key);
        }
        // `var.name = ...`: a name that Terraform works out.
        while !there(self) {
            match self.peek() {
                Some('"') => {
                    self.quoted()?;
                }
                Some('[' | '(') => {
                    self.pass(1);
                    self.skip(Place::Listed)?;
                    if self.next().is_none() {
                        return self.wrong("a bracket is never closed");
                    }
                }
                None | Some('\n' | ',' | '{' | '}' | ']' | ')') => {
                    return self.wrong("cv expected `=` or `:` after a name");
                }
                Some(c) => self.pass(c.len_utf8()),
            }
        }
        Ok(None)
    }

    /// Goes to where an expression in `place` ends, minding only what opens and closes.
    fn skip(&mut self, place: Place) -> Result<(), String> {
        let mut open: Vec<char> = Vec::new();
        loop {
            let Some(c) = self.peek() else {
                return if open.is_empty() && place != Place::Member {
                    Ok(())
                } else {
                    self.wrong("a bracket is never closed")
                };
            };
            if open.is_empty() && self.ends(place) {
                return Ok(());
            }
            match c {
                '"' => {
                    self.quoted()?;
                }
                '<' if self.heredoc_mark().is_some() => {
                    self.heredoc()?;
                }
                '#' | '/' => {
                    let at = self.at;
                    self.space(false);
                    if self.at == at {
                        self.pass(1);
                    }
                }
                '[' | '(' | '{' => {
                    open.push(match c {
                        '[' => ']',
                        '(' => ')',
                        _ => '}',
                    });
                    self.pass(1);
                }
                ']' | ')' | '}' => {
                    if open.pop() != Some(c) {
                        return self.wrong(&format!("a `{c}` closes nothing"));
                    }
                    self.pass(1);
                }
                _ => self.pass(c.len_utf8()),
            }
        }
    }

    /// A quoted text, from its first quote past its last.
    fn quoted(&mut self) -> Result<Value, String> {
        self.pass(1);
        let start = self.at;
        let mut plain = String::new();
        let mut filled_in = false;
        let end = loop {
            if self.sees("$${") || self.sees("%%{") {
                plain.push_str(self.take(3).get(1..).unwrap_or_default());
                continue;
            }
            if self.sees("${") || self.sees("%{") {
                filled_in = true;
                self.deeper(Self::filled_in)?;
                continue;
            }
            let before = self.at;
            match self.next() {
                None | Some('\n') => return self.wrong("a quoted text is never closed"),
                Some('"') => break before,
                Some('\\') => match self.escaped() {
                    Some(c) => plain.push(c),
                    // Not an escape cv knows: what it stands for is not said.
                    None => filled_in = true,
                },
                Some(c) => plain.push(c),
            }
        };
        Ok(if filled_in {
            Value::Template(self.text.get(start..end).unwrap_or_default().to_owned())
        } else {
            Value::Text(plain)
        })
    }

    /// The character an escape stands for, read from after its backslash.
    fn escaped(&mut self) -> Option<char> {
        let digits = match self.next()? {
            'n' => return Some('\n'),
            'r' => return Some('\r'),
            't' => return Some('\t'),
            c @ ('"' | '\\') => return Some(c),
            '/' if self.json => return Some('/'),
            'b' if self.json => return Some('\u{8}'),
            'f' if self.json => return Some('\u{c}'),
            'u' => 4,
            'U' if !self.json => 8,
            _ => return None,
        };
        let code = self
            .rest()
            .get(..digits)
            .filter(|d| d.bytes().all(|b| b.is_ascii_hexdigit()))?;
        self.pass(digits);
        u32::from_str_radix(code, 16).ok().and_then(char::from_u32)
    }

    /// `${ ... }` or `%{ ... }`, from its sign past its closing brace.
    fn filled_in(&mut self) -> Result<(), String> {
        self.pass(2);
        self.skip_to_brace()?;
        self.pass(1);
        Ok(())
    }

    fn skip_to_brace(&mut self) -> Result<(), String> {
        // A comma or a line's end means nothing here, so what ends the expression is gone past until it is the brace.
        loop {
            self.skip(Place::Listed)?;
            match self.peek() {
                Some('}') => return Ok(()),
                Some(',') => self.pass(1),
                Some(c) => return self.wrong(&format!("a `{c}` closes nothing")),
                None => return self.wrong("a `${` is never closed"),
            }
        }
    }

    /// The word that ends the text over several lines that starts here, and how long its first mark is.
    fn heredoc_mark(&self) -> Option<(&'a str, usize)> {
        let after = self.rest().strip_prefix("<<")?;
        let word = after.strip_prefix('-').unwrap_or(after);
        let end = word.find(|c| !in_name(c)).unwrap_or(word.len());
        let mark = word.get(..end)?;
        mark.starts_with(starts_name)
            .then_some((mark, self.rest().len() - word.len() + end))
    }

    fn heredoc(&mut self) -> Result<Value, String> {
        let Some((mark, long)) = self.heredoc_mark() else {
            return self.wrong("cv expected `<<` and a word");
        };
        self.pass(long);
        let Some(first) = self.rest().find('\n') else {
            return self.wrong(&format!("`<<{mark}` is never closed"));
        };
        if self
            .rest()
            .get(..first)
            .is_some_and(|l| !l.trim().is_empty())
        {
            return self.wrong(&format!("more follows `<<{mark}` on its line"));
        }
        self.pass(first + 1);
        let line = self.line;
        let start = self.at;
        loop {
            let rest = self.rest();
            let own = rest.split('\n').next().unwrap_or(rest);
            let end = own.len();
            if own.trim() == mark {
                let text = self.since(start).to_owned();
                self.pass(own.trim_end().len());
                return Ok(Value::Heredoc { text, line });
            }
            if end == rest.len() {
                return self.wrong(&format!("`<<{mark}` is never closed"));
            }
            self.pass(end + 1);
        }
    }
}
