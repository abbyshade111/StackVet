//! One reading of a command line as a shell takes it: its simple commands, and what joins each to the next (23
//! December 2026).
//!
//! `av` reads a command the tool ran to say what it was: a test run, a push. Split at every `&`, `|`, and `;`
//! wherever they stood, a commit message holding `; jest` inside its quotes read as a test run, and nothing kept
//! what came after a command, so `pytest | tail -20`, `npm test || true`, and `pytest; echo done` read as test runs
//! that finished without an error, though each ends without one whatever the tests did. This reader knows quotes,
//! keeps the operator after each part, and marks a part inside `$( )` or backticks, whose ending the shell throws
//! away (the command it stands in keeps `$(…)` in its place). It is a reading for those questions, not a shell: it expands nothing and runs nothing.

/// What joins a simple command to what follows it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Then {
    /// Nothing follows.
    End,
    /// `&&`: the next runs only when this one ended without an error.
    And,
    /// `||`: the next runs only when this one failed.
    Or,
    /// `|`: its output goes to the next, and the ending kept is the next one's.
    Pipe,
    /// `;` or a new line: the next runs whatever happened.
    Next,
    /// `&`: left running, and its ending is not waited for.
    Background,
}

/// One simple command: its words, quotes taken off, and what joins it to the next.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Part {
    pub words: Vec<String>,
    pub then: Then,
    /// Inside `$( )` or backticks: the shell keeps what it printed and throws its ending away.
    pub substituted: bool,
    /// Which `( )`, `$( )`, or backticks it stands directly inside, by a number of its own; 0 for none.
    pub group: usize,
    /// Each of those it stands inside, from the outermost: the last is `group`.
    pub within: Vec<usize>,
}

/// What encloses the text being read: a `( )` group, or a `$( )` or backtick substitution, which keeps the command
/// it stands inside (its words so far, the word it is part of, and whether that word was inside double quotes) to
/// go on with when it closes.
enum Inside {
    Group,
    Substitution {
        backtick: bool,
        words: Vec<String>,
        word: Option<String>,
        double: bool,
    },
}

/// What stands in a word for a substitution: the command inside is a part of its own.
pub const SUBSTITUTED: &str = "$(…)";

/// A word of the shell's own that a command can follow in its part: `{ rm x; }`, `if …; then rm x; fi`.
pub const OWN_WORDS: [&str; 9] = [
    "{", "!", "if", "then", "else", "elif", "do", "while", "until",
];

/// Passes over the body of a heredoc: every line up to the one that is `end` alone, after leading tabs when the
/// heredoc was opened with `<<-`. A body with no end line, as a command cut short has, runs to the end.
fn skip_heredoc(chars: &mut std::iter::Peekable<std::str::Chars<'_>>, end: &str, tabs: bool) {
    loop {
        let mut line = String::new();
        let mut more = false;
        for c in chars.by_ref() {
            if c == '\n' {
                more = true;
                break;
            }
            line.push(c);
        }
        let body = if tabs {
            line.trim_start_matches('\t')
        } else {
            line.as_str()
        };
        if body == end || !more {
            return;
        }
    }
}

struct Reader {
    out: Vec<Part>,
    words: Vec<String>,
    word: Option<String>,
    inside: Vec<Inside>,
    double: bool,
    /// The number of each of `inside`, and how many were opened so far.
    groups: Vec<usize>,
    opened: usize,
}

impl Reader {
    fn enter(&mut self, inside: Inside) {
        self.inside.push(inside);
        self.opened += 1;
        self.groups.push(self.opened);
    }

    fn substituted(&self) -> bool {
        self.inside
            .iter()
            .any(|inside| matches!(inside, Inside::Substitution { .. }))
    }

    fn push(&mut self, c: char) {
        self.word.get_or_insert_with(String::new).push(c);
    }

    fn end_word(&mut self) {
        if let Some(done) = self.word.take() {
            self.words.push(done);
        }
    }

    fn end_part(&mut self, then: Then) {
        self.end_word();
        let substituted = self.substituted();
        if !self.words.is_empty() {
            self.out.push(Part {
                words: std::mem::take(&mut self.words),
                then,
                substituted,
                group: self.groups.last().copied().unwrap_or(0),
                within: self.groups.clone(),
            });
        } else if let Some(last) = self.out.last_mut()
            && last.then == Then::End
            && last.substituted == substituted
        {
            // An operator after a `)`: it joins the group's last command to what follows.
            last.then = then;
        }
    }

    fn open(&mut self, backtick: bool) {
        let kept = Inside::Substitution {
            backtick,
            words: std::mem::take(&mut self.words),
            word: self.word.take(),
            double: self.double,
        };
        self.enter(kept);
        self.double = false;
    }

    /// Closes the innermost group or substitution, when what closes it matches.
    fn close(&mut self) {
        self.end_part(Then::End);
        self.groups.pop();
        if let Some(Inside::Substitution {
            words,
            word,
            double,
            ..
        }) = self.inside.pop()
        {
            self.words = words;
            self.word = word;
            self.double = double;
            self.word
                .get_or_insert_with(String::new)
                .push_str(SUBSTITUTED);
        }
    }

    fn in_backticks(&self) -> bool {
        matches!(
            self.inside.last(),
            Some(Inside::Substitution { backtick: true, .. })
        )
    }
}

