//! The order Maven, NuGet, and pub each put versions in, where it is not semantic versioning's (backlog 0892; ADR-189).
//!
//! Getting one wrong is quiet: a vulnerable version read as later than the fix is a package nothing is said about. So each
//! follows its own package manager's rules, and was held to every version OSV lists as affected.

use std::cmp::Ordering;

/// Longer than any real version; one longer than this is not ordered.
const LONGEST: usize = 200;

/// Digits as a number of any length: a date with a time in it is longer than a `u64` holds.
fn by_number(a: &str, b: &str) -> Ordering {
    let (a, b) = (a.trim_start_matches('0'), b.trim_start_matches('0'));
    a.len().cmp(&b.len()).then_with(|| a.cmp(b))
}

fn is_number(s: &str) -> bool {
    !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit())
}

/// One part of a Maven version. `dot` is whether a dot stands before a number; before a word it makes no difference.
#[derive(Debug, Clone, PartialEq, Eq)]
struct MavenPart {
    dot: bool,
    text: String,
}

/// Where Maven's words for a release that is not yet out, is out, or has been patched stand; every other word is after them.
fn maven_word(word: &str) -> usize {
    match word {
        "alpha" => 0,
        "beta" => 1,
        "milestone" => 2,
        "rc" | "cr" => 3,
        "snapshot" => 4,
        "" | "final" | "ga" | "release" => 5,
        "sp" => 6,
        _ => 7,
    }
}

impl MavenPart {
    fn number(&self) -> bool {
        is_number(&self.text)
    }

    /// Whether the part says nothing: `1.0.0`, `1-ga`, and `1` are one version.
    fn says_nothing(&self) -> bool {
        if self.number() {
            self.text.bytes().all(|b| b == b'0')
        } else {
            maven_word(&self.text) == 5
        }
    }

    /// What the shorter of two versions is read as having where the other has this part.
    fn absent(&self) -> MavenPart {
        MavenPart {
            dot: self.dot,
            text: if self.dot { "0" } else { "" }.to_owned(),
        }
    }

    fn cmp(&self, other: &MavenPart) -> Ordering {
        // A word, then a number after a hyphen, then a number after a dot.
        let kind = |p: &MavenPart| match (p.number(), p.dot) {
            (false, _) => 0,
            (true, false) => 1,
            (true, true) => 2,
        };
        kind(self).cmp(&kind(other)).then_with(|| {
            if self.number() {
                by_number(&self.text, &other.text)
            } else {
                let (a, b) = (maven_word(&self.text), maven_word(&other.text));
                a.cmp(&b).then_with(|| match a {
                    7 => self.text.cmp(&other.text),
                    _ => Ordering::Equal,
                })
            }
        })
    }
}

/// The parts of a Maven version, as its POM reference says ("Version Order Specification"): cut at dots, at hyphens, and
/// where digits meet letters, which counts as a hyphen, with what says nothing taken off the end and from before each hyphen.
fn maven_parts(version: &str) -> Option<Vec<MavenPart>> {
    let version = version.trim().to_ascii_lowercase();
    if version.is_empty()
        || version.len() > LONGEST
        || version.contains(|c: char| c.is_whitespace() || "${}[](),".contains(c))
    {
        return None;
    }
    let mut parts: Vec<MavenPart> = Vec::new();
    let (mut text, mut dot) = (String::new(), false);
    let end = |parts: &mut Vec<MavenPart>, text: &mut String, dot: bool, digit_next: bool| {
        let text = std::mem::take(text);
        // `a1`, `b1`, and `m1` are short for the words; `a` by itself is a word of its own.
        let text = match (text.as_str(), digit_next) {
            ("", _) => "0".to_owned(),
            ("a", true) => "alpha".to_owned(),
            ("b", true) => "beta".to_owned(),
            ("m", true) => "milestone".to_owned(),
            _ => text,
        };
        let dot = dot && is_number(&text);
        parts.push(MavenPart { dot, text });
    };
    for c in version.chars() {
        if c == '.' || c == '-' {
            end(&mut parts, &mut text, dot, false);
            dot = c == '.';
        } else {
            let turns = text
                .chars()
                .last()
                .is_some_and(|l| l.is_ascii_digit() != c.is_ascii_digit());
            if turns {
                end(&mut parts, &mut text, dot, c.is_ascii_digit());
                dot = false;
            }
            text.push(c);
        }
    }
    end(&mut parts, &mut text, dot, false);
    for i in (1..parts.len()).rev() {
        if parts[i].says_nothing() && parts.get(i + 1).is_none_or(|next| !next.dot) {
            parts.remove(i);
        }
    }
    Some(parts)
}

