//! What an AI coding tool is told, built so that the app's own text cannot be left outside the fence (backlog 0924;
//! ADR-197).
//!
//! `fence.rs` puts tags around the app's text. This is what makes forgetting it impossible to compile. An answer is a
//! list of pieces, and a piece is one of four things: words written in this program, a number, text that goes through
//! the fence (`App`), or text that goes out bare only if it is what it is said to be (`Shipped`, `Known`,
//! `Fingerprint`). A string made while the program runs is none of them, wherever it came from. Pieces already put
//! together are one too: `Words` for a part of this answer, and `Said` for a sentence kept until there is an answer.
//!
//! Words written in the program, a number, and the app's text through the fence:
//!
//! ```
//! let file = std::env::args().next().unwrap_or_default();
//! let answer = sv_frameworks::told::told(|out| {
//!     out.say(&[&"- ", &sv_frameworks::told::App(&file), &" line ", &7usize]);
//! });
//! assert!(answer.text().ends_with("> line 7"));
//! ```
//!
//! The same with the fence forgotten, as text borrowed from a string:
//!
//! ```compile_fail
//! let file = std::env::args().next().unwrap_or_default();
//! let answer = sv_frameworks::told::told(|out| {
//!     out.say(&[&"- ", &file.as_str(), &" line ", &7usize]);
//! });
//! assert!(answer.text().ends_with(" line 7"));
//! ```
//!
//! As the string itself:
//!
//! ```compile_fail
//! let file = std::env::args().next().unwrap_or_default();
//! let answer = sv_frameworks::told::told(|out| {
//!     out.say(&[&"- ", &file, &" line ", &7usize]);
//! });
//! assert!(answer.text().ends_with(" line 7"));
//! ```
//!
//! And as a sentence made around it:
//!
//! ```compile_fail
//! let file = std::env::args().next().unwrap_or_default();
//! let answer = sv_frameworks::told::told(|out| {
//!     out.say(&[&"- ", &format!("{file} line "), &7usize]);
//! });
//! assert!(answer.text().ends_with(" line 7"));
//! ```
//!
//! An answer cannot be made from a string either, only by `told`:
//!
//! ```compile_fail
//! let file = std::env::args().next().unwrap_or_default();
//! let answer = sv_frameworks::told::Told(file);
//! ```

use crate::fence::{Fence, fenced};

/// One whole answer, every piece of it ours, a number, or fenced. Only `told` makes one.
#[derive(Debug)]
pub struct Told(String);

impl Told {
    pub fn text(&self) -> &str {
        &self.0
    }
}

/// For a terminal or a file whose reader is an AI coding tool: the answer as it is, tags and all.
impl std::fmt::Display for Told {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

/// An answer, or a part of one, while it is being built.
#[derive(Clone)]
pub struct Words<'f> {
    fence: &'f Fence,
    text: String,
}

impl<'f> Words<'f> {
    /// The start of a part of the answer `fence` is for.
    pub fn new(fence: &'f Fence) -> Words<'f> {
        Words {
            fence,
            text: String::new(),
        }
    }

    /// A part of the answer `fence` is for, from `pieces`.
    pub fn of(fence: &'f Fence, pieces: &[&dyn Piece]) -> Words<'f> {
        let mut words = Words::new(fence);
        words.say(pieces);
        words
    }

    /// The fence of the answer this is part of, to build another part with.
    pub fn fence(&self) -> &'f Fence {
        self.fence
    }

    /// Adds `pieces`, one after the other, with nothing between them.
    pub fn say(&mut self, pieces: &[&dyn Piece]) {
        for piece in pieces {
            piece.put(self.fence, &mut self.text);
        }
    }

    /// Adds `pieces` with `between` between each two.
    pub fn list<P: Piece>(&mut self, between: &'static str, pieces: impl IntoIterator<Item = P>) {
        for (n, piece) in pieces.into_iter().enumerate() {
            if n > 0 {
                self.text.push_str(between);
            }
            piece.put(self.fence, &mut self.text);
        }
    }

    /// Adds `text`, several texts of our data joined by `between`, each held to the data by itself.
    pub fn joined(&mut self, text: &str, between: &'static str) {
        self.list(between, text.split(between).map(Shipped));
    }

    pub fn text(&self) -> &str {
        &self.text
    }
}

/// The answer `build` makes, with what the tags mean said first when any text went through the fence. `build` runs
/// twice, as a render given to `fenced` does: once to see what the tags must not be named.
pub fn told(build: impl Fn(&mut Words)) -> Told {
    Told(fenced(|fence| {
        let mut words = Words::new(fence);
        build(&mut words);
        words.text
    }))
}

/// The same words with no tags, for a page a person reads, such as the preflight at a terminal: one function can write
/// both. A string, so it cannot go into an answer. What is printed for a person to hand to an AI coding tool is `told`,
/// not this (ADR-197, Later).
pub fn plain(build: impl FnOnce(&mut Words)) -> String {
    let fence = Fence::none();
    let mut words = Words::new(&fence);
    build(&mut words);
    words.text
}

/// A sentence kept until there is an answer to put it in, in the pieces it is made of, and read as the plain text it
/// comes to (`Deref`). `sv`'s words are `&'static str`, as in an answer, so it cannot be made from a string either.
#[derive(Debug, Clone, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Said {
    parts: Vec<Part>,
    text: String,
}

