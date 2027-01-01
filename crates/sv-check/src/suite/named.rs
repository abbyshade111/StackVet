//! Which case in a test runner's report is a given test in the code (backlog 1100).
//!
//! A requirement is credited to a test the report says passed, so a name read wrongly costs an honest test its credit, or
//! gives one that never ran the credit of another. The names here are the ones nine runners really wrote on 1 January
//! 2027: pytest, jest, Vitest, `node --test`, Go, RSpec, Rails, PHPUnit, and Maven's Surefire.

use crate::junit::TestCase;
use regex::Regex;
use std::collections::BTreeSet;
use std::sync::{Arc, OnceLock};

/// What a runner may call a test.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Name {
    /// `def test_x(`, `func TestX(`: the name of a function.
    Function(String),
    /// `it('…')`, `test "…" do`: words. With a part filled in at run time (`each %i`), only what stands before it.
    Title { text: String, whole: bool },
    /// `class TestX`: every test in it.
    Class(String),
}

/// How many lines above one are looked at for the test it stands in.
const LINES_ABOVE: usize = 2_000;

/// The test that line `at` belongs to, by every name it may have: the line's own; for a comment or an attribute, the
/// test right under it; and for a line inside a test, that test. Nothing, when no test could be read.
pub(super) fn of_line(lines: &[&str], at: usize) -> Vec<Name> {
    let line = lines[at];
    if !is_comment(line) {
        let own = on_line(line);
        if !own.is_empty() {
            return with_shown_name(own, lines, at);
        }
    }
    if is_comment(line) || is_attribute(line) {
        for (under, line) in lines.iter().enumerate().skip(at + 1) {
            if is_comment(line) {
                continue;
            }
            let names = on_line(line);
            if !names.is_empty() {
                return with_shown_name(names, lines, under);
            }
            if !is_attribute(line) {
                break;
            }
        }
    }
    // The nearest line above that is further out, and then the next one further out than that.
    let indent = |line: &str| line.len() - line.trim_start().len();
    let mut depth = indent(line);
    for above in (at.saturating_sub(LINES_ABOVE)..at).rev() {
        if depth == 0 {
            break;
        }
        let line = lines[above];
        if line.trim().is_empty() || is_comment(line) || indent(line) >= depth {
            continue;
        }
        depth = indent(line);
        let names = on_line(line);
        if !names.is_empty() {
            return with_shown_name(names, lines, above);
        }
    }
    Vec::new()
}

fn is_comment(line: &str) -> bool {
    let text = line.trim_start();
    (text.starts_with('#') && !text.starts_with("#["))
        || ["//", "*", "/*", "--"].iter().any(|c| text.starts_with(c))
}

/// `@Test`, `[Fact]`, `#[test]`: a line that says something of the test under it.
fn is_attribute(line: &str) -> bool {
    let text = line.trim_start();
    ["@", "[", "#["].iter().any(|c| text.starts_with(c))
}

/// The name given beside the test for people to read, which Gradle reports in place of the method's and Maven does not.
fn with_shown_name(mut names: Vec<Name>, lines: &[&str], at: usize) -> Vec<Name> {
    static SHOWN: OnceLock<Regex> = OnceLock::new();
    let shown = SHOWN.get_or_init(|| {
        Regex::new(r#"DisplayName\s*[(=]\s*"((?:\\.|[^"\\])+)""#).expect("static pattern")
    });
    let above = lines[..at]
        .iter()
        .rev()
        .take_while(|line| is_comment(line) || is_attribute(line))
        .filter(|line| is_attribute(line));
    for line in std::iter::once(&lines[at]).chain(above) {
        if let Some(found) = shown.captures(line) {
            names.push(Name::Title {
                text: unescaped(&found[1]),
                whole: true,
            });
        }
    }
    names
}

/// The name of the test a line declares, read off that line alone.
pub(super) fn on_line(line: &str) -> Vec<Name> {
    static TITLE: OnceLock<Regex> = OnceLock::new();
    static FUNCTION: OnceLock<Regex> = OnceLock::new();
    static CLASS: OnceLock<Regex> = OnceLock::new();
    /// What may stand before a declaration: an attribute on the same line, or a word such as `public`.
    const BEFORE: &str = r"^(?:(?:@[\w.]+(?:\([^)]*\))?|#?\[[^\]]*\]|pub(?:\([^)]*\))?|public|private|protected|internal|static|async|final|override|open|abstract|sealed|virtual|synchronized|suspend|unsafe|default|export)\s+)*";
    let line = line.trim();
    let title = TITLE.get_or_init(|| {
        Regex::new(
            r#"^(?:(?:await|return|export)\s+)?(?:\w+\.)?(?:[xf]?(?:it|test|describe|context|specify)|subtest|scenario|feature|suite|Run)\b(?:\.\w+)*(?:\.(?:each|for)\((?:[^()]|\([^()]*\))*\))?\s*\(?\s*(?:'((?:\\.|[^'\\])+)'|"((?:\\.|[^"\\])+)"|`((?:\\.|[^`\\])+)`)"#,
        )
        .expect("static pattern")
    });
    if let Some(found) = title.captures(line) {
        let written = found.iter().skip(1).flatten().next();
        return written
            .and_then(|w| a_title(w.as_str()))
            .into_iter()
            .collect();
    }
    let function = FUNCTION.get_or_init(|| {
        Regex::new(&format!(
            r"{BEFORE}(?:def|func|function|fn|fun|sub|void|Task|ValueTask)\s+(?:\([^)]*\)\s*)?(?:self\.)?(?:([A-Za-z_]\w*)|`([^`]+)`)"
        ))
        .expect("static pattern")
    });
    if let Some(found) = function.captures(line) {
        return if let Some(name) = found.get(1) {
            vec![Name::Function(name.as_str().to_owned())]
        } else {
            found
                .get(2)
                .and_then(|w| a_title(w.as_str()))
                .into_iter()
                .collect()
        };
    }
    let class = CLASS.get_or_init(|| {
        Regex::new(&format!(r"{BEFORE}class\s+([A-Za-z_]\w*)")).expect("static pattern")
    });
    class
        .captures(line)
        .map(|found| Name::Class(found[1].to_owned()))
        .into_iter()
        .collect()
}

fn unescaped(text: &str) -> String {
    let mut out = String::new();
    let mut chars = text.chars();
    while let Some(c) = chars.next() {
        out.extend(if c == '\\' { chars.next() } else { Some(c) });
    }
    out
}

/// A title as written, up to the first part filled in at run time. What is left before one is a name only when it holds a
/// requirement's id and ends where a word does: `handles ` would be any test that begins so.
fn a_title(written: &str) -> Option<Name> {
    static FILLED: OnceLock<Regex> = OnceLock::new();
    let filled = FILLED
        .get_or_init(|| Regex::new(r"%[sdifjop#$]|\$\{|#\{|\$[A-Za-z]").expect("static pattern"));
    let text = match filled.find(written) {
        None => unescaped(written),
        Some(part) => {
            let before = unescaped(&written[..part.start()]);
            let ends = before.chars().last().is_some_and(|c| !c.is_alphanumeric());
            if !ends || super::requirement_ids_in(&before).is_empty() {
                return None;
            }
            return Some(Name::Title {
                text: before.trim_start().to_owned(),
                whole: false,
            });
        }
    };
    let text = text.trim().to_owned();
    (!text.is_empty()).then_some(Name::Title { text, whole: true })
}

/// How a test in the code came out, by the runner's report.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fared {
    Passed,
    /// A case that could be it was skipped or failed.
    DidNotPass,
    /// No case in the report has a name that could be it.
    NotNamed,
}

