//! A Helm chart's templates, read before Helm fills them in (backlog 0905).
//!
//! A template is not a manifest yet: what it says depends on the chart's values, on conditions, and on helpers in other
//! files, and only Helm works those out. What a template writes out in full is there whatever the values are, so that
//! much is read, and [`crate::built`] sees that nothing else is judged. [`fill`] makes the text the YAML reader is
//! given, line for line:
//!
//! - an action within a line (`image: {{ .Values.image }}`) becomes a mark that no manifest holds, the same mark for
//!   the same action, and [`Filled::restore`] puts the action back in what a person reads;
//! - an action alone on its line (`{{- toYaml .Values.resources | nindent 12 }}`) is taken out, and where it stood is
//!   kept, since it can add settings there;
//! - what stands in a condition or a loop is taken out the same way: it is written only when something says so. One
//!   that opens before the object's `kind:` is about whether the object is there at all, and what it holds is read.

use std::collections::BTreeMap;

/// Around the number of an action, in a value the YAML reader is given. From Unicode's private use area, so that no
/// character of a real manifest is taken for one.
const OPEN: char = '\u{E000}';
const CLOSE: char = '\u{E001}';

/// A place where Helm can add settings: a line, and how far in what it adds is written.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Gap {
    pub line: usize,
    pub indent: usize,
}

/// A template's text with its actions taken out.
#[derive(Debug, Clone, Default)]
pub struct Filled {
    pub text: String,
    /// Each action marked in the text, by its number.
    actions: Vec<String>,
    pub gaps: Vec<Gap>,
}

/// Whether a text holds a mark this module made.
pub fn marked(text: &str) -> bool {
    text.contains(OPEN)
}

impl Filled {
    /// The text with each mark put back to the action it stands for.
    pub fn restore(&self, text: &str) -> String {
        let mut out = String::new();
        let mut rest = text;
        while let Some((before, after)) = rest.split_once(OPEN) {
            out.push_str(before);
            let (number, after) = after.split_once(CLOSE).unwrap_or((after, ""));
            if let Some(action) = number
                .parse::<usize>()
                .ok()
                .and_then(|n| self.actions.get(n))
            {
                out.push_str(action);
            }
            rest = after;
        }
        out + rest
    }
}

enum Piece<'a> {
    Text(&'a str),
    /// An action as written, braces included.
    Action(&'a str),
}

/// The words of an action, without its braces and the dashes that trim the space around it.
fn words(action: &str) -> &str {
    let inner = action.strip_prefix("{{").unwrap_or(action);
    let inner = inner.strip_suffix("}}").unwrap_or(inner);
    let inner = inner.strip_prefix('-').unwrap_or(inner);
    inner.strip_suffix('-').unwrap_or(inner).trim()
}

/// How far into `text`, which starts with `{{`, its action ends. A brace in a quoted text or a comment ends nothing.
fn action_end(text: &str) -> Option<usize> {
    let bytes = text.as_bytes();
    let mut at = 2;
    while let Some(byte) = bytes.get(at) {
        match byte {
            b'}' if bytes.get(at + 1) == Some(&b'}') => return Some(at + 2),
            b'/' if bytes.get(at + 1) == Some(&b'*') => {
                at += 2 + text.get(at + 2..)?.find("*/")? + 2;
            }
            quote @ (b'"' | b'`' | b'\'') => {
                at += 1;
                while bytes.get(at)? != quote {
                    at += if bytes.get(at) == Some(&b'\\') && *quote != b'`' {
                        2
                    } else {
                        1
                    };
                }
                at += 1;
            }
            _ => at += 1,
        }
    }
    None
}

fn pieces(text: &str) -> Result<Vec<Piece<'_>>, String> {
    let mut out = Vec::new();
    let mut rest = text;
    while let Some((before, from)) = rest.find("{{").and_then(|at| rest.split_at_checked(at)) {
        out.push(Piece::Text(before));
        let (action, after) = action_end(from)
            .and_then(|end| from.split_at_checked(end))
            .ok_or("it is a Helm template with a `{{` that nothing closes")?;
        out.push(Piece::Action(action));
        rest = after;
    }
    out.push(Piece::Text(rest));
    Ok(out)
}