/// One piece of a sentence that is kept.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Part {
    Ours(&'static str),
    Number(usize),
    App(String),
    Shipped(String),
    Rule(String),
    Fingerprint(String),
}

impl From<&'static str> for Part {
    fn from(words: &'static str) -> Part {
        Part::Ours(words)
    }
}

impl From<usize> for Part {
    fn from(n: usize) -> Part {
        Part::Number(n)
    }
}

impl From<u8> for Part {
    fn from(n: u8) -> Part {
        Part::Number(n.into())
    }
}

/// A string made while the program runs is the app's until somebody says what else it is.
impl From<String> for Part {
    fn from(text: String) -> Part {
        Part::App(text)
    }
}

impl PartialEq<str> for Said {
    fn eq(&self, other: &str) -> bool {
        **self == *other
    }
}

impl PartialEq<&str> for Said {
    fn eq(&self, other: &&str) -> bool {
        **self == **other
    }
}

impl PartialEq<String> for Said {
    fn eq(&self, other: &String) -> bool {
        **self == **other
    }
}

impl From<&'static str> for Said {
    fn from(words: &'static str) -> Said {
        Said::of([Part::Ours(words)])
    }
}

/// As for a `Part`: a string made while the program runs is the app's.
impl From<String> for Said {
    fn from(text: String) -> Said {
        Said::of([Part::App(text)])
    }
}

/// A sentence that is kept, from its pieces in order: words, numbers, and any `Part`. A string is the app's.
///
/// ```
/// let file = std::env::args().next().unwrap_or_default();
/// let said = sv_frameworks::said!["It is in ", file, ", line ", 7usize, "."];
/// assert!(said.quotes_app());
/// ```
///
/// ```compile_fail
/// let file = std::env::args().next().unwrap_or_default();
/// let said = sv_frameworks::said!["It is in ", file.as_str(), ", line ", 7usize, "."];
/// assert!(said.quotes_app());
/// ```
#[macro_export]
macro_rules! said {
    ($($piece:expr),* $(,)?) => {
        $crate::told::Said::of([$($crate::told::Part::from($piece)),*])
    };
}

impl Said {
    pub fn of(parts: impl IntoIterator<Item = Part>) -> Said {
        let mut said = Said::default();
        for part in parts {
            said.push(part);
        }
        said
    }

    pub fn push(&mut self, part: Part) {
        part.put(&Fence::none(), &mut self.text);
        self.parts.push(part);
    }

    /// Adds another sentence, or the rest of this one.
    pub fn add(&mut self, more: Said) {
        more.parts.into_iter().for_each(|part| self.push(part));
    }

    /// What it is made of, in order.
    pub fn parts(&self) -> &[Part] {
        &self.parts
    }

    /// Whether any of it is the app's text.
    pub fn quotes_app(&self) -> bool {
        self.parts.iter().any(|p| matches!(p, Part::App(_)))
    }
}

impl std::ops::Deref for Said {
    type Target = str;
    fn deref(&self) -> &str {
        &self.text
    }
}

impl std::fmt::Display for Said {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        f.write_str(&self.text)
    }
}

impl serde::Serialize for Said {
    fn serialize<S: serde::Serializer>(&self, to: S) -> Result<S::Ok, S::Error> {
        to.serialize_str(&self.text)
    }
}

/// What an answer may be made of. Sealed: what counts as a piece is decided in this file and nowhere else.
pub trait Piece: sealed::Sealed {
    #[doc(hidden)]
    fn put(&self, fence: &Fence, out: &mut String);
}

mod sealed {
    pub trait Sealed {}
    impl Sealed for &'static str {}
    impl Sealed for usize {}
    impl Sealed for u8 {}
    impl Sealed for super::App<'_> {}
    impl Sealed for super::Shipped<'_> {}
    impl Sealed for super::Rule<'_> {}
    impl Sealed for super::Time<'_> {}
    impl Sealed for super::Words<'_> {}
    impl Sealed for super::Said {}
    impl Sealed for super::Part {}
    impl Sealed for super::Known<'_> {}
    impl Sealed for super::Fingerprint<'_> {}
}

/// Words written in the program. `'static` is what says so: text read or made while the program runs does not live
/// that long, unless somebody leaks it on purpose.
impl Piece for &'static str {
    fn put(&self, _: &Fence, out: &mut String) {
        out.push_str(self);
    }
}

impl Piece for usize {
    fn put(&self, _: &Fence, out: &mut String) {
        out.push_str(&self.to_string());
    }
}

impl Piece for u8 {
    fn put(&self, fence: &Fence, out: &mut String) {
        usize::from(*self).put(fence, out);
    }
}

