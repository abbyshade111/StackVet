# Ten of the fourteen crates use no unsafe code, and nothing stops it being added to them

**Status:** done, 2026-12-25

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
   **Part status:** done, 2026-12-25
2. **Hold it with the test that already reads every root** (`crates/sv-frameworks/src/lints_tests.rs`): a crate
   says either that it forbids `unsafe`, or is one of the four named there with the reason. A new crate then has
   to choose. Break it on purpose: take the line from one root and see the test fail.
   **Part status:** done, 2026-12-25
3. **For the four that keep it,** consider `#![deny(unsafe_op_in_unsafe_fn)]` and a `// SAFETY:` line on each
   block saying why the call is sound, where one is missing.
   **Part status:** done, 2026-12-25

**Its limit.** The line covers StackVet's own code. The crates it builds on (the tree-sitter grammars are C) are
outside it.

**Not checked:** whether a test in one of the ten crates uses `unsafe` (setting an environment variable is
`unsafe` in this edition of Rust, and 26 places in test code do one or the other). If one does, the line is
written to apply outside tests, as the refusal of `unwrap()` is.

**Built,** 25 December 2026.

- **The ten roots** carry `#![forbid(unsafe_code)]`. In `av-cli` it applies outside tests: one of its tests
  (`crates/av-cli/src/checkpoint_tests.rs`) sets an environment variable. The other nine have no `unsafe` in their
  own tests either, so the line is plain there. Tests under a crate's `tests/` folder are programs of their own and
  are not covered; seven of `sv-check`'s set an environment variable.
- **The guard** is `every_crate_forbids_unsafe_code_or_is_named_as_one_that_calls_the_system` in
  `crates/sv-frameworks/src/lints_tests.rs`. It also fails when a crate named as keeping `unsafe` has none left.
- **The four that keep it** refuse an `unsafe` block with no `// SAFETY:` comment (Clippy's
  `undocumented_unsafe_blocks`, at each root, and held by the same guard). Two blocks lacked one: the `_exit` in
  `sv-run`'s signal handler and one of `av-record`'s terminal calls. `unsafe_op_in_unsafe_fn` already warns in this
  edition of Rust, and CI fails on a warning, so nothing was added for it.
- **Broken on purpose:** the line taken from `sv-yaml` (the guard failed), `unsafe` added to `sv-yaml` under the line
  (the build failed), and the comment lint taken from `sv-run` (the guard failed).
- **Not verified:** Windows. Its system calls each had a comment already, read by eye; the lints do not run there.