/// For each piece, whether it is an action on a line that holds nothing but actions.
fn alone(pieces: &[Piece]) -> Vec<bool> {
    let mut out = vec![false; pieces.len()];
    let (mut on_line, mut nothing_else) = (Vec::new(), true);
    let mut close = |on_line: &mut Vec<usize>, nothing_else: bool| {
        for at in on_line.drain(..) {
            if let Some(one) = out.get_mut(at) {
                *one = nothing_else;
            }
        }
    };
    for (at, piece) in pieces.iter().enumerate() {
        match piece {
            Piece::Action(_) => on_line.push(at),
            Piece::Text(text) => match (text.split_once('\n'), text.rsplit_once('\n')) {
                (Some((before, _)), Some((_, after))) => {
                    close(&mut on_line, nothing_else && before.trim().is_empty());
                    nothing_else = after.trim().is_empty();
                }
                _ => nothing_else &= text.trim().is_empty(),
            },
        }
    }
    close(&mut on_line, nothing_else);
    out
}

/// How far in an action writes what it adds: `nindent 12` says so, and otherwise it is where the action stands.
fn indent_of(action: &str, stands: usize) -> usize {
    let mut words = action.split(|c: char| c.is_whitespace() || c == '|' || c == '}');
    words
        .by_ref()
        .find(|w| matches!(*w, "nindent" | "indent"))
        .and_then(|_| words.next())
        .and_then(|n| n.parse().ok())
        .unwrap_or(stands)
}

/// What the text so far says of the object being read.
#[derive(Default)]
struct Object {
    /// Its `kind:` has been read, so what follows is its settings.
    kind_seen: bool,
}

impl Object {
    fn read(&mut self, text: &str, first: bool) {
        for (at, line) in text.split('\n').enumerate() {
            // The first piece of a line may stand after an action, and so not at the line's start.
            if at == 0 && !first {
                continue;
            }
            if line.starts_with("---") {
                self.kind_seen = false;
            } else if line.starts_with("kind:") {
                self.kind_seen = true;
            }
        }
    }
}

/// Something taken out: a condition, a loop, or a helper's text, from its first action on.
struct Taken {
    first_line: usize,
    /// Where its first action stands in its line.
    stands: usize,
    alone: bool,
    /// How far in the first line of what it holds is written.
    holds: Option<usize>,
    written: String,
}

/// The template's text with its actions taken out, or why it could not be made sense of.
pub fn fill(text: &str) -> Result<Filled, String> {
    if text.contains([OPEN, CLOSE]) {
        return Err("it holds characters from Unicode's private use area".to_owned());
    }
    let pieces = pieces(text)?;
    let mut filled = Filled::default();
    let mut numbers: BTreeMap<&str, usize> = BTreeMap::new();
    let mut object = Object::default();
    // Whether what each open block holds is read.
    let mut blocks: Vec<bool> = Vec::new();
    let mut taken: Option<Taken> = None;
    let mut line = 1;
    // How far into the line the last piece ended, in the template's own text.
    let mut column = 0;
    for ((at, piece), alone) in pieces.iter().enumerate().zip(alone(&pieces)) {
        let (Piece::Text(written) | Piece::Action(written)) = piece;
        let breaks = written.matches('\n').count();
        let stands = column;
        column = match written.rsplit_once('\n') {
            Some((_, last)) => last.chars().count(),
            None => column + written.chars().count(),
        };
        if let Some(taken) = &mut taken {
            taken.written.push_str(written);
        }
        let action = match piece {
            Piece::Text(text) => {
                match &mut taken {
                    Some(taken) => {
                        taken.holds = taken.holds.or_else(|| {
                            text.split('\n')
                                .skip(1)
                                .find(|l| !l.trim().is_empty())
                                .map(|l| l.len() - l.trim_start().len())
                        });
                        filled.text.push_str(&"\n".repeat(breaks));
                    }
                    None => {
                        object.read(text, at == 0);
                        filled.text.push_str(text);
                    }
                }
                line += breaks;
                continue;
            }
            Piece::Action(action) => words(action),
        };
        let opens = matches!(
            action.split_whitespace().next(),
            Some("if" | "with" | "range" | "define" | "block")
        );
        let mut begins = false;
        let mut ends = false;
        match action.split_whitespace().next() {
            Some("end") => {
                let read = blocks
                    .pop()
                    .ok_or("it is a Helm template with an `end` that closes nothing")?;
                ends = !read && blocks.last() != Some(&false);
            }
            Some("else") => {
                let last = blocks
                    .last_mut()
                    .ok_or("it is a Helm template with an `else` outside a condition")?;
                begins = *last;
                *last = false;
            }
            _ if opens => {
                let read = taken.is_none() && !object.kind_seen && !action.starts_with("define");
                begins = !read && taken.is_none();
                blocks.push(read);
            }
            _ => {}
        }
        let plain = !opens && !ends && !begins && !matches!(action.split(' ').next(), Some("end"));
        if begins {
            taken = Some(Taken {
                first_line: line,
                stands,
                alone,
                holds: None,
                written: (*written).to_owned(),
            });
        }
        // What an action writes when it is one that writes something.
        let mut writes = |filled: &mut Filled, whole: &str, alone: bool, gap: Gap| {
            if alone {
                filled.gaps.push(gap);
                return;
            }
            // `toYaml` and an indented helper write settings, and not one value.
            if ["toYaml", "indent"].iter().any(|w| whole.contains(w)) {
                filled.gaps.push(gap);
            }
            let next = filled.actions.len();
            let number = match numbers.get(whole) {
                Some(number) => *number,
                None => {
                    filled.actions.push(whole.to_owned());
                    if let Piece::Action(own) = piece
                        && *own == whole
                    {
                        numbers.insert(own, next);
                    }
                    next
                }
            };
            filled.text.push_str(&format!("{OPEN}{number}{CLOSE}"));
        };
        if ends && let Some(done) = taken.take() {
            if done.first_line == line {
                let gap = Gap {
                    line,
                    indent: done.stands,
                };
                writes(&mut filled, &done.written, done.alone && alone, gap);
            } else {
                let indent = done.holds.unwrap_or(done.stands);
                let lines = done.first_line..=line;
                filled.gaps.extend(lines.map(|line| Gap { line, indent }));
            }
        } else if plain && taken.is_none() {
            let silent = action.is_empty()
                || action.starts_with("/*")
                || (action.starts_with('$')
                    && action
                        .split_whitespace()
                        .nth(1)
                        .is_some_and(|w| w == ":=" || w == "="));
            if !silent {
                let gap = Gap {
                    line,
                    indent: indent_of(action, stands),
                };
                writes(&mut filled, written, alone, gap);
            }
        }
        filled.text.push_str(&"\n".repeat(breaks));
        line += breaks;
    }
    if !blocks.is_empty() {
        return Err(
            "it is a Helm template with a condition or a loop that nothing ends".to_owned(),
        );
    }
    Ok(filled)
}

