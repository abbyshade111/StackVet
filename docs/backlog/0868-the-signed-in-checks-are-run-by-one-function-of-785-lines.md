# The signed-in checks are run by one function of 785 lines

**Status:** claimed by cloud session funny-thompson, 2026-12-29

**Found,** by reading, in the deep review the owner asked for on 23 December 2026 (pass 2, item 1). The owner's word
was to fix what the review found in its order; this one is filed, not built, because it is a rewrite of the busiest
function in the check engine and wants a pull request of its own.

**What happens.** `run_checks` in `crates/sv-check/src/signed_in/mod.rs` runs every signed-in check in turn, with each
requirement's id typed by hand beside it, and a test that reads the source file as text to hold a convention a macro
is meant to keep. A check added without the guard or the timing around it is caught only by that text reading.

**What to do.** A `SignedInCheck` trait (its ids, what it needs, and its run) and one ordered list. The runner applies
the guard, the timing, and the not-assessed wording to every entry, so there is nothing to forget, and the
text-reading test goes.
