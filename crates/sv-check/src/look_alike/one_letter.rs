//! Whether two package names are one letter apart, and which differences of one letter are left alone.

/// What makes one name of the other.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Differs {
    Changed,
    Added,
    LeftOut,
    Swapped,
}

impl Differs {
    /// Said after the well-known name: "`lodash` with two letters swapped".
    pub(super) fn said(self) -> &'static str {
        match self {
            Differs::Changed => "with one character changed",
            Differs::Added => "with one character added",
            Differs::LeftOut => "with one character left out",
            Differs::Swapped => "with two characters swapped",
        }
    }
}

/// `name` itself, and `name` with each character left out. Two names one letter apart share at least one.
pub(super) fn keys(name: &str) -> Vec<String> {
    // The longest name either registry takes is 214 characters, and a longer one is near no real name.
    if !name.is_ascii() || name.len() > 215 {
        return Vec::new();
    }
    let mut out: Vec<String> = (0..name.len())
        .map(|i| format!("{}{}", &name[..i], &name[i + 1..]))
        .collect();
    out.push(name.to_owned());
    out.sort();
    out.dedup();
    out
}

/// What `name` changes of `known`, when that is one letter; `None` when it is more, nothing, or a difference that is
/// left alone: a number, which is how a package names another version of itself (`mongodb3`), or punctuation.
pub(super) fn differs(name: &str, known: &str) -> Option<Differs> {
    let (a, b) = (name.as_bytes(), known.as_bytes());
    let same_before = a.iter().zip(b).take_while(|(x, y)| x == y).count();
    let (rest_a, rest_b) = (&a[same_before..], &b[same_before..]);
    let (kind, letters): (Differs, Vec<u8>) = match (rest_a, rest_b) {
        ([x, after_a @ ..], [y, after_b @ ..]) if after_a == after_b => {
            (Differs::Changed, vec![*x, *y])
        }
        ([x, y, after_a @ ..], [p, q, after_b @ ..]) if x == q && y == p && after_a == after_b => {
            (Differs::Swapped, vec![*x, *y])
        }
        ([x, after_a @ ..], after_b) if after_a == after_b => (Differs::Added, vec![*x]),
        (after_a, [y, after_b @ ..]) if after_a == after_b => (Differs::LeftOut, vec![*y]),
        _ => return None,
    };
    if letters.iter().all(u8::is_ascii_digit) {
        return None;
    }
    // npm takes no new name that only punctuation tells from another, but it does not hold a scope to that:
    // `@angular_devkit` beside `@angular-devkit` can be two owners.
    let scoped = name.starts_with('@') && known.starts_with('@');
    if !scoped
        && letters
            .iter()
            .all(|c| matches!(c, b'-' | b'_' | b'.' | b'/' | b'@'))
    {
        return None;
    }
    Some(kind)
}
