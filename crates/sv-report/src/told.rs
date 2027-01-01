//! What an AI coding tool is told, built so that the app's own text cannot be left outside the fence (backlog 0924;
//! ADR-197).
//!
//! `fence.rs` puts tags around the app's text. This is what makes forgetting it impossible to compile. An answer is a
//! list of pieces, and a piece is one of four things: words written in this program, a number, text that goes through
//! the fence (`App`), or text that goes out bare only if it is what it is said to be (`Known`, `Fingerprint`). A string made
//! while the program runs is none of them, wherever it came from.
//!
//! Words written in the program, a number, and the app's text through the fence:
//!
//! ```
//! let file = std::env::args().next().unwrap_or_default();
//! let answer = sv_report::told::told(|out| {
//!     out.say(&[&"- ", &sv_report::told::App(&file), &" line ", &7usize]);
//! });
//! assert!(answer.text().ends_with("> line 7"));
//! ```
//!
//! The same with the fence forgotten, as text borrowed from a string:
//!
//! ```compile_fail
//! let file = std::env::args().next().unwrap_or_default();
//! let answer = sv_report::told::told(|out| {
//!     out.say(&[&"- ", &file.as_str(), &" line ", &7usize]);
//! });
//! assert!(answer.text().ends_with(" line 7"));
//! ```
//!
//! As the string itself:
//!
//! ```compile_fail
//! let file = std::env::args().next().unwrap_or_default();
//! let answer = sv_report::told::told(|out| {
//!     out.say(&[&"- ", &file, &" line ", &7usize]);
//! });
//! assert!(answer.text().ends_with(" line 7"));
//! ```
//!
//! And as a sentence made around it:
//!
//! ```compile_fail
//! let file = std::env::args().next().unwrap_or_default();
//! let answer = sv_report::told::told(|out| {
//!     out.say(&[&"- ", &format!("{file} line "), &7usize]);
//! });
//! assert!(answer.text().ends_with(" line 7"));
//! ```
//!
//! An answer cannot be made from a string either, only by `told`:
//!
//! ```compile_fail
//! let file = std::env::args().next().unwrap_or_default();
//! let answer = sv_report::told::Told(file);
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

/// An answer while it is being built.
pub struct Words<'f> {
    fence: &'f Fence,
    text: String,
}

impl Words<'_> {
    /// Adds `pieces`, one after the other, with nothing between them.
    pub fn say(&mut self, pieces: &[&dyn Piece]) {
        for piece in pieces {
            piece.put(self.fence, &mut self.text);
        }
    }
}

/// The answer `build` makes, with what the tags mean said first when any text went through the fence. `build` runs
/// twice, as a render given to `fenced` does: once to see what the tags must not be named.
pub fn told(build: impl Fn(&mut Words)) -> Told {
    Told(fenced(|fence| {
        let mut words = Words {
            fence,
            text: String::new(),
        };
        build(&mut words);
        words.text
    }))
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
    impl Sealed for super::App<'_> {}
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

/// A finding's fingerprint: a hash in hexadecimal, after the number of the way it was made (`v2-`). Its digits can
/// spell no instruction. Text that holds anything else is not one, and is fenced.
pub struct Fingerprint<'a>(pub &'a str);

impl Piece for Fingerprint<'_> {
    fn put(&self, fence: &Fence, out: &mut String) {
        let digits = match self.0.strip_prefix('v').and_then(|v| v.split_once('-')) {
            Some((way, hash)) if way.bytes().all(|b| b.is_ascii_digit()) => hash,
            _ => self.0,
        };
        if !digits.is_empty() && digits.bytes().all(|b| b.is_ascii_hexdigit()) {
            out.push_str(self.0);
        } else {
            App(self.0).put(fence, out);
        }
    }
}

#[cfg(test)]
#[path = "told_tests.rs"]
mod tests;