fn indent(text: &str) -> usize {
    text.len() - text.trim_start().len()
}

/// How far in the dash of the container that starts at `line` is, and the first line past it: the next that is no
/// deeper than the dash. `None` when the line starts no item of a list.
fn container(lines: &[&str], line: usize) -> Option<(usize, usize)> {
    let first = lines.get(line.checked_sub(1)?)?;
    if !first.trim_start().starts_with("- ") {
        return None;
    }
    let dash = indent(first);
    let end = lines
        .iter()
        .enumerate()
        .skip(line)
        .find(|(_, l)| !l.trim().is_empty() && indent(l) <= dash)
        .map_or(lines.len() + 1, |(at, _)| at + 1);
    Some((dash, end))
}

/// The settings under which what Helm adds could change how a container is confined.
const CONFINES: [&str; 6] = [
    "securityContext",
    "capabilities",
    "drop",
    "seccompProfile",
    "appArmorProfile",
    "seLinuxOptions",
];

impl Filled {
    /// Whether line `at` is among those of the container that starts at `line`.
    pub fn holds(&self, line: usize, at: usize) -> bool {
        let lines: Vec<&str> = self.text.split('\n').collect();
        container(&lines, line).is_some_and(|(_, end)| (line..end).contains(&at))
    }

    /// Whether Helm can add to how the container that starts at `line` is confined. What it adds under another setting
    /// (`resources:`, `env:`) leaves that alone. Where the container's lines cannot be told, it can.
    pub fn may_confine(&self, line: usize) -> bool {
        let lines: Vec<&str> = self.text.split('\n').collect();
        let Some((dash, end)) = container(&lines, line) else {
            return true;
        };
        self.gaps
            .iter()
            .filter(|gap| (line..end).contains(&gap.line) && gap.indent > dash)
            .any(|gap| {
                let above = lines
                    .get(line.saturating_sub(1)..gap.line.min(lines.len()))
                    .unwrap_or_default()
                    .iter()
                    .enumerate()
                    .rev()
                    .find(|(_, l)| !l.trim().is_empty() && indent(l) < gap.indent);
                match above {
                    Some((at, setting)) if at > 0 => {
                        let name = setting.trim().trim_start_matches("- ");
                        !name.ends_with(':') || CONFINES.contains(&name.trim_end_matches(':'))
                    }
                    _ => true,
                }
            })
    }
}
