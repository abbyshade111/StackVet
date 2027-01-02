//! What a check says, shared by every crate that makes or reads findings and credits: `Finding` and `Verified`, the
//! severity, confidence, and tier they carry, and `Secret`, which redacts on the way in.
//!
//! Moved out of `sv-check` on 20 November 2026, unchanged (backlog 0686), so a crate that needs the types does not
//! build every check and seventeen grammars to get them: the first step of ADR-157, for ConfigVet. `sv-check`
//! re-exports all of it under the old paths. It depends on `sv-scan` alone, for which files are test code and which
//! language a file is in, which two of `Finding`'s methods ask.

// No `unwrap()`, `dbg!`, `todo!`, or `unimplemented!` outside tests: what can fail says why with `expect`, or is
// handled (the review of 23 December 2026; `lints_tests.rs` in `sv-frameworks` holds that every crate says this).
#![cfg_attr(
    not(test),
    deny(
        clippy::indexing_slicing,
        clippy::string_slice,
        clippy::unwrap_used,
        clippy::dbg_macro,
        // A library prints nothing: what it has to say goes back to the program, which says it (backlog 1101).
        clippy::print_stderr,
        clippy::print_stdout,
        clippy::todo,
        clippy::unimplemented
    )
)]
// Nor is anything taken by its position (`words[n]`, `text[a..b]`): a place past the end stops the whole run, on text
// somebody else wrote (backlog 0883).
// No `unsafe` in this crate, and none can be added without taking this line out (backlog 0925).
#![forbid(unsafe_code)]

pub mod exit;
pub mod finding;
pub mod options;
pub mod rule_ids;
pub mod text;
pub mod verified;
pub mod words;

pub use finding::{Confidence, Finding, Location, Secret, Severity};
pub use verified::{Tier, Verified};
