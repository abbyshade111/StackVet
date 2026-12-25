# Ten of the fourteen crates use no unsafe code, and nothing stops it being added to them

**Status:** claimed by cloud session funny-thompson, 2026-12-25

**Found,** 25 December 2026, by a cloud session, when the owner asked which features of Rust the code does not
yet use. Counted the same day on `main`, over program code only. Filed at the owner's word. A small item.

**What happens.** Rust checks memory safety for all code except what is marked `unsafe`, where the programmer
vouches for it instead. Program code here has 20 such places, in four crates, and every one is a call to the
operating system: `sv-run` (11: ending a process group, and Windows job objects, in `crates/sv-run/src/lib.rs`,
`crates/sv-run/src/cleanup.rs`, and `crates/sv-run/src/exec_session.rs`), `av-record` (4: turning the terminal's
echo off for a typed passphrase, in `crates/av-record/src/plain.rs`), `sv-cli` (3: `crates/sv-cli/src/main.rs` and
`crates/sv-cli/src/review.rs`), and `sv-frameworks` (2: `crates/sv-frameworks/src/scratch.rs`). The other ten
crates have none: `sv-manifest`, `sv-scan`, `sv-core`, `sv-check`, `sv-report`, `sv-yaml`, `cv-rules`, `cv-live`,
`cv-cli`, and `av-cli`. Nothing says so, so an `unsafe` block added to one of them tomorrow would compile, and a
reviewer would have to notice it.

**What Rust offers.** One line at a crate's root, `#![forbid(unsafe_code)]`, makes any `unsafe` in that crate a
build error, and it cannot be switched off further down in the crate. The ten crates that read what an app's
author wrote (the scanners, the rules, the YAML reader, the report) are the ones where this is worth the most.

**What to do.**

1. **Add the line to the ten roots.**
   **Part status:** open
2. **Hold it with the test that already reads every root** (`crates/sv-frameworks/src/lints_tests.rs`): a crate
   says either that it forbids `unsafe`, or is one of the four named there with the reason. A new crate then has
   to choose. Break it on purpose: take the line from one root and see the test fail.
   **Part status:** open
3. **For the four that keep it,** consider `#![deny(unsafe_op_in_unsafe_fn)]` and a `// SAFETY:` line on each
   block saying why the call is sound, where one is missing.
   **Part status:** open

**Its limit.** The line covers StackVet's own code. The crates it builds on (the tree-sitter grammars are C) are
outside it.

**Not checked:** whether a test in one of the ten crates uses `unsafe` (setting an environment variable is
`unsafe` in this edition of Rust, and 26 places in test code do one or the other). If one does, the line is
written to apply outside tests, as the refusal of `unwrap()` is.