/// Two versions as Maven orders them, which is how OSV's Java ranges are written, Gradle's packages included.
pub(super) fn maven(a: &str, b: &str) -> Option<Ordering> {
    let (a, b) = (maven_parts(a)?, maven_parts(b)?);
    for i in 0..a.len().max(b.len()) {
        let order = match (a.get(i), b.get(i)) {
            (Some(x), Some(y)) => x.cmp(y),
            (Some(x), None) => x.cmp(&x.absent()),
            (None, Some(y)) => y.absent().cmp(y),
            (None, None) => Ordering::Equal,
        };
        if order != Ordering::Equal {
            return Some(order);
        }
    }
    Some(Ordering::Equal)
}

/// A version's numbers, what is after its first `-`, and what is after its `+`.
fn cut(version: &str) -> Option<(Vec<&str>, Option<&str>, Option<&str>)> {
    let version = version.trim();
    if version.len() > LONGEST {
        return None;
    }
    let (rest, build) = match version.split_once('+') {
        Some((rest, build)) => (rest, Some(build)),
        None => (version, None),
    };
    let (core, before) = match rest.split_once('-') {
        Some((core, before)) => (core, Some(before)),
        None => (rest, None),
    };
    let numbers: Vec<&str> = core.split('.').collect();
    (numbers.iter().all(|n| is_number(n)) && before != Some("") && build != Some(""))
        .then_some((numbers, before, build))
}

/// Parts between dots, a number before a word, and fewer parts before more.
fn by_dots(a: &str, b: &str) -> Ordering {
    let (mut a, mut b) = (a.split('.'), b.split('.'));
    loop {
        let order = match (a.next(), b.next()) {
            (None, None) => return Ordering::Equal,
            (None, Some(_)) => Ordering::Less,
            (Some(_), None) => Ordering::Greater,
            (Some(x), Some(y)) => match (is_number(x), is_number(y)) {
                (true, true) => by_number(x, y),
                (true, false) => Ordering::Less,
                (false, true) => Ordering::Greater,
                (false, false) => x.cmp(y),
            },
        };
        if order != Ordering::Equal {
            return order;
        }
    }
}

fn by_numbers(a: &[&str], b: &[&str]) -> Ordering {
    (0..a.len().max(b.len()))
        .map(|i| by_number(a.get(i).unwrap_or(&"0"), b.get(i).unwrap_or(&"0")))
        .find(|o| *o != Ordering::Equal)
        .unwrap_or(Ordering::Equal)
}

/// A version still to come is before the one it leads to.
fn by_before(a: Option<&str>, b: Option<&str>) -> Ordering {
    match (a, b) {
        (None, None) => Ordering::Equal,
        (Some(_), None) => Ordering::Less,
        (None, Some(_)) => Ordering::Greater,
        (Some(a), Some(b)) => by_dots(a, b),
    }
}

/// Two versions as NuGet orders them: up to four numbers, letters read without regard to case, and nothing after a `+` counted.
pub(super) fn nuget(a: &str, b: &str) -> Option<Ordering> {
    let (a, b) = (a.to_ascii_lowercase(), b.to_ascii_lowercase());
    let ((x, xb, _), (y, yb, _)) = (cut(&a)?, cut(&b)?);
    (x.len() <= 4 && y.len() <= 4).then(|| by_numbers(&x, &y).then_with(|| by_before(xb, yb)))
}

/// Two versions as Dart's pub orders them: semantic versioning, and then what is after a `+`, which it counts where others
/// do not (`0.5.14+1` is a later release than `0.5.14`).
pub(super) fn dart(a: &str, b: &str) -> Option<Ordering> {
    let ((x, xb, xn), (y, yb, yn)) = (cut(a)?, cut(b)?);
    (x.len() == 3 && y.len() == 3).then(|| {
        by_numbers(&x, &y)
            .then_with(|| by_before(xb, yb))
            .then_with(|| match (xn, yn) {
                (Some(x), Some(y)) => by_dots(x, y),
                (x, y) => x.is_some().cmp(&y.is_some()),
            })
    })
}

#[cfg(test)]
#[path = "order_tests.rs"]
mod tests;