/// What finds one test of the code in a runner's report.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct InTheReport {
    /// Every name a runner may give it. Empty when none could be read, and then nothing is it.
    pub names: Vec<Name>,
    /// Its file's name, up to the first dot.
    pub stem: String,
    /// The same of every test file in the app, this one among them.
    pub stems: Arc<BTreeSet<String>>,
}

/// A file's name up to its first dot, which is how runners write it among a case's class: `tests.test_main` for
/// `tests/test_main.py`, and `a_spec`, `SearchTest`, and `a.test.js`.
pub(super) fn stem(relative: &str) -> &str {
    let file = relative.rsplit(['/', '\\']).next().unwrap_or(relative);
    file.split('.').next().unwrap_or(file)
}

impl InTheReport {
    /// At least one case is the test, and every case that could be it passed. One that could be and did not is enough, so
    /// a wider match can only ever take credit away: two tests named alike in different classes, one failing, credit
    /// neither.
    pub fn fared(&self, cases: &[TestCase]) -> Fared {
        let mut named = false;
        for case in cases {
            if self.names.iter().any(|name| is(name, case)) && !self.in_another_file(case) {
                if !case.passed {
                    return Fared::DidNotPass;
                }
                named = true;
            }
        }
        if named {
            Fared::Passed
        } else {
            Fared::NotNamed
        }
    }

    /// The report says the case is from another of the app's test files: a test that never ran has the name of one that
    /// did. Go, TAP, and jest's own JSON name no file, and `node --test` gives every case the class `test`.
    fn in_another_file(&self, case: &TestCase) -> bool {
        let parts = || case.classname.split(['.', '/', '\\', '$', ':']);
        case.classname != "test"
            && !parts().any(|part| part == self.stem)
            && parts().any(|part| self.stems.contains(part))
    }
}

/// Whether a case the runner reported is, or is part of, the test with this name.
///
/// Runners report a test by more than its own name. pytest adds a parameter (`test_x[a]`), Go a subtest (`TestX/empty`),
/// Surefire a parameter's type (`x(String)[1]`), and PHPUnit ` with data set "one"`. jest, Mocha, and RSpec put the titles
/// around a test first, with a space, and Vitest with ` > `. Rails writes a title as `test_` and the title with underscores.
fn is(name: &Name, case: &TestCase) -> bool {
    // Where `text` stands in the case's name, with what is before it and after it.
    let stands = |text: &str, fits: &dyn Fn(&str, &str) -> bool| {
        case.name
            .match_indices(text)
            .any(|(at, _)| fits(&case.name[..at], &case.name[at + text.len()..]))
    };
    match name {
        Name::Function(name) => stands(name, &|before, after| {
            (before.is_empty() || before.ends_with(['/', ':', '.', '#']))
                && (after.is_empty()
                    || after.starts_with(['[', '/', '('])
                    || after.starts_with(" with data set "))
        }),
        Name::Title { text, whole } => {
            stands(text, &|before, after| {
                (before.is_empty() || before.ends_with(' '))
                    && (!whole || after.is_empty() || after.starts_with([' ', '(']))
            }) || stands(&text.replace(char::is_whitespace, "_"), &|before, after| {
                (before == "test_" || before.ends_with('/'))
                    && (!whole || after.is_empty() || after.starts_with('/'))
            })
        }
        Name::Class(name) => {
            case.classname.rsplit(['.', '/', '\\', '$', ':']).next() == Some(name.as_str())
        }
    }
}

#[cfg(test)]
#[path = "named_tests.rs"]
mod tests;
