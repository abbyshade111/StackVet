# Six functions in assemble.rs silence the compiler's unused warnings

**Status:** claimed by the cloud session of the 23 December review (claude/funny-thompson-4fr82v), 24 December 2026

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