/// The simple commands of `command`. A command inside a substitution comes before the one it stands in; commands
/// at one level are in the order they are written.
pub fn parts(command: &str) -> Vec<Part> {
    let mut r = Reader {
        out: Vec::new(),
        words: Vec::new(),
        word: None,
        inside: Vec::new(),
        double: false,
        groups: Vec::new(),
        opened: 0,
    };
    // The heredocs opened on the line being read, each by its end word and whether `<<-` lets the end line be
    // indented. A heredoc's body is text handed to a program, not commands: it is left out whole (24 December 2026).
    let mut heredocs: Vec<(String, bool)> = Vec::new();
    let mut chars = command.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '<' if !r.double && chars.peek() == Some(&'<') => {
                chars.next();
                r.push('<');
                r.push('<');
                if chars.peek() == Some(&'<') {
                    // `<<<word` hands the word itself; no body follows.
                    chars.next();
                    r.push('<');
                    continue;
                }
                let tabs = chars.peek() == Some(&'-');
                if tabs {
                    chars.next();
                    r.push('-');
                }
                while chars.peek().is_some_and(|c| *c == ' ' || *c == '\t') {
                    chars.next();
                }
                let mut end = String::new();
                while let Some(&next) = chars.peek() {
                    if next.is_whitespace() || matches!(next, ';' | '&' | '|' | ')' | '<' | '>') {
                        break;
                    }
                    chars.next();
                    // The end word may be quoted, which only stops the body being expanded.
                    if !matches!(next, '\'' | '"' | '\\') {
                        end.push(next);
                    }
                }
                for c in end.chars() {
                    r.push(c);
                }
                if !end.is_empty() {
                    heredocs.push((end, tabs));
                }
            }
            '\\' => {
                if let Some(next) = chars.next()
                    && next != '\n'
                {
                    r.push(next);
                }
            }
            '\'' if !r.double => {
                r.word.get_or_insert_with(String::new);
                for quoted in chars.by_ref() {
                    if quoted == '\'' {
                        break;
                    }
                    r.push(quoted);
                }
            }
            '"' => {
                r.double = !r.double;
                r.word.get_or_insert_with(String::new);
            }
            '$' if chars.peek() == Some(&'(') => {
                chars.next();
                r.open(false);
            }
            '`' if r.in_backticks() && !r.double => r.close(),
            '`' => r.open(true),
            _ if r.double => r.push(c),
            ')' => r.close(),
            '(' => {
                r.end_part(Then::End);
                r.enter(Inside::Group);
            }
            '&' if chars.peek() == Some(&'&') => {
                chars.next();
                r.end_part(Then::And);
            }
            '|' if chars.peek() == Some(&'|') => {
                chars.next();
                r.end_part(Then::Or);
            }
            '|' => {
                if chars.peek() == Some(&'&') {
                    chars.next();
                }
                r.end_part(Then::Pipe);
            }
            // `2>&1` and `&>file` send output somewhere; they do not put the command in the background.
            '&' if r.word.as_deref().is_some_and(|w| w.ends_with('>'))
                || chars.peek() == Some(&'>') =>
            {
                r.push(c);
            }
            '&' => r.end_part(Then::Background),
            ';' | '\n' => {
                r.end_part(Then::Next);
                if c == '\n' {
                    for (end, tabs) in std::mem::take(&mut heredocs) {
                        skip_heredoc(&mut chars, &end, tabs);
                    }
                }
            }
            c if c.is_whitespace() => r.end_word(),
            _ => r.push(c),
        }
    }
    // Whatever was left open is read to the end.
    while !r.inside.is_empty() {
        r.close();
    }
    r.end_part(Then::End);
    // The last command written at the outermost level is followed by nothing, whatever ended the line.
    if let Some(last) = r.out.iter_mut().rev().find(|part| !part.substituted)
        && last.then == Then::Next
    {
        last.then = Then::End;
    }
    r.out
}

/// Which of `parts`, as `parts` reads them, the shell passes over whatever happens: what follows `true ||` or `false &&`
/// (backlog 1081; ADR-159, Later, 31 December 2026). `true || git push` ends without an error and pushes nothing.
///
/// Only what is plain is said: `true`, `:`, or `false` written out, and a command beside it in the same `( )` or in
/// none. Any other is taken to run, as it was before.
pub fn never_run(parts: &[Part]) -> Vec<bool> {
    let mut never = vec![false; parts.len()];
    // The last command read outside a substitution, and how the commands up to it end, when that is known.
    let (mut before, mut ends): (Option<usize>, Option<bool>) = (None, None);
    for (at, part) in parts.iter().enumerate() {
        if part.substituted {
            continue;
        }
        let joined = before
            .filter(|b| parts[*b].group == part.group)
            .map_or(Then::End, |b| parts[b].then);
        never[at] = match joined {
            Then::Or => ends == Some(true),
            Then::And => ends == Some(false),
            Then::Pipe => before.is_some_and(|b| never[b]),
            Then::End | Then::Next | Then::Background => false,
        };
        if never[at] {
            // What stands in a command that never runs never runs either: `true || echo $(git push)`.
            never[before.map_or(0, |b| b + 1)..at].fill(true);
        } else {
            let own = match part.words.first().map(String::as_str) {
                Some("true" | ":") => Some(true),
                Some("false") => Some(false),
                _ => None,
            };
            ends = match joined {
                // One of a pipe ends as the pipe does, which `set -o pipefail` changes: not known.
                Then::Pipe => None,
                // Reached only when what stands before it ended well, or did not: when that is not known, the two
                // ways past it must agree. `a && true || b` runs `b` when `a` fails; `a || true || b` never does.
                Then::And if ends != Some(true) => own.filter(|well| !well),
                Then::Or if ends != Some(false) => own.filter(|well| *well),
                _ => own,
            };
        }
        before = Some(at);
    }
    never
}

#[cfg(test)]
#[path = "shell_never_run_tests.rs"]
mod never_run_tests;

#[cfg(test)]
#[path = "shell_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "shell_edges_tests.rs"]
mod edges_tests;