/// A part of the same answer, already built. Words put together with another answer's fence, or with none, were not
/// tagged for this one, so the whole of them is fenced here.
impl Piece for Words<'_> {
    fn put(&self, fence: &Fence, out: &mut String) {
        if self.fence.tag() == fence.tag() {
            out.push_str(&self.text);
        } else {
            App(&self.text).put(fence, out);
        }
    }
}

impl Piece for Part {
    fn put(&self, fence: &Fence, out: &mut String) {
        match self {
            Part::Ours(words) => words.put(fence, out),
            Part::Number(n) => n.put(fence, out),
            Part::App(text) => App(text).put(fence, out),
            Part::Shipped(text) => Shipped(text).put(fence, out),
            Part::Rule(id) => Rule(id).put(fence, out),
            Part::Fingerprint(text) => Fingerprint(text).put(fence, out),
        }
    }
}

impl Piece for Said {
    fn put(&self, fence: &Fence, out: &mut String) {
        for part in &self.parts {
            part.put(fence, out);
        }
    }
}

/// Text that should be from StackVet's own data, such as a requirement's words: bare when the data says it, letter for
/// letter (`data::says`), and fenced when it does not.
pub struct Shipped<'a>(pub &'a str);

impl Piece for Shipped<'_> {
    fn put(&self, fence: &Fence, out: &mut String) {
        if crate::data::says(self.0) {
            out.push_str(self.0);
        } else {
            App(self.0).put(fence, out);
        }
    }
}

/// How the names of `sv`'s own rules start. A list of `sv`'s own, not of the outside tools', so a tool added and missed
/// here is treated as a tool.
pub const OWN_RULES: &[&str] = &[
    "secrets.",
    "ast.",
    "config.",
    "probe.",
    "live.",
    "design.",
    "hand.",
    "decisions.",
    "advisory.",
    "sbom.",
    "tests.",
];

/// A rule's name: bare when it starts as one of `sv`'s own does and is one word of small letters, digits, dots, and
/// hyphens, or when our data says it. An outside tool's rule is named by whoever wrote the rule, and is fenced.
pub struct Rule<'a>(pub &'a str);

impl Piece for Rule<'_> {
    fn put(&self, fence: &Fence, out: &mut String) {
        let plain = |b: u8| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'.' || b == b'-';
        if OWN_RULES.iter().any(|start| self.0.starts_with(start)) && self.0.bytes().all(plain) {
            out.push_str(self.0);
        } else {
            Shipped(self.0).put(fence, out);
        }
    }
}

/// The app's own text, or a sentence that quotes it: always between tags. When in doubt, this one.
pub struct App<'a>(pub &'a str);

impl Piece for App<'_> {
    fn put(&self, fence: &Fence, out: &mut String) {
        out.push_str(&fence.wrap(self.0));
    }
}

/// Text that should be words of ours, such as a finding's title: `known` is those words as the program has them. The
/// program's are what goes out when the two are the same, and the text is fenced when they are not, or when there are
/// none to hold it to.
pub struct Known<'a> {
    pub text: &'a str,
    pub known: Option<&'static str>,
}

impl Piece for Known<'_> {
    fn put(&self, fence: &Fence, out: &mut String) {
        match self.known {
            Some(ours) if ours == self.text => out.push_str(ours),
            _ => App(self.text).put(fence, out),
        }
    }
}

/// A moment as `sv` writes it (`2027-01-01T09:30:00Z`): digits, and the marks between them. Anything else is fenced.
pub struct Time<'a>(pub &'a str);

impl Piece for Time<'_> {
    fn put(&self, fence: &Fence, out: &mut String) {
        let shape = b"0000-00-00T00:00:00Z";
        let fits = |(b, mark): (u8, &u8)| match mark {
            b'0' => b.is_ascii_digit(),
            _ => b == *mark,
        };
        if self.0.len() == shape.len() && self.0.bytes().zip(shape).all(fits) {
            out.push_str(self.0);
        } else {
            App(self.0).put(fence, out);
        }
    }
}

/// A finding's fingerprint: a hash in hexadecimal, after the number of the way it was made (`v2-`), and after `live-`
/// when `cv live` found it. Its digits can spell no instruction. Text that holds anything else is not one, and is fenced.
pub struct Fingerprint<'a>(pub &'a str);

impl Piece for Fingerprint<'_> {
    fn put(&self, fence: &Fence, out: &mut String) {
        let bare = self.0.strip_prefix("live-").unwrap_or(self.0);
        let digits = match bare.strip_prefix('v').and_then(|v| v.split_once('-')) {
            Some((way, hash)) if way.bytes().all(|b| b.is_ascii_digit()) => hash,
            _ => bare,
        };
        if !digits.is_empty() && digits.bytes().all(|b| b.is_ascii_hexdigit()) {
            out.push_str(self.0);
        } else {
            App(self.0).put(fence, out);
        }
    }
}

#[cfg(test)]
#[path = "told_pieces_tests.rs"]
mod pieces_tests;

#[cfg(test)]
#[path = "told_tests.rs"]
mod tests;
