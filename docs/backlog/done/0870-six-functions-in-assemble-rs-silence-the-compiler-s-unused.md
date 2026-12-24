# Six functions in assemble.rs silence the compiler's unused warnings

**Status:** done, 24 December 2026

**Found,** by reading, in the deep review the owner asked for on 23 December 2026 (pass 2, item 3). The owner's word
was to fix what the review found in its order; this one is filed, not built, because it is a restructuring of the
report's assembly and wants a pull request of its own.

**What happens.** `crates/sv-cli/src/assemble.rs` was split into stages by cutting one function into six. Each stage
takes the whole scene apart into its names and then quiets the ones it does not use with a large `let _ = (…)`. That
also switches off the compiler's warning for a name that really is unused, so a value computed and never read would
not be noticed.

**What to do.** Use `scene.field` where a stage needs one, and have each stage return one `Contribution` (findings,
what was verified, what was not assessed) that a single loop merges. The `let _` lines go, and the unused warnings
come back.

**Built,** 24 December 2026. The six `let _ = ( … );` lists are gone from `crates/sv-cli/src/assemble.rs`, and each
stage now names only what it uses (65 names taken out of the six stages' openings, 210 lines fewer). The compiler's
warning for a name nobody uses works in those stages again: with one unused name added back on purpose, `cargo clippy
-- -D warnings` refuses it. Nothing a stage does changed; `cargo test -p sv-cli` passes as before (265 result lines,
1,202 passed, 0 failed).
